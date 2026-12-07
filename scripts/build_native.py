#!/usr/bin/env python3
"""Developer-only native dependency builder. Shipped applications need no Python."""
import argparse
import os
from pathlib import Path
import platform
import subprocess

ROOT = Path(__file__).resolve().parents[1]

def run(*args):
    print("+", " ".join(map(str, args)), flush=True)
    subprocess.run(list(map(str, args)), check=True)

def checkout(name, url, revision):
    source = ROOT / ".tools" / name
    if not source.exists():
        run("git", "clone", "--depth", "1", "--branch", revision,
            "--recurse-submodules", "--shallow-submodules", url, source)
    return source

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--cuda", action="store_true")
    parser.add_argument("--jobs", type=int, default=min(os.cpu_count() or 2, 8))
    args = parser.parse_args()
    prefix = ROOT / ".tools/native"
    ct2 = checkout("CTranslate2", "https://github.com/OpenNMT/CTranslate2.git", "v4.6.2")
    sp = checkout("sentencepiece", "https://github.com/google/sentencepiece.git", "v0.2.1")
    common = ["-DCMAKE_BUILD_TYPE=Release", f"-DCMAKE_INSTALL_PREFIX={prefix}",
              "-DCMAKE_POLICY_VERSION_MINIMUM=3.5", "-DBUILD_SHARED_LIBS=ON"]
    run("cmake", "-S", sp, "-B", ROOT / ".tools/sp-build", *common,
        "-DSPM_ENABLE_SHARED=ON", "-DSPM_BUILD_TEST=OFF")
    run("cmake", "--build", ROOT / ".tools/sp-build", "--config", "Release", "--parallel", args.jobs)
    run("cmake", "--install", ROOT / ".tools/sp-build", "--config", "Release")
    flags = ["-DWITH_MKL=OFF", "-DBUILD_CLI=OFF", "-DBUILD_TESTS=OFF", "-DWITH_RUY=ON"]
    if platform.system() == "Darwin":
        flags += ["-DWITH_ACCELERATE=ON", "-DOPENMP_RUNTIME=NONE"]
        # Accelerate/Ruy own their thread pools on Apple; no system OpenMP needed.
    elif platform.system() == "Windows":
        flags += ["-DOPENMP_RUNTIME=COMP"]
    else:
        flags += ["-DOPENMP_RUNTIME=COMP"]
    if args.cuda:
        flags += ["-DWITH_CUDA=ON", "-DCUDA_DYNAMIC_LOADING=ON"]
    run("cmake", "-S", ct2, "-B", ROOT / ".tools/ct2-build", *common, *flags)
    run("cmake", "--build", ROOT / ".tools/ct2-build", "--config", "Release", "--parallel", args.jobs)
    run("cmake", "--install", ROOT / ".tools/ct2-build", "--config", "Release")
    print(f"Native runtime installed in {prefix}")

if __name__ == "__main__":
    main()
