//! Is a password prompt holding the keyboard? A command run in kyko often asks for a password in
//! a window of its own: run0, pkexec and systemctl through the polkit agent (uQ's is the
//! `uq-polkit` layer), git and gpg through pinentry, ssh through an askpass helper, the keyring
//! through gcr-prompter. When the drop-down loses the keyboard to one of these it stays open, so
//! the command's progress is still in sight once the password is in.
//!
//! The compositor is asked over its own socket: Hyprland for its layers and active window, sway
//! for its focused window. Elsewhere, or when the socket does not answer, the answer is no.
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

/// Words in the app id, window class or layer namespace of a password prompt.
const PROMPT_WORDS: &[&str] = &[
    "polkit", // uq-polkit, hyprpolkitagent, polkit-kde-…, polkit-gnome-…, lxpolkit
    "pinentry",
    "askpass", // ssh-askpass, ksshaskpass
    "gcr-prompter",
    "kwallet",
    "keyring",
    "soteria",
    "kdesu",
];

/// True when `name` (an app id, window class or layer namespace) belongs to a password prompt.
pub fn is_prompt(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    !name.is_empty() && PROMPT_WORDS.iter().any(|w| name.contains(w))
}

/// True when a password prompt has the keyboard, or a prompt layer is on screen.
pub fn prompt_open() -> bool {
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    if let (Some(sig), Some(run)) = (env("HYPRLAND_INSTANCE_SIGNATURE"), env("XDG_RUNTIME_DIR")) {
        let sock = Path::new(&run).join("hypr").join(sig).join(".socket.sock");
        return hyprland_prompt(&sock);
    }
    if let Some(sock) = env("SWAYSOCK") {
        return sway_prompt(&PathBuf::from(sock));
    }
    false
}

fn hyprland_prompt(sock: &Path) -> bool {
    let ask = |req: &str| -> Option<Value> {
        let mut s = UnixStream::connect(sock).ok()?;
        s.set_read_timeout(Some(Duration::from_millis(300))).ok()?;
        s.write_all(req.as_bytes()).ok()?;
        let mut out = String::new();
        s.read_to_string(&mut out).ok()?;
        serde_json::from_str(&out).ok()
    };
    ask("j/layers").is_some_and(|v| layers_have_prompt(&v))
        || ask("j/activewindow").is_some_and(|v| window_is_prompt(&v))
}

/// `j/layers`: `{monitor: {levels: {"0": [{namespace, …}], …}}}`.
pub fn layers_have_prompt(layers: &Value) -> bool {
    let Some(monitors) = layers.as_object() else {
        return false;
    };
    monitors.values().any(|m| {
        m["levels"].as_object().is_some_and(|levels| {
            levels.values().any(|l| {
                l.as_array().is_some_and(|list| {
                    list.iter()
                        .any(|s| s["namespace"].as_str().is_some_and(is_prompt))
                })
            })
        })
    })
}

/// `j/activewindow` (Hyprland) or a sway tree node: its class or app id.
pub fn window_is_prompt(w: &Value) -> bool {
    ["class", "initialClass", "app_id"]
        .iter()
        .any(|k| w[k].as_str().is_some_and(is_prompt))
        || w["window_properties"]["class"]
            .as_str()
            .is_some_and(is_prompt)
}

fn sway_prompt(sock: &Path) -> bool {
    const GET_TREE: u32 = 4;
    let tree = (|| -> Option<Value> {
        let mut s = UnixStream::connect(sock).ok()?;
        s.set_read_timeout(Some(Duration::from_millis(300))).ok()?;
        let mut msg = b"i3-ipc".to_vec();
        msg.extend_from_slice(&0u32.to_ne_bytes());
        msg.extend_from_slice(&GET_TREE.to_ne_bytes());
        s.write_all(&msg).ok()?;
        let mut head = [0u8; 14];
        s.read_exact(&mut head).ok()?;
        let len = u32::from_ne_bytes(head[6..10].try_into().ok()?) as usize;
        let mut body = vec![0u8; len];
        s.read_exact(&mut body).ok()?;
        serde_json::from_slice(&body).ok()
    })();
    tree.as_ref()
        .and_then(focused)
        .is_some_and(window_is_prompt)
}

/// The focused node of a sway tree.
pub fn focused(node: &Value) -> Option<&Value> {
    if node["focused"].as_bool() == Some(true) {
        return Some(node);
    }
    ["nodes", "floating_nodes"]
        .iter()
        .filter_map(|k| node[k].as_array())
        .flatten()
        .find_map(focused)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn prompts_by_name() {
        for n in [
            "uq-polkit",
            "hyprpolkitagent",
            "org.kde.polkit-kde-authentication-agent-1",
            "polkit-gnome-authentication-agent-1",
            "lxpolkit",
            "pinentry-qt",
            "org.gnupg.pinentry-qt",
            "ksshaskpass",
            "gcr-prompter",
            "org.kde.kwalletd6",
        ] {
            assert!(is_prompt(n), "{n}");
        }
        for n in [
            "",
            "kyko",
            "firefox",
            "uq-bar",
            "org.kde.dolphin",
            "uq-bar-popup",
        ] {
            assert!(!is_prompt(n), "{n}");
        }
    }

    #[test]
    fn hyprland_layers() {
        let with = json!({"DP-1": {"levels": {"0": [], "3": [
            {"namespace": "kyko"}, {"namespace": "uq-polkit"}]}}});
        let without = json!({"DP-1": {"levels": {"2": [{"namespace": "uq-bar"}],
            "3": [{"namespace": "kyko"}]}}});
        assert!(layers_have_prompt(&with));
        assert!(!layers_have_prompt(&without));
        assert!(!layers_have_prompt(&json!({})));
    }

    #[test]
    fn hyprland_active_window() {
        assert!(window_is_prompt(
            &json!({"class": "gcr-prompter", "title": "Unlock"})
        ));
        assert!(!window_is_prompt(&json!({"class": "firefox"})));
        assert!(!window_is_prompt(&json!({})));
    }

    #[test]
    fn sway_focused_window() {
        let tree = json!({"focused": false, "nodes": [{"focused": false, "nodes": [
            {"focused": false, "app_id": "firefox", "nodes": []}],
            "floating_nodes": [{"focused": true, "app_id": "pinentry-qt", "nodes": []}]}]});
        assert_eq!(focused(&tree).unwrap()["app_id"], "pinentry-qt");
        assert!(window_is_prompt(focused(&tree).unwrap()));
        let xwayland = json!({"focused": true, "window_properties": {"class": "Ssh-askpass"}});
        assert!(window_is_prompt(&xwayland));
    }
}
