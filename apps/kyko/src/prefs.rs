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

/// The font the terminal draws with now, as `terminal.font_now`: what an empty Font field shows
/// greyed, so "follows the theme" names the theme's font.
fn with_theme_font(mut v: serde_json::Value) -> serde_json::Value {
    v["terminal.font_now"] = json!(crate::bridge::look().font);
    v
}

/// `{values, defaults, error}`: the settings now, by key, and what each is when it isn't set.
fn answer(values: serde_json::Value, error: &str) -> serde_json::Value {
    json!({"values": values, "defaults": prefs::values_json(&Config::default()), "error": error})
}

/// `{values, defaults, error: ""}`; `error` says why the file cannot be read when it does not
/// parse (the values are then the defaults).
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
        Ok(l) => answer(with_theme_font(prefs::values_json(&l.config)), ""),
        Err(e) => answer(with_theme_font(prefs::values_json(&Config::default())), &e),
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

/// `kyko config show --json`: `{values, defaults, error}` as Preferences reads them, for uQ Settings.
pub fn cli_show() -> String {
    let loaded = config_path().and_then(|p| read(&p)).and_then(|t| {
        Config::parse(&t).map_err(|e| format!("config.toml line {}: {}", e.line, e.message))
    });
    match loaded {
        Ok(l) => answer(prefs::values_json(&l.config), ""),
        Err(e) => answer(prefs::values_json(&Config::default()), &e),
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
    crate::plugins::set_page(page);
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

/// The Prompt page's picture: kyko's prompt as `[prompt]` in the file draws it, after a
/// command that worked and after one that failed, as rich text in the theme's colours.
pub(crate) fn kyko_prompt_preview() -> String {
    let l = crate::bridge::look();
    kyko_prompt::html::preview(&kyko_prompt::load_config(), &l.colors.ansi, l.colors.fg, 64)
}

/// Reads the theme file at `path` (kitty, Ghostty, Alacritty, Windows Terminal, iTerm2, base16
/// or Xresources) and makes it kyko's custom theme. Gives `""` when it worked, else why not.
pub fn import_theme(path: &str) -> String {
    use kyko_core::theme::import;
    let path = path.strip_prefix("file://").unwrap_or(path);
    let text = match std::fs::read(path) {
        Ok(b) if b.len() <= 1 << 20 => String::from_utf8_lossy(&b).into_owned(),
        Ok(_) => return "That file is too big to be a theme".into(),
        Err(e) => return format!("cannot read {path}: {e}"),
    };
    let Some(t) = import::import(path, &text) else {
        return "No theme found in that file: kitty, Ghostty, Alacritty, Windows Terminal, \
                iTerm2, base16 and Xresources themes are read"
            .into();
    };
    let base = import::base_for(t.background.unwrap_or(0));
    edit(|text| import::apply(text, &t, base))
}

/// `kyko theme import FILE`: shows the colours the file gives, and with `yes` (or a "y" typed)
/// makes them kyko's theme.
pub fn cli_import_theme(path: &std::path::Path, yes: bool) -> std::process::ExitCode {
    use kyko_core::theme::import;
    use std::io::Write;
    let shown = path.to_string_lossy();
    let Some(t) = std::fs::read_to_string(path)
        .ok()
        .and_then(|text| import::import(&shown, &text))
    else {
        eprintln!("kyko: no theme found in {shown}");
        return std::process::ExitCode::from(1);
    };
    let swatch = |c: Option<u32>| match c {
        Some(c) => format!(
            "\x1b[48;2;{};{};{}m    \x1b[0m",
            c >> 16,
            c >> 8 & 0xff,
            c & 0xff
        ),
        None => "    ".into(),
    };
    let (fg, bg) = (t.foreground.unwrap_or(0xffffff), t.background.unwrap_or(0));
    println!("{shown} ({} theme)\n", t.format);
    println!(
        "  \x1b[48;2;{};{};{}m\x1b[38;2;{};{};{}m  The quick brown fox jumps over the lazy dog  \x1b[0m",
        bg >> 16,
        bg >> 8 & 0xff,
        bg & 0xff,
        fg >> 16,
        fg >> 8 & 0xff,
        fg & 0xff
    );
    for row in [0..8, 8..16] {
        let cells: String = row.map(|i| swatch(t.ansi[i].or(t.ansi[i % 8]))).collect();
        println!("  {cells}");
    }
    if !yes {
        print!("\nUse it as kyko's theme? (y/n) ");
        let _ = std::io::stdout().flush();
        let mut answer = String::new();
        let _ = std::io::stdin().read_line(&mut answer);
        if !answer.trim().eq_ignore_ascii_case("y") {
            println!("Nothing was changed.");
            return std::process::ExitCode::SUCCESS;
        }
    }
    let base = import::base_for(bg);
    let err = edit(|text| import::apply(text, &t, base));
    if err.is_empty() {
        println!("Done: kyko's colours are now this theme (Preferences › Appearance › Custom).");
        std::process::ExitCode::SUCCESS
    } else {
        eprintln!("kyko: {err}");
        std::process::ExitCode::from(1)
    }
}
