//! Completions as you type, when history has nothing: files, folders, programs, and through
//! fish (when installed) every subcommand and flag. Looked up on a thread of their own, so
//! typing never waits; the screen is redrawn when an answer comes back. See
//! [`kyko_core::complete`].

use super::Cmd;
use kyko_core::complete::{self, Candidate};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

/// How many answers are kept before the cache starts again.
const KEEP: usize = 256;

type Key = (String, String);

#[derive(Default)]
struct Answers {
    done: HashMap<Key, Option<String>>,
    asked: Option<Key>,
}

/// The completion thread's handle. Without [`Completer::start`] it answers nothing.
#[derive(Default)]
pub struct Completer {
    answers: Arc<Mutex<Answers>>,
    ask: Option<Sender<Key>>,
}

impl Completer {
    /// Starts the thread; `wake` gets a redraw when an answer is ready.
    pub(super) fn start(wake: Sender<Cmd>) -> Completer {
        let answers: Arc<Mutex<Answers>> = Arc::default();
        let (tx, rx) = channel();
        let shared = answers.clone();
        let started = std::thread::Builder::new()
            .name("kyko-complete".into())
            .spawn(move || work(rx, shared, wake));
        Completer {
            answers,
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
                let _ = tx.send(key);
            }
        }
        None
    }

    /// Forgets every answer: a command ran and may have changed the files.
    pub fn forget(&self) {
        self.answers.lock().unwrap().done.clear();
    }
}

fn work(rx: Receiver<Key>, answers: Arc<Mutex<Answers>>, wake: Sender<Cmd>) {
    let path = std::env::var("PATH").unwrap_or_default();
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let fish = complete::which(&path, "fish");
    while let Ok(mut key) = rx.recv() {
        // Only the newest question matters: older ones were typed over.
        while let Ok(newer) = rx.try_recv() {
            key = newer;
        }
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
    let (start, first) = complete::last_word(line);
    let word = &line[start..];
    let from_fish = fish
        .and_then(|f| complete::fish(f, line, cwd, complete::FISH_TIMEOUT))
        .filter(|c| !c.is_empty());
    let candidates: Vec<Candidate> = match from_fish {
        Some(c) => c,
        None if first && !word.contains('/') => complete::commands(path, word),
        None => complete::paths(cwd, home, word),
    };
    complete::shared_rest(word, &candidates)
}
