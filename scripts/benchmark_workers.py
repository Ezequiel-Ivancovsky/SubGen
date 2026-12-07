#!/usr/bin/env python3
"""Compare native workers without touching user projects or downloading models."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import threading
import time

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--worker", type=Path, required=True)
    parser.add_argument("--models", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--replicas", type=int, default=1)
    parser.add_argument("--threads", type=int, default=8)
    parser.add_argument("--batch-size", type=int, default=32, choices=range(1,33))
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=False)
    env = dict(os.environ, SUBSGEN_TRANSLATION_REPLICAS=str(args.replicas))
    samples = ["Please close the door.", "We will meet tomorrow morning at the train station.", "The weather is beautiful today, and I would like to walk to the park.", "Where did you put the keys?", "Thank you for helping me understand this difficult problem.", "I do not know what happened, but we should find out before leaving.", "You are welcome.", "The next train arrives in twenty minutes."] * 4
    with (args.output / "native.log").open("w") as log:
        process = subprocess.Popen([str(args.worker.resolve())], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=log, text=True, env=env)
        watchdog = threading.Timer(240, process.kill)
        watchdog.start()
        times = []
        try:
            for run in range(3):
                start = time.monotonic()
                for offset in range(0,len(samples),args.batch_size):
                    batch = samples[offset:offset+args.batch_size]
                    artifact = args.output.resolve() / f"translation-{run}-{offset}.json"
                    request = {"version":2,"job_id":str(run),"project_id":"benchmark","revision":0,"task":{
                        "kind":"translate","model":str(args.models.resolve()/"m2m100-418m"),"family":"m2m100","source_language":"en","target_language":"es","texts":batch,"device":"cpu","threads":args.threads,"output":str(artifact)}}
                    process.stdin.write(json.dumps(request)+"\n"); process.stdin.flush()
                    for line in process.stdout:
                        event=json.loads(line)
                        if event["event"] in ("completed","failed","cancelled"):
                            assert event["event"]=="completed", event
                            break
                    assert artifact.exists(), "Worker exited or timed out"
                    values=json.loads(artifact.read_text())
                    assert len(values)==len(batch) and all(values)
                times.append(round(time.monotonic()-start,3))
        finally:
            watchdog.cancel()
            process.stdin.close()
            process.wait(timeout=10)
    report={"worker":str(args.worker),"threads":args.threads,"replicas":args.replicas,"inputs":len(samples),"batch_size":args.batch_size,"seconds":times}
    (args.output/"report.json").write_text(json.dumps(report,indent=2))
    print(json.dumps(report))

if __name__=="__main__":
    main()
