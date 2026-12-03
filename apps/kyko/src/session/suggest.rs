//! Suggestions as you type: the rest of a command line run before, drawn in grey after what is
//! typed at the prompt, in any shell that marks its prompt (kyko's shell integration does). The
//! command lines come from what the shells report as they run them (OSC 133;C) and, from the
//! start, from the shells' own history files.

use std::collections::HashSet;
use std::path::Path;

/// How many command lines are kept.
const KEEP: usize = 5000;
/// How much of the end of a history file is read.
const READ_TAIL: u64 = 1 << 20;

/// Command lines, newest first, each once.
#[derive(Default)]
pub struct History {
    items: Vec<String>,
}

impl History {
    /// A command line just run: it becomes the newest.
    pub fn add(&mut self, command: &str) {
        let c = command.trim_end();
        if c.trim().is_empty() || c.contains('\n') {
            return;
        }
        self.items.retain(|x| x != c);
        self.items.insert(0, c.to_string());
        self.items.truncate(KEEP);
    }

    /// Older command lines (newest first), after the ones already kept.
    pub fn add_older(&mut self, older: Vec<String>) {
        let mut seen: HashSet<String> = self.items.iter().cloned().collect();
        for c in older {
            if self.items.len() >= KEEP {
                break;
            }
            if !c.trim().is_empty() && !c.contains('\n') && seen.insert(c.clone()) {
                self.items.push(c);
            }
        }
    }

    /// What to draw after `typed`: the rest of the newest command line that starts with it.
    pub fn suggest(&self, typed: &str) -> Option<&str> {
        if typed.trim().is_empty() {
            return None;
        }
        self.items
            .iter()
            .find(|c| c.len() > typed.len() && c.starts_with(typed))
            .map(|c| &c[typed.len()..])
    }
}

/// The part of a suggestion Ctrl+Right takes: up to the end of its next word.
pub fn next_word(rest: &str) -> &str {
    let start = rest.len() - rest.trim_start().len();
    let end = rest[start..]
        .find([' ', '/'])
        .map_or(rest.len(), |i| start + i + 1);
    &rest[..end]
}

/// The end of a file, at most [`READ_TAIL`] bytes, as text; the first, cut line is dropped.
fn tail(path: &Path) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let from = len.saturating_sub(READ_TAIL);
    f.seek(SeekFrom::Start(from)).ok()?;
    let mut bytes = Vec::new();
    f.read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    Some(if from > 0 {
        text.split_once('\n')
            .map(|x| x.1.to_string())
            .unwrap_or_default()
    } else {
        text
    })
}

/// Bash's history: one command per line; `#123` lines are timestamps.
pub fn parse_bash(text: &str) -> Vec<String> {
    text.lines()
        .filter(|l| !(l.starts_with('#') && l[1..].chars().all(|c| c.is_ascii_digit())))
        .map(str::to_string)
        .collect()
}

/// Zsh's history: `: 1700000000:0;command` (extended) or plain lines; a line ending in `\` goes
/// on (a command of several lines: left out).
pub fn parse_zsh(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut multi = false;
    for l in text.lines() {
        let cont = l.ends_with('\\');
        if !multi && !cont {
            let c = match l.strip_prefix(": ") {
                Some(rest) => rest.split_once(';').map_or(l, |x| x.1),
                None => l,
            };
            out.push(c.to_string());
        }
        multi = cont;
    }
    out
}

/// Fish's history: `- cmd: command` lines, with `\\` and `\n` escaped.
pub fn parse_fish(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| l.strip_prefix("- cmd: "))
        .filter(|c| !c.contains("\\n"))
        .map(|c| c.replace("\\\\", "\\"))
        .collect()
}

/// The command lines in the shells' history files under `home`, newest first: the file changed
/// last comes first.
pub fn from_files(home: &Path) -> Vec<String> {
    type Parse = fn(&str) -> Vec<String>;
    let files: [(&str, Parse); 4] = [
        (".bash_history", parse_bash),
        (".zsh_history", parse_zsh),
        (".histfile", parse_zsh),
        (".local/share/fish/fish_history", parse_fish),
    ];
    let mut found: Vec<(std::time::SystemTime, Vec<String>)> = files
        .iter()
        .filter_map(|(name, parse)| {
            let path = home.join(name);
            let when = std::fs::metadata(&path).ok()?.modified().ok()?;
            let mut lines = parse(&tail(&path)?);
            lines.reverse();
            Some((when, lines))
        })
        .collect();
    found.sort_by_key(|f| std::cmp::Reverse(f.0));
    found.into_iter().flat_map(|(_, l)| l).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_match_wins_and_exact_matches_are_skipped() {
        let mut h = History::default();
        h.add_older(vec!["git status".into(), "git stash".into(), "ls".into()]);
        assert_eq!(h.suggest("git st"), Some("atus"));
        h.add("git stash pop");
        assert_eq!(h.suggest("git st"), Some("ash pop"));
        assert_eq!(h.suggest("ls"), None);
        assert_eq!(h.suggest("  "), None);
        assert_eq!(h.suggest("cargo"), None);
    }

    #[test]
    fn commands_of_several_lines_are_not_kept() {
        let mut h = History::default();
        h.add("for x in a\ndo echo; done");
        h.add_older(vec!["echo a\nb".into()]);
        assert_eq!(h.suggest("e"), None);
        assert_eq!(h.suggest("f"), None);
    }

    #[test]
    fn next_word_takes_one_word_or_folder() {
        assert_eq!(next_word("tus --short"), "tus ");
        assert_eq!(next_word(" --short"), " --short");
        assert_eq!(next_word("ocal/share/fish"), "ocal/");
    }

    #[test]
    fn each_shell_history_is_read() {
        assert_eq!(parse_bash("#1700\nls -la\ncd /\n"), ["ls -la", "cd /"]);
        assert_eq!(
            parse_zsh(": 1700:0;git log\nplain\n: 1:0;a \\\nb\nnext\n"),
            ["git log", "plain", "next"]
        );
        assert_eq!(
            parse_fish("- cmd: echo a\\\\b\n  when: 1\n- cmd: x\\ny\n"),
            ["echo a\\b"]
        );
    }

    #[test]
    fn the_file_changed_last_comes_first() {
        let t = tempfile::tempdir().unwrap();
        std::fs::write(t.path().join(".bash_history"), "old1\nold2\n").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(t.path().join(".zsh_history"), ": 1:0;new1\n: 2:0;new2\n").unwrap();
        assert_eq!(from_files(t.path()), ["new2", "new1", "old2", "old1"]);
    }
}
