#!/usr/bin/env python3
"""Build pinned NVIDIA ASR/diarization runtime; does not download model weights."""
import argparse
from pathlib import Path
import platform
import subprocess

ROOT = Path(__file__).resolve().parents[1]
REVISION = "97a15afa5caa9bce5baaa86c1184103877af4101"
SOURCE = ROOT / ".tools/nemo/source"

def run(*args, cwd=None):
    subprocess.run(list(map(str,args)), cwd=cwd, check=True)

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("--backend", choices=["cpu","metal","cuda","vulkan"], default="metal" if platform.system()=="Darwin" and platform.machine()=="arm64" else "cpu")
    args=parser.parse_args()
    if not SOURCE.exists():
        run("git","clone","https://github.com/NVIDIA/NeMo-Speech.cpp.git",SOURCE)
        run("git","checkout",REVISION,cwd=SOURCE)
    actual=subprocess.check_output(["git","rev-parse","HEAD"],cwd=SOURCE,text=True).strip()
    if actual!=REVISION: raise RuntimeError(f"Runtime checkout must be pinned at {REVISION}; found {actual}")
    run("git","submodule","update","--init","--depth","1","ggml",cwd=SOURCE)
    patch=ROOT / "scripts/nemo-thread-budget.patch"
    applied=subprocess.run(["git","apply","--reverse","--check",str(patch)],cwd=SOURCE,capture_output=True).returncode==0
    if not applied: run("git","apply",patch,cwd=SOURCE)
    # Microphone capture/server/TTS are unnecessary for offline subtitle work.
    run("bash",SOURCE/"scripts/configure.sh",args.backend+"-asr","-G","Unix Makefiles","-B","build/subsgen","-DNEMO_SPEECH_BUILD_MIC_CAPTURE=OFF",cwd=SOURCE)
    run("cmake","--build",SOURCE/"build/subsgen","--parallel","6")
    print(f"NVIDIA runtime built at {SOURCE / 'build/subsgen/bin'}")

if __name__=="__main__": main()
