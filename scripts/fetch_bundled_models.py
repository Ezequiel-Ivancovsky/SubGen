#!/usr/bin/env python3
"""Prepare checksum-pinned speech detection weights for packaging/development."""
import hashlib
import json
from pathlib import Path
import shutil
import urllib.request

ROOT = Path(__file__).resolve().parents[1]

def prepare():
    for manifest in (ROOT / "packaging/models").glob("*/manifest.json"):
        model = json.loads(manifest.read_text())
        folder = ROOT / ".tools/bundled-models" / model["id"]
        folder.mkdir(parents=True, exist_ok=True)
        for entry in model["files"]:
            target = folder / entry["path"]
            def valid(path):
                return path.is_file() and path.stat().st_size == entry["size_bytes"] and hashlib.sha256(path.read_bytes()).hexdigest() == entry["sha256"]
            if not valid(target):
                partial = target.with_suffix(".partial")
                urllib.request.urlretrieve(entry["url"], partial)
                if not valid(partial):
                    raise RuntimeError(f"Invalid download: {entry['path']}")
                partial.replace(target)
        shutil.copy2(manifest, folder / "manifest.json")
        print(f"Verified {model['id']}")

if __name__ == "__main__":
    prepare()
