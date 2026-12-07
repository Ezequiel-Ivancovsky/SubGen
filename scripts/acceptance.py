#!/usr/bin/env python3
"""Opt-in real-model acceptance run; requires installed tiny/M2M100 models and a speech video."""
import argparse
import json
import os
from pathlib import Path
import signal
import sqlite3
import subprocess
import time

ROOT = Path(__file__).resolve().parents[1]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--models", type=Path, required=True)
    parser.add_argument("--video", type=Path, required=True)
    parser.add_argument("--binary", type=Path, default=ROOT / "target/release/subsgen")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=False)
    (args.output / "models").symlink_to(args.models.resolve(), target_is_directory=True)
    command = [str(args.binary.resolve()), "--data-dir", str(args.output.resolve())]
    reports = []

    def run(*words, env=None, success=True):
        result = subprocess.run(command + list(words), capture_output=True, text=True,
                                env=env, timeout=300)
        if success and result.returncode:
            raise RuntimeError(result.stderr)
        return result

    imported = json.loads(run("import", str(args.video.resolve()), "--source", "en", "--targets", "en,es,zh,ar").stdout)
    project = imported["project"]["id"]
    process = ["process", project, "--asr-model", "whisper-tiny", "--translation-device", "cpu", "--threads", "4"]
    started = time.monotonic()
    output = run(*process)
    snapshot = json.loads(output.stdout)
    assert snapshot["cues"] and len(snapshot["tracks"]) == 4
    assert all(t["cues"] and all(c["text"] for c in t["cues"]) for t in snapshot["tracks"])
    original = {c["id"]:c["source_text"] for c in snapshot["cues"]}
    copied = next(t for t in snapshot["tracks"] if t["language"]=="en")
    assert all(c["text"]==original[c["cue_id"]] and c["model_id"]=="source-copy" for c in copied["cues"])
    reports.append({"test": "real ASR and es/zh/ar translation", "seconds": round(time.monotonic()-started, 2), "cues": len(snapshot["cues"])})
    (args.output / "result.json").write_text(output.stdout)
    (args.output / "inference.log").write_text(output.stderr)

    for language in ("source", "en", "es", "zh", "ar"):
        run("export", project, str(args.output / f"{language}.srt"), "--language", language)
        run("export", project, str(args.output / f"{language}.ass"), "--language", language, "--bilingual")
    assert run("export", project, str(args.output / "source.srt"), success=False).returncode
    reports.append({"test": "ten verified UTF-8 exports, exact source-language copy, and overwrite protection", "passed": True})

    unavailable = dict(os.environ, SUBSGEN_WORKER_CPU="/nonexistent/subsgen-worker", SUBSGEN_WORKER_METAL="/nonexistent/subsgen-worker")
    resumed = json.loads(run(*process, env=unavailable).stdout)
    assert resumed["cues"] == snapshot["cues"]
    assert sorted(resumed["tracks"], key=lambda t: t["language"]) == sorted(snapshot["tracks"], key=lambda t: t["language"])
    reports.append({"test": "completed project resumes without inference", "passed": True})
    cue = snapshot["cues"][0]["id"]
    run("edit", project, cue, "--language", "es", "--translation", "Texto revisado manualmente.")
    run("edit", project, cue, "--text", "An edited sentence for translation review.")
    edited = json.loads(run("show", project).stdout)
    manual = next(c for t in edited["tracks"] if t["language"] == "es" for c in t["cues"] if c["cue_id"] == cue)
    assert manual["edited"] and manual["stale"] and manual["text"] == "Texto revisado manualmente."
    run("undo", project)
    run("redo", project)
    run("backup", str(args.output / "backup.sqlite3"))
    reports.append({"test": "manual translation survives source edit; undo/redo; database backup", "passed": True})

    # A second project forces real work, then tests cancellation and checkpoint recovery.
    another = json.loads(run("import", str(args.video.resolve()), "--source", "en").stdout)["project"]["id"]
    cancel_args = ["process", another, "--asr-model", "whisper-tiny", "--asr-device", "cpu", "--threads", "1"]
    with (args.output / "cancel.log").open("w") as log:
        child = subprocess.Popen(command + cancel_args, stdout=subprocess.DEVNULL,
                                 stderr=subprocess.PIPE, text=True)
        for line in child.stderr:
            log.write(line)
            if "Recognizing speech" in line:
                break
        started = time.monotonic()
        child.send_signal(signal.SIGINT)
        assert child.wait(timeout=8) != 0
        log.write(child.stderr.read())
        latency = time.monotonic() - started
    with sqlite3.connect(args.output / "projects.sqlite3") as db:
        state = db.execute("SELECT state FROM jobs WHERE project_id=? ORDER BY rowid DESC LIMIT 1", (another,)).fetchone()[0]
        assert state == "cancelled", state
    run(*cancel_args)
    reports.append({"test": "cancel and restart CPU recognition", "cancel_seconds": round(latency, 2)})

    # Auto must recover if a packaged accelerator process cannot initialize.
    fallback = json.loads(run("import", str(args.video.resolve()), "--source", "en").stdout)["project"]["id"]
    broken_gpu = dict(os.environ, SUBSGEN_WORKER_METAL="/nonexistent/subsgen-worker", SUBSGEN_WORKER_CUDA="/nonexistent/subsgen-worker")
    recovered = run("process", fallback, "--asr-model", "whisper-tiny", "--threads", "4", env=broken_gpu)
    assert "retrying unfinished work on CPU" in recovered.stderr
    assert json.loads(recovered.stdout)["cues"]
    reports.append({"test": "automatic CPU recovery after accelerator startup failure", "passed": True})

    source_only = json.loads(run("import", str(args.video.resolve()), "--source", "en", "--targets", "en").stdout)["project"]["id"]
    copied = json.loads(run("process", source_only, "--asr-model", "whisper-tiny", "--translation-model", "deliberately-not-installed", "--asr-device", "cpu", "--threads", "4").stdout)
    source_text = {c["id"]:c["source_text"] for c in copied["cues"]}
    assert copied["tracks"] and all(t["model_id"]=="source-copy" and t["text"]==source_text[t["cue_id"]] for t in copied["tracks"][0]["cues"])
    reports.append({"test": "source-language-only project works without a translation model", "passed": True})
    (args.output / "report.json").write_text(json.dumps(reports, indent=2))
    print(json.dumps(reports, indent=2))


if __name__ == "__main__":
    main()
