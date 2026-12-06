//! What a plugin's files are for: which shells can load them as they are, and how.

use std::path::{Path, PathBuf};

use super::Shell;
use super::translate::Parts;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Layout {
    /// The plugin's folder (a single-file plugin's own folder).
    pub root: PathBuf,
    /// Files zsh sources, and whether the folder also holds completion functions (`_name`).
    pub zsh: Vec<PathBuf>,
    pub zsh_fpath: bool,
    pub bash: Vec<PathBuf>,
    /// Fisher's layout: `functions/`, `completions/`, `conf.d/*.fish` (sourced, then
    /// `<stem>_install` is emitted once), or plain `.fish` files to source.
    pub fish_functions: bool,
    pub fish_completions: bool,
    pub fish: Vec<PathBuf>,
}

fn files(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| p.is_file())
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

fn file_name(p: &Path) -> &str {
    p.file_name().and_then(|n| n.to_str()).unwrap_or("")
}

/// Install scripts and tests are not the plugin.
fn tooling(p: &Path) -> bool {
    let n = file_name(p).to_ascii_lowercase();
    ["install", "test", "setup", "build", "uninstall", "update"]
        .iter()
        .any(|w| n.starts_with(w) || n.contains(&format!("_{w}")) || n.contains(&format!("-{w}")))
}

fn ends(p: &Path, ext: &str) -> bool {
    file_name(p).ends_with(ext)
}

/// The zsh file a plugin manager would load: `<name>.plugin.zsh`, any `*.plugin.zsh`,
/// `init.zsh`, `<name>.zsh`, the only `*.zsh`, the only `*.zsh-theme`.
fn zsh_entry(all: &[PathBuf], name: &str) -> Option<PathBuf> {
    let named = |n: &str| all.iter().find(|p| file_name(p) == n).cloned();
    let only = |ext: &str| {
        let v: Vec<&PathBuf> = all.iter().filter(|p| ends(p, ext) && !tooling(p)).collect();
        (v.len() == 1).then(|| v[0].clone())
    };
    let base = name.trim_start_matches("omz-");
    named(&format!("{base}.plugin.zsh"))
        .or_else(|| all.iter().find(|p| ends(p, ".plugin.zsh")).cloned())
        .or_else(|| named("init.zsh"))
        .or_else(|| named(&format!("{base}.zsh")))
        .or_else(|| only(".zsh"))
        .or_else(|| only(".zsh-theme"))
}

/// Reads the plugin at `path`, a folder or one file; `name` is its id, used to pick the main
/// zsh file.
pub fn scan(path: &Path, name: &str) -> Layout {
    let mut l = Layout::default();
    if path.is_file() {
        l.root = path.parent().map(Path::to_path_buf).unwrap_or_default();
        let p = path.to_path_buf();
        if ends(path, ".zsh") || ends(path, ".zsh-theme") {
            l.zsh.push(p);
        } else if ends(path, ".fish") {
            l.fish.push(p);
        } else if ends(path, ".bash") || ends(path, ".sh") {
            l.bash.push(p);
        }
        return l;
    }
    l.root = path.to_path_buf();
    let all = files(path);
    l.zsh.extend(zsh_entry(&all, name));
    l.zsh_fpath = all
        .iter()
        .any(|p| file_name(p).starts_with('_') && !file_name(p).contains('.'));
    l.bash = all
        .iter()
        .filter(|p| ends(p, ".bash") && !tooling(p))
        .cloned()
        .collect();
    let fns = files(&path.join("functions"));
    l.fish_functions = fns.iter().any(|p| ends(p, ".fish"));
    l.fish_completions = files(&path.join("completions"))
        .iter()
        .any(|p| ends(p, ".fish"));
    l.fish = files(&path.join("conf.d"))
        .into_iter()
        .filter(|p| ends(p, ".fish"))
        .collect();
    if !l.fish_functions && l.fish.is_empty() {
        l.fish = all
            .iter()
            .filter(|p| ends(p, ".fish") && !tooling(p))
            .cloned()
            .collect();
    }
    if l.zsh.is_empty() && l.bash.is_empty() && l.fish.is_empty() && !l.fish_functions {
        l.bash = all
            .iter()
            .filter(|p| ends(p, ".sh") && !tooling(p))
            .cloned()
            .collect();
    }
    l
}

impl Layout {
    /// Whether `shell` loads the plugin as it is.
    pub fn runs_in(&self, shell: Shell) -> bool {
        match shell {
            Shell::Bash => !self.bash.is_empty(),
            Shell::Zsh => !self.zsh.is_empty(),
            Shell::Fish => self.fish_functions || self.fish_completions || !self.fish.is_empty(),
        }
    }

    /// The shells it was written for, in the order kyko prefers to carry from.
    pub fn native(&self) -> Vec<Shell> {
        [Shell::Zsh, Shell::Bash, Shell::Fish]
            .into_iter()
            .filter(|s| self.runs_in(*s))
            .collect()
    }

    /// The `conf.d` stems, for fish's `<stem>_install` events.
    pub fn fish_conf_stems(&self) -> Vec<String> {
        self.fish
            .iter()
            .filter(|p| p.parent().is_some_and(|d| file_name(d) == "conf.d"))
            .filter_map(|p| p.file_stem()?.to_str().map(str::to_string))
            .collect()
    }

    /// What the files for `from` define.
    pub fn parts(&self, from: Shell) -> Parts {
        let mut parts = Parts::default();
        let read = |p: &Path| std::fs::read_to_string(p).unwrap_or_default();
        match from {
            Shell::Zsh => self.zsh.iter().for_each(|f| parts.read(&read(f), from)),
            Shell::Bash => self.bash.iter().for_each(|f| parts.read(&read(f), from)),
            Shell::Fish => {
                self.fish.iter().for_each(|f| parts.read(&read(f), from));
                for f in files(&self.root.join("functions")) {
                    if let Some(stem) = f.file_stem().and_then(|s| s.to_str())
                        && ends(&f, ".fish")
                    {
                        parts.read_fish_function(stem, &read(&f));
                    }
                }
            }
        }
        parts
    }
}
