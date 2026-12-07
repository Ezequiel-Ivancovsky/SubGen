#!/usr/bin/env python3
"""Build the missing FFmpeg player plugin matching the installed Homebrew Qt 6 build."""
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[1]
TOOLS = ROOT / ".tools"

PINNED_REVISIONS = {
    "6.11.2": "6f162ccac1425edbd7b4d1582fabab5973b43d6c",
    "6.12.1": "1469cb18a238c2f3c442cc1a66e75a1dbf55e717",
}


def run(*args):
    subprocess.run(list(map(str, args)), check=True)


def checkout(name, url, ref, pinned_sha=None):
    source = TOOLS / name
    if not source.exists():
        source.mkdir(parents=True)
        run("git", "-C", source, "init", "-q")
        run("git", "-C", source, "remote", "add", "origin", url)
    current = subprocess.run(
        ["git", "-C", str(source), "rev-parse", "HEAD"],
        capture_output=True,
        text=True,
    )
    need_fetch = True
    if pinned_sha and current.returncode == 0 and current.stdout.strip() == pinned_sha:
        need_fetch = False
    elif not pinned_sha and current.returncode == 0:
        tag_check = subprocess.run(
            ["git", "-C", str(source), "describe", "--tags", "--exact-match", "HEAD"],
            capture_output=True,
            text=True,
        )
        if tag_check.returncode == 0 and tag_check.stdout.strip() == ref:
            need_fetch = False
    if need_fetch:
        run("git", "-C", source, "fetch", "--depth", "1", "origin", ref)
        run("git", "-C", source, "checkout", "--force", "--detach", "FETCH_HEAD")
    if pinned_sha:
        actual = subprocess.check_output(["git", "-C", str(source), "rev-parse", "HEAD"], text=True).strip()
        if actual != pinned_sha:
            raise RuntimeError(f"{source} must be checked out at {pinned_sha}; found {actual}")
    return source


def main():
    version = subprocess.check_output(["qmake", "-query", "QT_VERSION"], text=True).strip()
    if not version.startswith("6."):
        raise RuntimeError(f"Expected Qt 6.x; found {version}")
    brew = Path(subprocess.check_output(["brew", "--prefix"], text=True).strip()) / "opt"
    pinned = PINNED_REVISIONS.get(version)
    ref = pinned if pinned else f"refs/tags/v{version}"
    source = checkout("qtmultimedia", "https://github.com/qt/qtmultimedia.git", ref, pinned_sha=pinned)
    headers = checkout(
        "Vulkan-Headers",
        "https://github.com/KhronosGroup/Vulkan-Headers.git",
        "6802bb4733b63ed5efd3adb308a6c885ef180ea1",
        pinned_sha="6802bb4733b63ed5efd3adb308a6c885ef180ea1",
    )
    build = TOOLS / "qt-multimedia-build"
    stamp = build / ".qt-version"
    if build.exists() and (not stamp.is_file() or stamp.read_text().strip() != version):
        shutil.rmtree(build)
    sdk = next(Path("/Library/Developer/CommandLineTools/SDKs").glob("MacOSX26.*.sdk"), None)
    if sdk is None:
        sdk = Path(subprocess.check_output(["xcrun", "--sdk", "macosx", "--show-sdk-path"], text=True).strip())
    run("cmake", "-S", source, "-B", build,
        "-DCMAKE_BUILD_TYPE=Release", f"-DCMAKE_INSTALL_PREFIX={TOOLS / 'qt-multimedia'}",
        f"-DCMAKE_OSX_SYSROOT={sdk}", "-DCMAKE_OSX_DEPLOYMENT_TARGET=13.0",
        "-DCMAKE_PREFIX_PATH=" + ";".join(str(brew / p) for p in ("qtbase", "qtdeclarative", "qtshadertools", "qtmultimedia")),
        f"-DQt6ShaderTools_DIR={brew / 'qtshadertools/lib/cmake/Qt6ShaderTools'}",
        f"-DQt6ShaderToolsTools_DIR={brew / 'qtshadertools/lib/cmake/Qt6ShaderToolsTools'}",
        f"-DFFMPEG_DIR={brew / 'ffmpeg'}", "-DFEATURE_ffmpeg=ON",
        f"-DVulkan_INCLUDE_DIR={headers / 'include'}",
        f"-DCMAKE_CXX_FLAGS=-I{headers / 'include'}", f"-DCMAKE_OBJCXX_FLAGS=-I{headers / 'include'}",
        "-DQT_BUILD_TESTS=OFF", "-DQT_BUILD_EXAMPLES=OFF")
    run("cmake", "--build", build, "--target", "QFFmpegMediaPlugin", "--parallel", "6")
    plugin = build / "share/qt/plugins/multimedia/libffmpegmediaplugin.dylib"
    # Point QtMultimedia directly to Homebrew's framework so dev builds never load
    # a second copy from the build tree alongside the app's linked framework.
    run(
        "install_name_tool",
        "-change",
        "@rpath/QtMultimedia.framework/Versions/A/QtMultimedia",
        str(brew / "qtmultimedia/lib/QtMultimedia.framework/Versions/A/QtMultimedia"),
        plugin,
    )
    run("codesign", "--force", "--sign", "-", plugin)
    stamp.write_text(version + "\n")
    print("Plugin:", plugin)


if __name__ == "__main__":
    main()
