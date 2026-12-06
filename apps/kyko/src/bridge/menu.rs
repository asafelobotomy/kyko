//! The completion menu (Ctrl+Space at a prompt): what the word being typed could be, each with
//! what it is, shown by `CompleteMenu.qml` under the cursor.

use super::*;
use kyko_core::complete::Candidate;

/// Asks the window to open the completion menu (see `Workspace.qml`).
pub(crate) const OPEN_COMPLETE: i32 = 12;

struct Menu {
    pane: u32,
    /// The word being typed, which a pick replaces.
    word: String,
    /// The cell under the start of the word, in pixels from the pane's corner.
    at: (u32, u32),
    items: Vec<Candidate>,
}

static MENU: Mutex<Option<Menu>> = Mutex::new(None);

/// Ctrl+Space: looks up what the word at the prompt of `pane` could be. One answer is typed
/// at once; several open the menu; none says so.
pub(crate) fn open_complete(w: &Workspace, pane: u32) {
    let (typed, cwd, cell) = {
        let sh = w.shared.lock().unwrap();
        let typed = sh.frames.get(&pane).and_then(|f| f.typed.clone());
        let cwd = sh.cwds.get(&pane).cloned().unwrap_or_default();
        (typed, cwd, sh.cell_px.unwrap_or((8, 16)))
    };
    let Some(t) = typed else {
        ffi::controller_toast("Completions show at a prompt, with the cursor after what is typed");
        return;
    };
    let items = crate::session::complete::list(&cwd, &t.text);
    let (start, _) = kyko_core::complete::last_word(&t.text);
    let word = t.text[start..].to_string();
    match items.len() {
        0 => ffi::controller_toast("Nothing to complete here"),
        1 => w.typed(pane, replace(&word, &items[0].word)),
        _ => {
            // The word starts this many characters before the cursor, maybe on an earlier row.
            let back = word.chars().count() as i64;
            let cols = w
                .shared
                .lock()
                .unwrap()
                .frames
                .get(&pane)
                .and_then(|f| f.snapshot.as_ref().map(|s| i64::from(s.cols.max(1))))
                .unwrap_or(80);
            let at = i64::from(t.row) * cols + i64::from(t.col) - back;
            let (row, col) = (at.max(0) / cols, at.max(0) % cols);
            let pad = i64::from(look().padding);
            let x = (col * i64::from(cell.0) + pad).max(0) as u32;
            let y = ((row + 1) * i64::from(cell.1) + pad).max(0) as u32;
            *MENU.lock().unwrap() = Some(Menu {
                pane,
                word,
                at: (x, y),
                items,
            });
            ffi::controller_send(OPEN_COMPLETE);
        }
    }
}

/// The keys that turn `word` into `pick`: the rest when it goes on from `word`, else a
/// Backspace for each character of `word` and then all of `pick`.
pub(crate) fn replace(word: &str, pick: &str) -> Vec<u8> {
    if let Some(rest) = pick.strip_prefix(word) {
        return rest.as_bytes().to_vec();
    }
    let mut out = vec![0x7f; word.chars().count()];
    out.extend_from_slice(pick.as_bytes());
    out
}

/// The open menu as JSON: `{"pane", "x", "y", "ch" (a cell's height), "word", "items":
/// [{"word", "about"}]}`.
pub(crate) fn kyko_complete_items() -> String {
    let m = MENU.lock().unwrap();
    let Some(m) = m.as_ref() else {
        return "{}".into();
    };
    let items: Vec<_> = m
        .items
        .iter()
        .map(|c| serde_json::json!({"word": c.word, "about": c.about}))
        .collect();
    let ch = WORKSPACE
        .get()
        .and_then(|w| w.shared.lock().unwrap().cell_px)
        .map_or(16, |c| c.1);
    serde_json::json!({"pane": m.pane, "x": m.at.0, "y": m.at.1, "ch": ch, "word": m.word,
        "items": items})
    .to_string()
}

/// The menu closed: on entry `index`, which is typed in place of the word, or on nothing (-1).
pub(crate) fn kyko_complete_done(index: i32) {
    let Some(m) = MENU.lock().unwrap().take() else {
        return;
    };
    let (Some(w), Ok(i)) = (WORKSPACE.get(), usize::try_from(index)) else {
        return;
    };
    if let Some(c) = m.items.get(i) {
        w.typed(m.pane, replace(&m.word, &c.word));
    }
}

#[cfg(test)]
mod tests {
    use super::replace;

    #[test]
    fn a_pick_types_the_rest_or_retypes_the_word() {
        assert_eq!(replace("chec", "checkout"), b"kout");
        assert_eq!(replace("chek", "checkout"), b"\x7f\x7f\x7f\x7fcheckout");
        assert_eq!(replace("é", "ab"), b"\x7fab");
    }
}
