//! Preferences (§2.6): reads and writes `config.toml` for the Preferences window. The checks
//! and the text editing are in `kyko_core::prefs`; this is the file and the process.
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

use kyko_core::config::Config;
use kyko_core::{paths, prefs};
use serde_json::json;

fn env(k: &str) -> Option<OsString> {
    std::env::var_os(k)
}

fn config_path() -> Result<PathBuf, String> {
    paths::config_path(env).ok_or_else(|| "no config folder (HOME is not set)".to_string())
}

/// The file's text; a missing file is empty.
fn read(path: &std::path::Path) -> Result<String, String> {
    match std::fs::read_to_string(path) {
        Ok(t) => Ok(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(format!("cannot read {}: {e}", path.display())),
    }
}

/// `{values: {key: value}, error: ""}`: the settings now; `error` says why the file cannot be
/// read when it does not parse (the values are then the defaults).
/// The font the terminal draws with now, as `terminal.font_now`: what an empty Font field shows
/// greyed, so "follows the theme" names the theme's font.
fn with_theme_font(mut v: serde_json::Value) -> serde_json::Value {
    v["terminal.font_now"] = json!(crate::bridge::look().font);
    v
}

pub fn values() -> String {
    let path = config_path();
    let loaded = path
        .as_ref()
        .map_err(Clone::clone)
        .and_then(|p| read(p))
        .and_then(|t| {
            Config::parse(&t).map_err(|e| format!("config.toml line {}: {}", e.line, e.message))
        });
    match loaded {
        Ok(l) => json!({"values": with_theme_font(prefs::values_json(&l.config)), "error": ""}),
        Err(e) => {
            json!({"values": with_theme_font(prefs::values_json(&Config::default())), "error": e})
        }
    }
    .to_string()
}

/// Applies `change` to the file; "" when written, else why not.
fn edit(f: impl FnOnce(&str) -> Result<String, String>) -> String {
    let run = || -> Result<(), String> {
        let path = config_path()?;
        let new = f(&read(&path)?)?;
        kyko_core::configedit::write(&path, &new).map_err(|e| format!("cannot write: {e}"))
    };
    run().err().unwrap_or_default()
}

pub fn set(key: &str, json: &str) -> String {
    match serde_json::from_str(json) {
        Ok(v) => edit(|text| prefs::change(text, key, &v)),
        Err(e) => format!("bad value: {e}"),
    }
}

pub fn reset(page: &str) -> String {
    edit(|text| prefs::reset_page(text, page))
}

/// The keys uQ Settings' kyko page may change with `kyko config set`.
const CLI_KEYS: &[&str] = &[
    "window.position",
    "window.shape",
    "window.dim_pct",
    "window.width_pct",
    "window.height_pct",
    "window.side_width_pct",
    "window.side_height_pct",
    "window.center_width_pct",
    "window.center_height_pct",
    "window.above_fullscreen",
    "window.hide_on_focus_loss",
    "window.animations",
];

/// `kyko config show --json`: `{values, error}` as Preferences reads them, for uQ Settings.
pub fn cli_show() -> String {
    let loaded = config_path().and_then(|p| read(&p)).and_then(|t| {
        Config::parse(&t).map_err(|e| format!("config.toml line {}: {}", e.line, e.message))
    });
    match loaded {
        Ok(l) => json!({"values": prefs::values_json(&l.config), "error": ""}),
        Err(e) => json!({"values": prefs::values_json(&Config::default()), "error": e}),
    }
    .to_string()
}

/// `kyko config set KEY VALUE --json`: VALUE is `true`, `false`, a whole number, or a word.
/// Answers `{"ok": true}` or `{"ok": false, "error": ...}`.
pub fn cli_set(key: &str, value: &str) -> (bool, String) {
    let err = if !CLI_KEYS.contains(&key) {
        format!("{key} cannot be set from the command line")
    } else {
        let v = match value {
            "true" => json!(true),
            "false" => json!(false),
            _ => value
                .parse::<i64>()
                .map_or_else(|_| json!(value), |n| json!(n)),
        };
        edit(|text| prefs::change(text, key, &v))
    };
    let ok = err.is_empty();
    let out = if ok {
        json!({"ok": true})
    } else {
        json!({"ok": false, "error": err})
    };
    (ok, out.to_string())
}

/// The Preferences window: no sessions, no `kykod`; it only edits `config.toml`.
pub fn window(page: String, shell: String) -> ExitCode {
    crate::bridge::set_prefs_page(page);
    use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QUrl};
    let launch = crate::session::Launch {
        shell: shell.clone(),
        args: Vec::new(),
        cwd: String::new(),
        login_shell: shell.clone(),
        persistent: false,
        startup: Vec::new(),
    };
    crate::bridge::configure(
        PathBuf::new(),
        launch,
        crate::appearance::load(),
        String::new(),
    );
    let mut app = QGuiApplication::new();
    crate::bridge::app_set_id("org.kyko.Kyko.Preferences");
    // Scrolling the window never changes the settings the pointer passes over.
    crate::bridge::uqwheel_guard_quick();
    crate::bridge::grid_register();
    let mut engine = QQmlApplicationEngine::new();
    if let Some(e) = engine.as_mut() {
        e.load(&QUrl::from("qrc:/qt/qml/org/kyko/app/qml/Preferences.qml"));
    }
    let code = app.as_mut().map_or(1, |a| a.exec());
    ExitCode::from(u8::try_from(code & 0xff).unwrap_or(1))
}

/// Opens the Preferences window as its own process.
pub fn open() {
    if let Ok(exe) = std::env::current_exe()
        && let Ok(mut child) = std::process::Command::new(exe)
            .arg("preferences")
            .stdin(std::process::Stdio::null())
            .spawn()
    {
        // Reaped when the window closes.
        std::thread::spawn(move || {
            let _ = child.wait();
        });
    }
}
