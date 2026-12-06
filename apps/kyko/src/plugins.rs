//! The Preferences window's Plugins page: its state as JSON, and the slow changes (a git clone,
//! an update) run as `kyko plugins … --json` in a child process, so the window stays live.
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

use kyko_core::plugins::{report, store::Store};
use serde_json::json;

static PAGE: Mutex<String> = Mutex::new(String::new());
static RUNNING: Mutex<Option<Child>> = Mutex::new(None);

/// The page Preferences opens on (`kyko preferences --page plugins`).
pub fn set_page(page: String) {
    *PAGE.lock().unwrap() = page;
}

pub fn page() -> String {
    PAGE.lock().unwrap().clone()
}

fn shell() -> String {
    std::env::var("SHELL").unwrap_or_default()
}

/// The page's state: the chosen plugins in each shell, and the catalog.
pub fn state() -> String {
    let Some(store) = Store::from_env() else {
        return json!({"error": "no data folder (HOME is not set)", "plugins": [], "catalog": []})
            .to_string();
    };
    let (list, error) = match store.list() {
        Ok(l) => (l, String::new()),
        Err(e) => (Default::default(), e),
    };
    let (plugins, error) = match store.write(&list) {
        Ok(p) => (p, error),
        Err(e) => (Vec::new(), e),
    };
    report::json(&plugins, &shell(), &error, &report::on_path).to_string()
}

/// Starts `kyko plugins <args> --json`; `args` is a JSON list of words. "" when it started, else
/// why not.
pub fn start(args: &str) -> String {
    let mut running = RUNNING.lock().unwrap();
    if running
        .as_mut()
        .is_some_and(|c| matches!(c.try_wait(), Ok(None)))
    {
        return "kyko is still busy with the last change".into();
    }
    let words: Vec<String> = match serde_json::from_str(args) {
        Ok(w) => w,
        Err(e) => return format!("bad request: {e}"),
    };
    let exe = match std::env::current_exe() {
        Ok(e) => e,
        Err(e) => return format!("cannot find kyko: {e}"),
    };
    match Command::new(exe)
        .arg("plugins")
        .args(words)
        .arg("--json")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(child) => {
            *running = Some(child);
            String::new()
        }
        Err(e) => format!("cannot run kyko plugins: {e}"),
    }
}

/// `{"busy": true}` while the change runs; then once `{"busy": false, "ok", "error",
/// "message"}`; `{"busy": false}` when nothing ran.
pub fn poll() -> String {
    let mut running = RUNNING.lock().unwrap();
    let Some(child) = running.as_mut() else {
        return json!({"busy": false}).to_string();
    };
    if matches!(child.try_wait(), Ok(None)) {
        return json!({"busy": true}).to_string();
    }
    let child = running.take().expect("checked above");
    let out = child
        .wait_with_output()
        .map(|o| o.stdout)
        .unwrap_or_default();
    let mut v: serde_json::Value = serde_json::from_slice(&out).unwrap_or_else(
        |_| json!({"ok": false, "error": "kyko plugins stopped without an answer"}),
    );
    v["busy"] = json!(false);
    v.to_string()
}
