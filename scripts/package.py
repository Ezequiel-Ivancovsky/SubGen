#!/usr/bin/env python3
"""Package already-built release binaries. Signing credentials stay in the environment."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import plistlib
import re
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[1]

def run(*args):
    subprocess.run(list(map(str, args)), check=True)

def copy_executable(name, destination, binaries):
    suffix = ".exe" if platform.system() == "Windows" else ""
    source = binaries / (name + suffix)
    if not source.is_file():
        found = shutil.which(name + suffix)
        if not found:
            raise RuntimeError(f"Required executable not found: {name}")
        source = Path(found)
    target = destination / source.name
    shutil.copy2(source, target)
    return target

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binaries", type=Path, default=ROOT / "target/release")
    parser.add_argument("--version", default="0.1.0")
    parser.add_argument("--app-only", action="store_true", help="Skip disk image creation on macOS")
    parser.add_argument("--qt-lib-path", action="append", type=Path, default=[])
    parser.add_argument("--qt-media-plugin", type=Path, help="Matching Qt FFmpeg multimedia plugin, when the Qt distribution omits it")
    parser.add_argument("--finish-macos", action="store_true", help="Resume validation/signing of an already deployed macOS bundle")
    args = parser.parse_args()
    dist = ROOT / "dist"
    dist.mkdir(exist_ok=True)
    system = platform.system()
    stage = dist / ("SubsGen.app" if system == "Darwin" else "SubsGen.AppDir" if system == "Linux" else "SubsGen")
    if args.finish_macos and (system != "Darwin" or not stage.exists()):
        raise RuntimeError("--finish-macos requires an existing macOS app bundle")
    if stage.exists() and not args.finish_macos:
        raise RuntimeError(f"{stage} exists; move it aside before packaging")
    bindir = stage / ("Contents/MacOS" if system == "Darwin" else "usr/bin" if system == "Linux" else "bin")
    bindir.mkdir(parents=True, exist_ok=True)
    names = ["subsgen-desktop", "subsgen-worker", "subsgen", "ffmpeg", "ffprobe"]
    executables = [bindir / n for n in names] if args.finish_macos else [copy_executable(n, bindir, args.binaries) for n in names]
    for backend in ("cuda", "vulkan", "metal"):
        name = "subsgen-worker-" + backend + (".exe" if system == "Windows" else "")
        if (args.binaries / name).is_file():
            if not args.finish_macos:
                shutil.copy2(args.binaries / name, bindir / name)
            executables.append(bindir / name)
    # NVIDIA runtime is isolated from the Rust worker; its ggml symbols cannot
    # collide with whisper.cpp. Require a built, pinned runtime for this release.
    nemo = Path(os.getenv("SUBSGEN_NEMO_PREFIX", ROOT / ".tools/nemo/source/build/subsgen/bin"))
    nemo_name = "nemo-speech" + (".exe" if system == "Windows" else "")
    if not (nemo / nemo_name).is_file():
        raise RuntimeError("Build the NVIDIA runtime first: python3 scripts/build_nemo.py")
    shutil.copy2(nemo / nemo_name, bindir / nemo_name)
    executables.append(bindir / nemo_name)
    native_libdir = stage / ("Contents/Frameworks" if system == "Darwin" else "usr/lib" if system == "Linux" else "bin")
    native_libdir.mkdir(parents=True, exist_ok=True)
    pattern = "*.dylib" if system == "Darwin" else "*.so*" if system == "Linux" else "*.dll"
    for library in nemo.glob(pattern):
        destination = native_libdir / library.name
        if destination.is_symlink(): destination.unlink()
        shutil.copy2(library, destination, follow_symlinks=True)
    if system == "Darwin":
        # NVIDIA ASR also links the existing SentencePiece dependency.
        for dependency in (Path("/opt/homebrew/lib"), Path("/usr/local/lib")):
            for library in dependency.glob("libsentencepiece*.dylib"):
                if not (native_libdir / library.name).exists(): shutil.copy2(library,native_libdir/library.name)
    if system == "Darwin":
        # SentencePiece can bring a different Abseil ABI than the translation worker.
        # Copy only the dependency closure referenced by the shipped native libraries.
        pending = list(native_libdir.glob("*.dylib"))
        visited = set()
        while pending:
            library = pending.pop()
            if library in visited: continue
            visited.add(library)
            for line in subprocess.check_output(["otool", "-L", str(library)], text=True).splitlines()[1:]:
                dependency = line.strip().split(" (", 1)[0]
                if not dependency.startswith(("/opt/homebrew/", "/usr/local/")): continue
                source = Path(dependency)
                destination = native_libdir / source.name
                if not destination.exists():
                    shutil.copy2(source, destination)
                    pending.append(destination)
    notices = stage / ("Contents/Resources" if system == "Darwin" else "licenses")
    notices.mkdir(parents=True, exist_ok=True)
    bundled_models = stage / ("Contents/Resources/models" if system == "Darwin" else "usr/share/subsgen/models" if system == "Linux" else "bin/models")
    for manifest in (ROOT / "packaging/models").glob("*/manifest.json"):
        model = json.loads(manifest.read_text())
        destination = bundled_models / model["id"]
        destination.mkdir(parents=True, exist_ok=True)
        for entry in model["files"]:
            source = ROOT / ".tools/bundled-models" / model["id"] / entry["path"]
            if not source.is_file() or source.stat().st_size != entry["size_bytes"] or hashlib.sha256(source.read_bytes()).hexdigest() != entry["sha256"]:
                raise RuntimeError("Required speech detector missing or corrupt; run scripts/fetch_bundled_models.py")
            shutil.copy2(source, destination / entry["path"])
        shutil.copy2(manifest, destination / "manifest.json")
        shutil.copy2(manifest.parent / "LICENSE", destination / "LICENSE")
    shutil.copy2(ROOT / "THIRD_PARTY.md", notices)
    nemo_notices = notices / "nemo-speech"
    nemo_notices.mkdir(exist_ok=True)
    for name in ("LICENSE","NOTICE","THIRD_PARTY_NOTICES.md"):
        shutil.copy2(ROOT / ".tools/nemo/source" / name,nemo_notices / name)
    shutil.copy2(ROOT / "scripts/nemo-thread-budget.patch",nemo_notices)
    (nemo_notices / "revision.txt").write_text("97a15afa5caa9bce5baaa86c1184103877af4101\n")
    (notices / "build-info.json").write_text(json.dumps({"version": args.version, "platform": system, "architecture": platform.machine(), "signed": bool(os.getenv("SUBSGEN_SIGN_IDENTITY"))}, indent=2))
    if system == "Darwin":
        with (stage / "Contents/Info.plist").open("wb") as file:
            plistlib.dump({"CFBundleName": "SubsGen", "CFBundleDisplayName": "SubsGen", "CFBundleIdentifier": "app.subsgen.desktop", "CFBundleExecutable": "subsgen-desktop", "CFBundlePackageType": "APPL", "CFBundleShortVersionString": args.version, "CFBundleVersion": args.version, "LSMinimumSystemVersion": "13.0", "NSHighResolutionCapable": True}, file)
        # Homebrew distributes Qt modules into separate prefixes. Their QML
        # plugins reference frameworks beyond the application's own rpaths.
        libpaths = args.qt_lib_path[:]
        for prefix in (Path("/opt/homebrew/opt"), Path("/usr/local/opt")):
            libpaths.extend(prefix.glob("qt*/lib"))
        if not args.finish_macos:
            run("macdeployqt", stage, "-no-codesign", "-no-strip", f"-qmldir={ROOT / 'crates/desktop/qml'}", *[f"-libpath={p}" for p in libpaths], *[f"-executable={p}" for p in executables])
        media_plugin = stage / "Contents/PlugIns/multimedia/libffmpegmediaplugin.dylib"
        if args.qt_media_plugin:
            media_plugin.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(args.qt_media_plugin, media_plugin)
        if not media_plugin.is_file():
            raise RuntimeError("Qt FFmpeg playback plugin is missing. FFmpeg executables alone do not enable MKV playback. Use a Qt distribution with FFmpeg support or --qt-media-plugin PATH.")
        frameworks = stage / "Contents/Frameworks"
        minimum_macos = (13, 0)
        # Reject bundles that still depend on the developer's package manager.
        files = list(stage.rglob("*"))
        for file in files:
            if not file.is_file() or file.is_symlink():
                continue
            with file.open("rb") as stream:
                magic = stream.read(4)
            if magic not in (b"\xcf\xfa\xed\xfe", b"\xce\xfa\xed\xfe", b"\xca\xfe\xba\xbe", b"\xbe\xba\xfe\xca"):
                continue
            build = subprocess.check_output(["otool", "-l", str(file)], text=True)
            rpaths = re.findall(r"cmd LC_RPATH\s+cmdsize\s+\d+\s+path (.*?) \(offset", build)
            for rpath in rpaths:
                if rpath.startswith("/") and not rpath.startswith(("/System/", "/usr/lib/")):
                    run("install_name_tool", "-delete_rpath", rpath, file)
            if file.parent == bindir and "@executable_path/../Frameworks" not in rpaths:
                run("install_name_tool", "-add_rpath", "@executable_path/../Frameworks", file)
            versions = re.findall(r"\bminos\s+([\d.]+)", build)
            versions += re.findall(r"LC_VERSION_MIN_MACOSX\s+cmdsize\s+\d+\s+version\s+([\d.]+)", build)
            for version in versions:
                minimum_macos = max(minimum_macos, tuple(map(int, version.split("."))))
            deps = subprocess.check_output(["otool", "-L", str(file)], text=True).splitlines()[1:]
            library_id = subprocess.check_output(["otool", "-D", str(file)], text=True).splitlines()[1:]
            library_id = library_id[0] if library_id else None
            for line in deps:
                dependency = line.strip().split(" (", 1)[0]
                if dependency == library_id:
                    if file.is_relative_to(frameworks):
                        run("install_name_tool", "-id", "@rpath/" + str(file.relative_to(frameworks)), file)
                    continue
                if dependency.startswith(("/opt/", "/usr/local/", str(ROOT))):
                    match = re.search(r"([^/]+\.framework/.*)$", dependency)
                    relative = match.group(1) if match else Path(dependency).name
                    if not (frameworks / relative).exists():
                        raise RuntimeError(f"Unbundled dependency in {file}: {dependency}")
                    run("install_name_tool", "-change", dependency, "@rpath/" + relative, file)
                if dependency.startswith("@rpath/"):
                    relative = dependency.removeprefix("@rpath/")
                    if not (frameworks / relative).exists():
                        framework = relative.split("/", 1)[0]
                        source = next((p / framework for p in libpaths if (p / relative).exists()), None)
                        if source is None or not framework.endswith(".framework"):
                            raise RuntimeError(f"Missing bundled dependency in {file}: {dependency}")
                        shutil.copytree(source, frameworks / framework, symlinks=True)
                        files.extend((frameworks / framework).rglob("*"))
        with (stage / "Contents/Info.plist").open("rb") as file:
            info = plistlib.load(file)
        info["LSMinimumSystemVersion"] = ".".join(map(str, minimum_macos))
        with (stage / "Contents/Info.plist").open("wb") as file:
            plistlib.dump(info, file)
        print(f"Bundled dependencies require macOS {info['LSMinimumSystemVersion']} or newer", flush=True)
        identity = os.getenv("SUBSGEN_SIGN_IDENTITY")
        if identity:
            for binary in executables:
                run("codesign", "--force", "--options", "runtime", "--timestamp", "--sign", identity, binary)
            run("codesign", "--force", "--deep", "--options", "runtime", "--timestamp", "--sign", identity, stage)
            run("codesign", "--verify", "--deep", "--strict", stage)
        else:
            run("codesign", "--force", "--deep", "--sign", "-", stage)
        run("codesign", "--verify", "--deep", "--strict", stage)
        if args.app_only:
            print(f"Application written to {stage}")
            return
        dmg = dist / f"SubsGen-{args.version}-{platform.machine()}.dmg"
        run("hdiutil", "create", "-volname", "SubsGen", "-srcfolder", stage, "-ov", "-format", "UDZO", dmg)
        if os.getenv("SUBSGEN_NOTARY_PROFILE"):
            if not identity:
                raise RuntimeError("Notarization requires SUBSGEN_SIGN_IDENTITY")
            run("xcrun", "notarytool", "submit", dmg, "--keychain-profile", os.environ["SUBSGEN_NOTARY_PROFILE"], "--wait")
            run("xcrun", "stapler", "staple", dmg)
    elif system == "Windows":
        native = Path(os.getenv("SUBSGEN_NATIVE_PREFIX", ROOT / ".tools/native"))
        for directory in (native / "bin", native / "lib"):
            for dll in directory.glob("*.dll"):
                shutil.copy2(dll, bindir)
        run("windeployqt", "--release", "--qmldir", ROOT / "crates/desktop/qml", bindir / "subsgen-desktop.exe")
        if not list(bindir.rglob("ffmpegmediaplugin.dll")):
            raise RuntimeError("Qt FFmpeg playback plugin is missing from the Windows package")
        run("iscc", f"/DAppVersion={args.version}", f"/DStageDir={stage}", f"/DOutputDir={dist}", ROOT / "packaging/windows.iss")
        if os.getenv("SUBSGEN_WINDOWS_CERT_THUMBPRINT"):
            run("signtool", "sign", "/sha1", os.environ["SUBSGEN_WINDOWS_CERT_THUMBPRINT"], "/fd", "SHA256", "/tr", "http://timestamp.digicert.com", "/td", "SHA256", dist / "SubsGen-Setup.exe")
    else:
        shutil.copy2(ROOT / "packaging/subsgen.desktop", stage / "subsgen.desktop")
        shutil.copy2(ROOT / "packaging/subsgen.svg", stage / "subsgen.svg")
        tool = os.getenv("LINUXDEPLOY", "linuxdeploy")
        env = dict(os.environ, QML_SOURCES_PATHS=str(ROOT / "crates/desktop/qml"), OUTPUT=str(dist / f"SubsGen-{args.version}-x86_64.AppImage"))
        subprocess.run([tool, "--appdir", str(stage), *[arg for exe in executables for arg in ("--executable", str(exe))], "--desktop-file", str(stage / "subsgen.desktop"), "--icon-file", str(stage / "subsgen.svg"), "--plugin", "qt", "--output", "appimage"], env=env, check=True)
        if not list(stage.rglob("libffmpegmediaplugin.so")):
            raise RuntimeError("Qt FFmpeg playback plugin is missing from the Linux package; do not distribute the generated AppImage")
    print(f"Package written to {dist}")

if __name__ == "__main__":
    main()
