//! Completions as you type, when history has nothing: files, folders, programs, and through
//! fish (when installed) every subcommand and flag. Looked up on a thread of their own, so
//! typing never waits; the screen is redrawn when an answer comes back. See
//! [`kyko_core::complete`].

use super::{Cmd, CmdSender};
use kyko_core::complete::{self, Candidate};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How many answers are kept before the cache starts again.
const KEEP: usize = 256;
/// How often, at most, the programs on `PATH` are listed again (after a command ran).
const RELIST: Duration = Duration::from_secs(10);

type Key = (String, String);

enum Msg {
    Ask(Key),
    /// List the programs on `PATH` again.
    Programs,
}

#[derive(Default)]
struct Answers {
    done: HashMap<Key, Option<String>>,
    asked: Option<Key>,
}

/// The completion thread's handle. Without [`Completer::start`] it answers nothing.
#[derive(Default)]
pub struct Completer {
    answers: Arc<Mutex<Answers>>,
    /// The names of the programs on `PATH`; empty until first listed.
    programs: Arc<Mutex<HashSet<String>>>,
    ask: Option<Sender<Msg>>,
}

impl Completer {
    /// Starts the thread; `wake` gets a redraw when an answer is ready.
    pub(super) fn start(wake: CmdSender) -> Completer {
        let answers: Arc<Mutex<Answers>> = Arc::default();
        let programs: Arc<Mutex<HashSet<String>>> = Arc::default();
        let (tx, rx) = channel();
        let _ = tx.send(Msg::Programs);
        let (shared, names) = (answers.clone(), programs.clone());
        let started = std::thread::Builder::new()
            .name("kyko-complete".into())
            .spawn(move || work(rx, shared, names, wake));
        Completer {
            answers,
            programs,
            ask: started.ok().map(|_| tx),
        }
    }

    /// What to draw after `line`, typed in a pane whose folder is `cwd`: known at once when
    /// asked before, else `None` now and asked for in the background.
    pub fn rest(&self, cwd: &str, line: &str) -> Option<String> {
        let (start, _) = complete::last_word(line);
        if start >= line.len() {
            return None;
        }
        let key = (cwd.to_string(), line.to_string());
        let mut a = self.answers.lock().unwrap();
        if let Some(found) = a.done.get(&key) {
            return found.clone();
        }
        if a.asked.as_ref() != Some(&key) {
            a.asked = Some(key.clone());
            if let Some(tx) = &self.ask {
                let _ = tx.send(Msg::Ask(key));
            }
        }
        None
    }

    /// Forgets every answer: a command ran and may have changed the files.
    pub fn forget(&self) {
        self.answers.lock().unwrap().done.clear();
        if let Some(tx) = &self.ask {
            let _ = tx.send(Msg::Programs);
        }
    }

    /// Whether a command by this name runs: a builtin, a program on `PATH`, or a path to a
    /// program. `None` while the programs are still being listed.
    pub fn runs(&self, name: &str, cwd: &str) -> Option<bool> {
        if kyko_core::highlight::is_builtin(name) {
            return Some(true);
        }
        if name.contains('/') {
            return Some(resolve(cwd, name).is_file());
        }
        let p = self.programs.lock().unwrap();
        (!p.is_empty()).then(|| p.contains(name))
    }
}

/// `word` (`~/`, absolute or relative) as a path from `cwd`.
pub fn resolve(cwd: &str, word: &str) -> PathBuf {
    if let Some(rest) = word.strip_prefix("~/") {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(rest)
    } else if word == "~" {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
    } else {
        Path::new(cwd).join(word)
    }
}

fn work(
    rx: Receiver<Msg>,
    answers: Arc<Mutex<Answers>>,
    programs: Arc<Mutex<HashSet<String>>>,
    wake: CmdSender,
) {
    let path = std::env::var("PATH").unwrap_or_default();
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let fish = complete::which(&path, "fish");
    let mut listed: Option<Instant> = None;
    while let Ok(first) = rx.recv() {
        // Only the newest question matters: older ones were typed over.
        let mut key = None;
        let mut relist = false;
        for m in std::iter::once(first).chain(rx.try_iter()) {
            match m {
                Msg::Ask(k) => key = Some(k),
                Msg::Programs => relist = true,
            }
        }
        if relist && listed.is_none_or(|t| t.elapsed() > RELIST) {
            listed = Some(Instant::now());
            let names = complete::commands(&path, "").into_iter().map(|c| c.word);
            *programs.lock().unwrap() = names.collect();
        }
        let Some(key) = key else { continue };
        let found = answer(&key.1, Path::new(&key.0), &home, &path, fish.as_deref());
        {
            let mut a = answers.lock().unwrap();
            if a.done.len() >= KEEP {
                a.done.clear();
            }
            a.done.insert(key, found);
        }
        if wake.send(Cmd::Redraw).is_err() {
            return;
        }
    }
}

fn answer(line: &str, cwd: &Path, home: &Path, path: &str, fish: Option<&Path>) -> Option<String> {
    let (start, _) = complete::last_word(line);
    complete::shared_rest(&line[start..], &candidates(line, cwd, home, path, fish))
}

/// What the last word of `line` could be, from fish when it is installed and knows, else from
/// the files and the programs on `path`.
fn candidates(
    line: &str,
    cwd: &Path,
    home: &Path,
    path: &str,
    fish: Option<&Path>,
) -> Vec<Candidate> {
    let (start, first) = complete::last_word(line);
    let word = &line[start..];
    let from_fish = fish
        .and_then(|f| complete::fish(f, line, cwd, complete::FISH_TIMEOUT))
        .filter(|c| !c.is_empty());
    match from_fish {
        Some(c) => c,
        None if first && !word.contains('/') => complete::commands(path, word),
        None => complete::paths(cwd, home, word),
    }
}

/// The completion menu's entries for `line` typed in `cwd`: every match for its last word, or
/// when none starts with it, the ones that hold its letters in order, best first (a typo or a
/// part of the name still finds them). Runs here and now (fish answers within a moment).
pub fn list(cwd: &str, line: &str) -> Vec<Candidate> {
    let path = std::env::var("PATH").unwrap_or_default();
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let fish = complete::which(&path, "fish");
    let cwd = if cwd.is_empty() {
        home.as_path()
    } else {
        Path::new(cwd)
    };
    let (start, _) = complete::last_word(line);
    let word = &line[start..];
    let mut found: Vec<Candidate> = candidates(line, cwd, &home, &path, fish.as_deref())
        .into_iter()
        .filter(|c| c.word.starts_with(word))
        .collect();
    if found.is_empty() && !word.is_empty() {
        // Ask for everything at this place in the line, then keep the ones that fit loosely.
        let dir_end = word.rfind('/').map_or(0, |i| i + 1);
        let (head, typed) = (&line[..start + dir_end], &word[dir_end..]);
        let mut scored: Vec<(i64, Candidate)> =
            candidates(head, cwd, &home, &path, fish.as_deref())
                .into_iter()
                .filter_map(|c| {
                    let name = &c.word[c.word.len().min(dir_end)..];
                    kyko_core::fuzzy::score(typed, name).map(|s| (s, c))
                })
                .collect();
        scored.sort_by_key(|s| std::cmp::Reverse(s.0));
        found = scored.into_iter().map(|x| x.1).collect();
    }
    found.truncate(200);
    found
}
