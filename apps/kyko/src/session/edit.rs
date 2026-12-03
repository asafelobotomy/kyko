//! The edit commands of the right-click menu, the edit buttons and their keys: copy, cut, copy
//! all, select all and export. Each answers with a short line the window shows.

use super::*;

/// An edit command on one pane.
#[derive(Clone, Debug)]
pub enum EditOp {
    /// Copies the selection; `clear` also takes the selection away (Ctrl+C).
    Copy {
        clear: bool,
    },
    Cut,
    CopyAll,
    SelectAll,
    /// Saves the whole scrollback and screen to this file.
    Export(PathBuf),
}

fn lines(text: &str) -> usize {
    text.trim_end_matches('\n').lines().count().max(1)
}

fn copied(n: usize) -> String {
    if n == 1 {
        "Copied".into()
    } else {
        format!("Copied {n} lines")
    }
}

impl Run<'_> {
    /// Carries out `op` on pane `p` and says how it went.
    pub(super) fn edit(&mut self, p: PaneId, op: EditOp) -> Result<String, Stop> {
        let ctx = self.ctx;
        let Some(pn) = self.link.pane_mut(p) else {
            return Ok(String::new());
        };
        let e = pn.emulator_mut();
        let mut keys = Vec::new();
        let msg = match op {
            EditOp::Copy { clear } => match e.selection_text() {
                Some(t) => {
                    let n = lines(&t);
                    (ctx.on_copy)(t, false);
                    if clear {
                        e.select_clear();
                    }
                    copied(n)
                }
                None => "Nothing is selected".into(),
            },
            EditOp::Cut => match e.cut_input() {
                Some((t, k)) => {
                    (ctx.on_copy)(t, false);
                    e.select_clear();
                    keys = k;
                    "Cut".into()
                }
                None if e.has_selection() => {
                    "Only the command line you are typing can be cut. Use Copy for the rest.".into()
                }
                None => "Nothing to cut".into(),
            },
            EditOp::CopyAll => {
                let t = e.all_text();
                if t.trim().is_empty() {
                    "Nothing to copy".into()
                } else {
                    let n = lines(&t);
                    (ctx.on_copy)(t, false);
                    copied(n)
                }
            }
            EditOp::SelectAll => {
                e.select_all();
                String::new()
            }
            EditOp::Export(path) => {
                let t = e.all_text();
                match write_new(&path, &t) {
                    Ok(()) => format!("Saved {} lines to {}", lines(&t), path.display()),
                    Err(err) => format!("Could not save {}: {err}", path.display()),
                }
            }
        };
        self.dirty.insert(p);
        if !keys.is_empty() {
            self.link.input(p, &keys)?;
        }
        Ok(msg)
    }
}

/// Writes `text` to `path`, making its folder when needed. Only the user can read it: a
/// terminal's scrollback can hold anything.
fn write_new(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    f.write_all(text.as_bytes())
}

/// Where Export offers to save: the Documents folder (else home), named for the time.
pub fn export_path(home: &Path, docs: Option<PathBuf>, now: &str) -> PathBuf {
    docs.filter(|d| d.is_dir())
        .unwrap_or_else(|| home.to_path_buf())
        .join(format!("kyko-{now}.txt"))
}

/// `~` and `~/...` in a path typed into the export box, against `home`.
pub fn expand_home(typed: &str, home: &Path) -> PathBuf {
    match typed.strip_prefix('~') {
        Some("") => home.to_path_buf(),
        Some(rest) if rest.starts_with('/') => home.join(&rest[1..]),
        _ => PathBuf::from(typed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_writes_a_private_file_and_its_folder() {
        use std::os::unix::fs::PermissionsExt;
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("sub/out.txt");
        write_new(&p, "a\nb\n").unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "a\nb\n");
        let mode = std::fs::metadata(&p).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn paths_and_messages() {
        let home = Path::new("/home/u");
        assert_eq!(expand_home("~/x.txt", home), Path::new("/home/u/x.txt"));
        assert_eq!(expand_home("/tmp/x", home), Path::new("/tmp/x"));
        assert_eq!(expand_home("~bob/x", home), Path::new("~bob/x"));
        assert_eq!(
            export_path(home, None, "2026-12-03-0912"),
            Path::new("/home/u/kyko-2026-12-03-0912.txt")
        );
        assert_eq!(copied(1), "Copied");
        assert_eq!(copied(lines("a\nb\n")), "Copied 2 lines");
    }
}
