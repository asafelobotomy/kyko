//! Completions for the word being typed at a prompt, in any shell: files and folders, the
//! commands on `PATH`, and (when fish is installed) every subcommand and flag fish knows,
//! with fish's descriptions. kyko draws the part that every match shares after the cursor, the
//! same way it draws a suggestion from history.
//!
//! fish is only used as a completion engine here: it runs with `--no-config`, so nothing in the
//! user's fish config runs, and is given the shipped completion folders by hand.

use std::collections::BTreeSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// A completion: the whole word it makes and what it is (fish's description, or empty).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub word: String,
    pub about: String,
}

impl Candidate {
    fn new(word: impl Into<String>) -> Candidate {
        Candidate {
            word: word.into(),
            about: String::new(),
        }
    }
}

/// Where the word being typed starts in `line` (after the last space that is not escaped), and
/// whether it is the command itself (the first word).
pub fn last_word(line: &str) -> (usize, bool) {
    let mut start = 0;
    let mut escaped = false;
    let mut quote: Option<char> = None;
    let mut words_before = false;
    for (i, c) in line.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if quote != Some('\'') => escaped = true,
            '\'' | '"' if quote.is_none() => quote = Some(c),
            c if quote == Some(c) => quote = None,
            ' ' | '\t' if quote.is_none() => {
                if !line[start..i].trim().is_empty() {
                    words_before = true;
                }
                start = i + 1;
            }
            '|' | ';' | '&' | '(' if quote.is_none() => {
                // A new command starts after a pipe or separator.
                words_before = false;
                start = i + 1;
            }
            _ => {}
        }
    }
    (start, !words_before)
}

/// What to draw after `word`: the rest of the text every candidate starting with `word` shares.
/// One candidate that is a folder (ends in `/`) is drawn whole. `None` when nothing is shared.
pub fn shared_rest(word: &str, candidates: &[Candidate]) -> Option<String> {
    let mut matches = candidates.iter().filter(|c| c.word.starts_with(word));
    let first = matches.next()?;
    let mut common = first.word.as_str();
    for c in matches {
        let n = common
            .char_indices()
            .zip(c.word.chars())
            .take_while(|((_, a), b)| a == b)
            .last()
            .map_or(0, |((i, a), _)| i + a.len_utf8());
        common = &common[..n];
    }
    (common.len() > word.len()).then(|| common[word.len()..].to_string())
}

/// The files and folders `word` could be, looked up from `cwd`. Folders end in `/`; hidden ones
/// are listed only when `word`'s last part starts with a dot.
pub fn paths(cwd: &Path, home: &Path, word: &str) -> Vec<Candidate> {
    let (dir_text, stem) = match word.rfind('/') {
        Some(i) => (&word[..=i], &word[i + 1..]),
        None => ("", word),
    };
    let dir = if let Some(rest) = dir_text.strip_prefix("~/") {
        home.join(rest)
    } else if dir_text.starts_with('/') {
        PathBuf::from(dir_text)
    } else {
        cwd.join(dir_text)
    };
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut out: Vec<Candidate> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            if !name.starts_with(stem) || (name.starts_with('.') && !stem.starts_with('.')) {
                return None;
            }
            let folder = e.path().is_dir();
            let escaped = escape(&name);
            Some(Candidate::new(format!(
                "{dir_text}{escaped}{}",
                if folder { "/" } else { "" }
            )))
        })
        .take(500)
        .collect();
    out.sort_by(|a, b| a.word.cmp(&b.word));
    out
}

/// `word` as a shell reads it back: a backslash before each space and character bash, zsh and
/// fish treat specially. `~` is left alone at the start (it means home there).
pub fn escape(word: &str) -> String {
    let mut out = String::with_capacity(word.len());
    for (i, c) in word.char_indices() {
        let special = matches!(
            c,
            ' ' | '\t'
                | '\''
                | '"'
                | '\\'
                | '$'
                | '`'
                | '&'
                | '|'
                | ';'
                | '('
                | ')'
                | '<'
                | '>'
                | '*'
                | '?'
                | '['
                | ']'
                | '#'
                | '!'
                | '{'
                | '}'
        ) || (c == '~' && i > 0);
        if special {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// The programs on `path` (a `PATH` value) whose names start with `word`.
pub fn commands(path: &str, word: &str) -> Vec<Candidate> {
    let mut names = BTreeSet::new();
    for dir in std::env::split_paths(path) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for e in entries.flatten() {
            if let Ok(name) = e.file_name().into_string()
                && name.starts_with(word)
                && is_executable(&e.path())
            {
                names.insert(name);
            }
        }
    }
    names.into_iter().map(Candidate::new).collect()
}

fn is_executable(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// The fish script that completes `$KYKO_LINE`, with the shipped completion folders set by hand
/// (with `--no-config` fish would otherwise know none).
const FISH_SCRIPT: &str = "set -g fish_function_path $__fish_data_dir/functions; \
    set -g fish_complete_path ~/.config/fish/completions /etc/fish/completions \
    /usr/share/fish/vendor_completions.d $__fish_data_dir/completions \
    ~/.local/share/fish/generated_completions; \
    complete -C -- \"$KYKO_LINE\"";

/// How long fish may take before its answer is thrown away.
pub const FISH_TIMEOUT: Duration = Duration::from_millis(400);

/// Asks fish what `line` could go on with, run from `cwd`. `None` when fish is not installed,
/// fails or takes longer than `timeout`.
pub fn fish(fish: &Path, line: &str, cwd: &Path, timeout: Duration) -> Option<Vec<Candidate>> {
    let mut child = Command::new(fish)
        .args(["--no-config", "--private", "-c", FISH_SCRIPT])
        .env("KYKO_LINE", line)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = stdout.read_to_string(&mut s);
        s
    });
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(_)) | Err(_) => return None,
            Ok(None) if start.elapsed() > timeout => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(5)),
        }
    }
    let text = reader.join().ok()?;
    Some(parse_fish(&text))
}

/// fish's `complete -C` lines: `word<TAB>description`. fish gives words as text, so they are
/// escaped here to match what is typed.
pub fn parse_fish(text: &str) -> Vec<Candidate> {
    text.lines()
        .filter(|l| !l.is_empty())
        .take(500)
        .map(|l| match l.split_once('\t') {
            Some((w, d)) => Candidate {
                word: escape(w),
                about: d.to_string(),
            },
            None => Candidate::new(escape(l)),
        })
        .collect()
}

/// Finds a program on `path`.
pub fn which(path: &str, name: &str) -> Option<PathBuf> {
    std::env::split_paths(path)
        .map(|d| d.join(name))
        .find(|p| is_executable(p))
}

#[cfg(test)]
mod tests;
