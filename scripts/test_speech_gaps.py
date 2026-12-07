#!/usr/bin/env python3
"""Opt-in real Whisper/VAD test using a known speech WAV padded with silence."""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile
import wave
import time
import threading

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--speech", type=Path, required=True)
    parser.add_argument("--model", type=Path, required=True)
    parser.add_argument("--vad", type=Path, required=True)
    parser.add_argument("--worker", type=Path, required=True)
    parser.add_argument("--device", default="cpu")
    args = parser.parse_args()
    with wave.open(str(args.speech)) as original:
        assert (original.getframerate(), original.getnchannels(), original.getsampwidth()) == (16000, 1, 2)
        speech = original.readframes(original.getnframes())
    duration = len(speech) / 32  # milliseconds
    assert duration < 24000
    with tempfile.TemporaryDirectory() as temporary:
        root = Path(temporary)
        audio, output = root / "padded.wav", root / "result.json"
        with wave.open(str(audio), "wb") as file:
            file.setparams((1, 2, 16000, 0, "NONE", "not compressed"))
            file.writeframes(bytes(3*32000) + speech + bytes(4*32000) + speech + bytes(3*32000))
        request = {"version": 2, "job_id": "speech-gaps", "project_id": "fixture", "revision": 0,
                   "task": {"kind": "transcribe", "audio": str(audio), "model": str(args.model.resolve()),
                            "vad_model": str(args.vad.resolve()), "language": "en", "device": args.device,
                            "threads": 4, "output": str(output)}}
        # Keep the supervisor pipe open: EOF deliberately cancels a worker.
        with (root / "worker.log").open("w+") as log:
            process = subprocess.Popen([str(args.worker.resolve())], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=log, text=True)
            watchdog = threading.Timer(180, process.kill)
            watchdog.start()
            started = time.monotonic()
            try:
                for repetition in range(2):
                    request["job_id"] = f"speech-gaps-{repetition}"
                    process.stdin.write(json.dumps(request)+"\n")
                    process.stdin.flush()
                    for line in process.stdout:
                        event = json.loads(line)
                        if event["event"] in ("completed", "failed", "cancelled"):
                            assert event["event"] == "completed", event
                            assert event["job_id"] == request["job_id"]
                            break
                    assert output.is_file(), "Worker produced no artifact"
                    current = json.loads(output.read_text())
                    if repetition == 0: first = current
                    else:
                        # Whisper's temperature fallback advances its sampling RNG.
                        # Reuse need not be byte-identical, but must preserve timing.
                        assert len(current["segments"]) == len(first["segments"])
                        for before, after in zip(first["segments"],current["segments"]):
                            assert abs(before["start_ms"]-after["start_ms"]) <= 100
                            assert abs(before["end_ms"]-after["end_ms"]) <= 100

            finally:
                watchdog.cancel()
                process.stdin.close()
                process.wait(timeout=10)
        cues = json.loads(output.read_text())["segments"]
        assert cues, "No speech recognized"
        assert min(c["start_ms"] for c in cues) >= 2800, "Cue starts before opening speech"
        gap_start, gap_end = 3000 + duration + 200, 7000 + duration - 200
        assert all(c["end_ms"] <= gap_start or c["start_ms"] >= gap_end for c in cues), "Cue covers the four-second silence"
        assert any(c["start_ms"] >= gap_end for c in cues), "Second speech missing"
        assert max(c["end_ms"] for c in cues) <= 7000 + duration*2 + 200, "Cue extends into trailing silence"
        print(json.dumps({"passed": True, "seconds":round(time.monotonic()-started,3), "device":args.device, "cues": len(cues), "timings_ms": [[c["start_ms"], c["end_ms"]] for c in cues]}))

if __name__ == "__main__":
    main()
