mod backend;
use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QUrl};
use std::path::PathBuf;

const APP_ICON_PNG: &[u8] = include_bytes!("../resources/appicon.png");

extern "C" {
    fn subsgen_configure_app(icon_data: *const u8, icon_len: usize);
}

fn ffmpeg_plugin_root() -> Option<PathBuf> {
    let plugin = if cfg!(target_os = "macos") {
        "libffmpegmediaplugin.dylib"
    } else if cfg!(target_os = "windows") {
        "ffmpegmediaplugin.dll"
    } else {
        "libffmpegmediaplugin.so"
    };
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            roots.push(parent.join("../PlugIns"));
            roots.push(parent.join("plugins"));
            roots.push(parent.to_path_buf());
            // Dev builds (target/{release,debug}/subsgen-desktop) pick up locally built plugin.
            roots.push(parent.join("../../.tools/qt-multimedia-build/share/qt/plugins"));
        }
    }
    if let Some(paths) = std::env::var_os("QT_PLUGIN_PATH") {
        roots.extend(std::env::split_paths(&paths));
    }
    if cfg!(target_os = "macos") {
        roots.push(PathBuf::from(
            "/opt/homebrew/opt/qtmultimedia/share/qt/plugins",
        ));
        roots.push(PathBuf::from(
            "/usr/local/opt/qtmultimedia/share/qt/plugins",
        ));
    }
    roots
        .into_iter()
        .find(|root| root.join("multimedia").join(plugin).is_file())
}

fn main() {
    subsgen_core::process_guard::install_signal_handlers();
    // Prefer the full-format FFmpeg backend when available (needed for MKV on macOS),
    // falling back to the platform backend in dev builds that ship only libdarwinmediaplugin.
    if let Some(plugin_root) = ffmpeg_plugin_root() {
        let mut paths = vec![plugin_root];
        if let Some(existing) = std::env::var_os("QT_PLUGIN_PATH") {
            paths.extend(std::env::split_paths(&existing));
        }
        if let Ok(joined) = std::env::join_paths(paths) {
            std::env::set_var("QT_PLUGIN_PATH", joined);
        }
        if std::env::var_os("QT_MEDIA_BACKEND").is_none() {
            std::env::set_var("QT_MEDIA_BACKEND", "ffmpeg");
        }
    }
    if std::env::var_os("QT_QUICK_CONTROLS_STYLE").is_none() {
        std::env::set_var("QT_QUICK_CONTROLS_STYLE", "Basic");
    }
    let mut app = QGuiApplication::new();
    unsafe {
        subsgen_configure_app(APP_ICON_PNG.as_ptr(), APP_ICON_PNG.len());
    }
    let mut engine = QQmlApplicationEngine::new();
    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from("qrc:/qt/qml/app/subsgen/qml/Main.qml"));
    }
    if let Some(app) = app.as_mut() {
        app.exec();
    }
    // Destroy QML engine & BackendRust and force-terminate any active model worker
    // subprocesses so zero RAM/VRAM/ANE model memory remains allocated after exit.
    drop(engine);
    subsgen_core::terminate_all_children();
}
