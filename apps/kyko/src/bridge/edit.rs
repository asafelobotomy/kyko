//! Editing from the window: the right-click menu and edit buttons, smart Ctrl+C and Ctrl+V,
//! Shift+Insert, and taking a suggestion with Right, End or Ctrl+Right.

use super::*;
use crate::session::{EditOp, suggest};

/// Qt's key codes for the keys handled here.
const KEY_C: u32 = 0x43;
const KEY_V: u32 = 0x56;
const KEY_F: u32 = 0x46;
const KEY_INSERT: u32 = 0x0100_0006;
const KEY_END: u32 = 0x0100_0011;
const KEY_RIGHT: u32 = 0x0100_0014;
const KEY_F10: u32 = 0x0100_0039;
const KEY_MENU: u32 = 0x0100_0055;

/// Asks the window to open the export box (see `Workspace.qml`).
pub(crate) const OPEN_EXPORT: i32 = 10;
/// Asks the window to open the edit menu over the focused pane.
pub(crate) const OPEN_MENU: i32 = 11;

fn focused(w: &Workspace) -> u32 {
    w.shared.lock().unwrap().focused
}

/// Runs an edit command and shows what it said.
pub(crate) fn edit_in(w: &Workspace, pane: u32, op: EditOp) {
    let said = w.edit(pane, op);
    if !said.is_empty() {
        ffi::controller_toast(&said);
    }
}

/// An edit from the menu or the buttons, on the focused pane: `copy`, `cut`, `paste`,
/// `copy_all`, `select_all` or `export`.
pub(crate) fn kyko_edit(op: &str) {
    let Some(w) = WORKSPACE.get() else { return };
    let pane = focused(w);
    let op = match op {
        "copy" => EditOp::Copy { clear: false },
        "cut" => EditOp::Cut,
        "copy_all" => EditOp::CopyAll,
        "select_all" => EditOp::SelectAll,
        "paste" => return ffi::controller_paste(pane),
        "export" => return ffi::controller_send(OPEN_EXPORT),
        _ => return,
    };
    edit_in(w, pane, op);
}

/// The focused pane has a selection: the menu greys out Copy without one.
pub(crate) fn kyko_has_selection() -> bool {
    WORKSPACE.get().is_some_and(|w| {
        let sh = w.shared.lock().unwrap();
        sh.frames.get(&sh.focused).is_some_and(|f| f.selection)
    })
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}

/// Where the export box offers to save, with `~` for the home folder.
pub(crate) fn kyko_export_path() -> String {
    let docs = std::process::Command::new("xdg-user-dir")
        .arg("DOCUMENTS")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| PathBuf::from(s.trim()))
        .filter(|p| p.is_absolute());
    let home = home();
    let docs = docs.or_else(|| Some(home.join("Documents")));
    let now = std::process::Command::new("date")
        .arg("+%Y-%m-%d-%H%M")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "scrollback".into());
    let path = crate::session::export_path(&home, docs, &now);
    match path.strip_prefix(&home) {
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

/// Saves the focused pane's scrollback to `typed` (`~` allowed); says how it went.
pub(crate) fn kyko_export_to(typed: &str) -> String {
    let Some(w) = WORKSPACE.get() else {
        return String::new();
    };
    let typed = typed.trim();
    if typed.is_empty() {
        return "Type a file name".into();
    }
    let path = crate::session::expand_home(typed, &home());
    w.edit(focused(w), EditOp::Export(path))
}

/// Keys kyko takes for editing before the program sees them; true when it took the key.
pub(crate) fn edit_key(w: &Workspace, pane: u32, key: u32, mods: u8, event: u8) -> bool {
    if event == keys::RELEASE {
        return false;
    }
    let (selection, alt_screen, suggest) = {
        let sh = w.shared.lock().unwrap();
        match sh.frames.get(&pane) {
            Some(f) => (f.selection, f.alt_screen, f.suggest.clone()),
            None => return false,
        }
    };
    // A suggestion: Right or End takes all of it, Ctrl+Right or Alt+F one word.
    if let Some((_, _, rest)) = suggest {
        let take = match (key, mods) {
            (KEY_RIGHT | KEY_END, 0) => Some(rest.as_str()),
            (KEY_RIGHT, keys::CTRL) | (KEY_F, keys::ALT) => Some(suggest::next_word(&rest)),
            _ => None,
        };
        if let Some(t) = take {
            w.typed(pane, t.as_bytes().to_vec());
            return true;
        }
    }
    match (key, mods) {
        (KEY_INSERT, keys::CTRL) => edit_in(w, pane, EditOp::Copy { clear: false }),
        (KEY_INSERT, keys::SHIFT) => ffi::controller_paste(pane),
        (KEY_MENU, 0) | (KEY_F10, keys::SHIFT) => ffi::controller_send(OPEN_MENU),
        _ if !look().smart_copy_paste => return false,
        // Ctrl+C copies while text is selected; with nothing selected it is the program's.
        (KEY_C, keys::CTRL) if selection => edit_in(w, pane, EditOp::Copy { clear: true }),
        // Ctrl+V pastes, except in full-screen programs (an editor's own Ctrl+V).
        (KEY_V, keys::CTRL) if !alt_screen => ffi::controller_paste(pane),
        _ => return false,
    }
    true
}

/// The rest of a suggestion over the cells after the cursor, faded towards the background.
pub(crate) fn draw_suggestion(
    suggest: &(u16, u16, String),
    cols: u16,
    out: &mut [ffi::FfiCell],
    extras: &mut Vec<ffi::FfiExtra>,
) {
    let l = look();
    let fade = blend(l.colors.fg, l.colors.bg, 0.45);
    let (col, row, text) = suggest;
    for (k, ch) in text.chars().enumerate() {
        let c = usize::from(*col) + k;
        // A wide character would need two cells; the suggestion stops before one.
        if c >= usize::from(cols) || unicode_wide(ch) {
            break;
        }
        let i = usize::from(*row) * usize::from(cols) + c;
        if let Some(cell) = out.get_mut(i) {
            cell.ch = ch as u32;
            cell.fg = fade;
            cell.flags = kyko_term::ITALIC;
            cell.underline = kyko_term::UL_NONE;
            extras.retain(|e| e.index as usize != i);
        }
    }
}

/// Colours over what is typed, the way fish colours its command line, only on cells the shell
/// left in the plain colour (a shell that colours its own line keeps its colours).
pub(crate) fn draw_marks(
    marks: &[(u16, u16, kyko_core::highlight::Kind)],
    cols: u16,
    out: &mut [ffi::FfiCell],
) {
    use kyko_core::highlight::Kind;
    let l = look();
    let ansi = &l.colors.ansi;
    for &(col, row, kind) in marks {
        let i = usize::from(row) * usize::from(cols) + usize::from(col);
        let Some(cell) = out.get_mut(i) else { continue };
        if cell.fg != l.colors.fg {
            continue;
        }
        match kind {
            Kind::Command => cell.fg = ansi[2],
            Kind::Unknown => cell.fg = ansi[1],
            Kind::Option => cell.fg = ansi[6],
            Kind::Quoted => cell.fg = ansi[3],
            Kind::Operator => cell.fg = ansi[5],
            Kind::Path => {
                cell.underline = kyko_term::UL_SINGLE;
                cell.underline_color = 0;
            }
        }
    }
}

/// East Asian wide characters and emoji, roughly: enough to stop a suggestion before one.
fn unicode_wide(ch: char) -> bool {
    matches!(u32::from(ch),
        0x1100..=0x115f | 0x2e80..=0xa4cf | 0xac00..=0xd7a3 | 0xf900..=0xfaff | 0xfe30..=0xfe4f
        | 0xff00..=0xff60 | 0xffe0..=0xffe6 | 0x1f300..=0x1faff | 0x20000..=0x3fffd)
}

/// `a` moved `t` of the way towards `b`, both 0xRRGGBB.
fn blend(a: u32, b: u32, t: f32) -> u32 {
    let ch = |v: u32, s: u32| ((v >> s) & 0xff) as f32;
    let mix = |s: u32| ((ch(a, s) * (1.0 - t) + ch(b, s) * t).round() as u32) << s;
    mix(16) | mix(8) | mix(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blend_goes_between_colours() {
        assert_eq!(blend(0xffffff, 0x000000, 0.5), 0x808080);
        assert_eq!(blend(0x102030, 0x102030, 0.45), 0x102030);
    }
}
