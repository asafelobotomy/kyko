//! kyko's copy of the plugins: fetching them with git, updating, forgetting, and writing the
//! loaders and runners after every change.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::Shell;
use super::list::List;
use super::render::{self, Plan, Plugin};
use super::source::Source;

pub struct Store {
    /// `<data>/kyko/plugins`.
    pub data: PathBuf,
    pub home: PathBuf,
    /// `<config>/kyko/plugins.toml`.
    pub list_path: PathBuf,
}

fn git(args: &[&str]) -> Result<(), String> {
    run_git(Command::new("git"), args)
}

/// Whether `hauler track` is there (hauler 0.6.0+), so a clone can show in hauler's list.
/// `KYKO_NO_HAULER=1` turns it off.
fn hauler_tracks() -> bool {
    static HAS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *HAS.get_or_init(|| {
        std::env::var_os("KYKO_NO_HAULER").is_none()
            && Command::new("hauler")
                .args(["track", "--help"])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
    })
}

/// A clone that shows in hauler's list ("kyko via git", its size as progress) while it runs;
/// pause and remove there stop or end git. Plain git when hauler isn't there.
fn git_tracked(args: &[&str], url: &str, dir: &Path) -> Result<(), String> {
    if !hauler_tracks() {
        return git(args);
    }
    let parent = dir.parent().unwrap_or(dir);
    let mut c = Command::new("hauler");
    c.args([
        "track", "run", "--from", "kyko", "--via", "git", "--url", url,
    ])
    .arg("--dir")
    .arg(parent)
    .arg("--name")
    .arg(dir.file_name().unwrap_or_default())
    .arg("--watch")
    .arg(dir)
    .args(["--", "git"]);
    run_git(c, args)
}

fn run_git(mut cmd: Command, args: &[&str]) -> Result<(), String> {
    let out = cmd
        .args([
            "-c",
            "http.lowSpeedLimit=1000",
            "-c",
            "http.lowSpeedTime=30",
        ])
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    let line = err
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("git failed");
    Err(line.trim().trim_start_matches("fatal: ").to_string())
}

/// What a plain git command prints, or nothing when it fails.
fn git_out(args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(std::process::Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// One repository an update moved (or, for a check, would move): plugins run in the shell,
/// so an update says which commit each came from and went to, and which files differ.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub name: String,
    pub from: String,
    pub to: String,
    pub files: Vec<String>,
}

impl Change {
    /// `zsh-autosuggestions a1b2c3d → d4e5f6a (2 files: a.zsh, b.zsh)`.
    pub fn line(&self) -> String {
        let short = |c: &str| c.chars().take(7).collect::<String>();
        let mut names = self
            .files
            .iter()
            .take(5)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        if self.files.len() > 5 {
            names.push_str(", …");
        }
        let files = match self.files.len() {
            0 => String::new(),
            1 => format!(" (1 file: {names})"),
            n => format!(" ({n} files: {names})"),
        };
        format!(
            "{} {} → {}{files}",
            self.name,
            short(&self.from),
            short(&self.to)
        )
    }
}

fn write_if_changed(path: &Path, text: &str) -> std::io::Result<()> {
    if std::fs::read_to_string(path).ok().as_deref() == Some(text) {
        return Ok(());
    }
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(tmp, path)
}

impl Store {
    pub fn from_env() -> Option<Store> {
        let env = |k: &str| std::env::var_os(k);
        Some(Store {
            data: super::data_dir(env)?,
            home: PathBuf::from(std::env::var_os("HOME").filter(|h| !h.is_empty())?),
            list_path: super::list_path(env)?,
        })
    }

    pub fn list(&self) -> Result<List, String> {
        match std::fs::read_to_string(&self.list_path) {
            Ok(t) => List::parse(&t),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(List::default()),
            Err(e) => Err(format!("cannot read {}: {e}", self.list_path.display())),
        }
    }

    pub fn save(&self, list: &List) -> Result<(), String> {
        write_if_changed(&self.list_path, &list.to_text())
            .map_err(|e| format!("cannot write {}: {e}", self.list_path.display()))
    }

    /// Gets the plugin's files: a shallow clone, only the parts it needs.
    pub fn fetch(&self, src: &Source) -> Result<(), String> {
        if let Source::Local(_) = src {
            let p = src.files(&self.data, &self.home).unwrap_or_default();
            return match p.exists() {
                true => Ok(()),
                false => Err(format!("{} does not exist", p.display())),
            };
        }
        let (Some((url, paths)), Some(dir)) = (src.repo(), src.repo_dir(&self.data)) else {
            return Ok(()); // a tool: nothing to fetch
        };
        let d = dir.to_string_lossy().into_owned();
        let patterns: Vec<String> = paths.iter().map(|p| format!("/{p}")).collect();
        if !dir.join(".git").exists() {
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(dir.parent().unwrap_or(&self.data))
                .map_err(|e| e.to_string())?;
            let mut args = vec!["clone", "-q", "--depth", "1"];
            if !patterns.is_empty() {
                args.extend(["--filter=blob:none", "--sparse"]);
            }
            args.extend([url.as_str(), d.as_str()]);
            git_tracked(&args, &url, &dir).map_err(|e| format!("{url}: {e}"))?;
            if !patterns.is_empty() {
                let mut a = vec!["-C", d.as_str(), "sparse-checkout", "set", "--no-cone"];
                a.extend(patterns.iter().map(String::as_str));
                git(&a)?;
            }
        } else if !patterns.is_empty() {
            let mut a = vec!["-C", d.as_str(), "sparse-checkout", "add"];
            a.extend(patterns.iter().map(String::as_str));
            git(&a)?;
        }
        match src.files(&self.data, &self.home) {
            Some(p) if p.exists() => Ok(()),
            _ => Err(format!("{}: no such plugin in {url}", src.canonical())),
        }
    }

    /// Brings every repository in the list up to date, and says what moved. With `apply`
    /// false it only looks: the new commits are fetched and compared, nothing is switched.
    pub fn update(&self, list: &List, apply: bool) -> (Vec<Change>, Vec<String>) {
        let mut dirs: Vec<PathBuf> = list
            .plugins
            .iter()
            .filter_map(|e| Source::parse(&e.source).ok()?.repo_dir(&self.data))
            .collect();
        dirs.sort();
        dirs.dedup();
        let mut errors = Vec::new();
        let mut changes = Vec::new();
        for d in dirs {
            let s = d.to_string_lossy();
            let name = d
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let from = git_out(&["-C", &s, "rev-parse", "HEAD"]).unwrap_or_default();
            if let Err(e) = git(&["-C", &s, "fetch", "-q", "--depth", "1", "origin", "HEAD"]) {
                errors.push(format!("{name}: {e}"));
                continue;
            }
            let to = git_out(&["-C", &s, "rev-parse", "FETCH_HEAD"]).unwrap_or_default();
            if !from.is_empty() && !to.is_empty() && from != to {
                let files = git_out(&["-C", &s, "diff", "--name-only", &from, &to])
                    .map(|t| t.lines().map(str::to_string).collect())
                    .unwrap_or_default();
                changes.push(Change {
                    name: name.clone(),
                    from,
                    to,
                    files,
                });
            }
            if apply && let Err(e) = git(&["-C", &s, "reset", "-q", "--hard", "FETCH_HEAD"]) {
                errors.push(format!("{name}: {e}"));
            }
        }
        if !apply {
            return (changes, errors);
        }
        // Fetches what is missing: a plugin added to plugins.toml by hand, a path newly needed.
        for e in &list.plugins {
            if let Ok(src) = Source::parse(&e.source)
                && let Err(err) = self.fetch(&src)
            {
                errors.push(err);
            }
        }
        (changes, errors)
    }

    /// Deletes a removed plugin's clone, unless another plugin in `list` shares it.
    pub fn forget(&self, src: &Source, list: &List) {
        let id = src.id();
        let _ = std::fs::remove_file(self.data.join("state").join(format!("{id}.installed")));
        for s in Shell::ALL {
            let _ = std::fs::remove_file(self.data.join("run").join(format!("{id}.{}", s.name())));
        }
        let Some(dir) = src.repo_dir(&self.data) else {
            return;
        };
        let shared = list.plugins.iter().any(|e| {
            Source::parse(&e.source)
                .ok()
                .and_then(|s| s.repo_dir(&self.data))
                == Some(dir.clone())
        });
        if !shared && dir.starts_with(self.data.join("repos")) {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    /// `<data>/share/fish/vendor_{functions,completions,conf}.d`: links to the fish plugins'
    /// files. load.fish puts `<data>/share` in `XDG_DATA_DIRS`, so a fish the user's fish starts
    /// (Tide draws its prompt in one) finds them as it would plugins Fisher installed.
    fn fish_vendor(&self, plugins: &[Plugin]) -> std::io::Result<()> {
        let share = self.data.join("share");
        if share.exists() {
            std::fs::remove_dir_all(&share)?;
        }
        for p in plugins.iter().filter(|p| p.entry.enabled) {
            let (Plan::Native, Some(l)) = (p.plan(Shell::Fish), &p.layout) else {
                continue;
            };
            for (from, to) in [
                ("functions", "vendor_functions.d"),
                ("completions", "vendor_completions.d"),
                ("conf.d", "vendor_conf.d"),
            ] {
                let Ok(rd) = std::fs::read_dir(l.root.join(from)) else {
                    continue;
                };
                let dir = share.join("fish").join(to);
                std::fs::create_dir_all(&dir)?;
                for f in rd.flatten() {
                    let link = dir.join(f.file_name());
                    if f.path().extension().is_some_and(|e| e == "fish") && !link.exists() {
                        std::os::unix::fs::symlink(f.path(), link)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Writes the loaders and runners for `list`, and answers the plugins as read.
    pub fn write(&self, list: &List) -> Result<Vec<Plugin>, String> {
        let plugins = render::resolve(list, &self.data, &self.home);
        let w = |name: &str, text: &str| {
            write_if_changed(&self.data.join(name), text)
                .map_err(|e| format!("cannot write {name}: {e}"))
        };
        self.fish_vendor(&plugins)
            .map_err(|e| format!("cannot write fish's plugin folders: {e}"))?;
        for shell in Shell::ALL {
            w(
                &format!("load.{}", shell.name()),
                &render::loader(&plugins, shell, &self.data),
            )?;
        }
        w("fpath.zsh", &render::fpath(&plugins))?;
        for p in plugins.iter().filter(|p| p.entry.enabled) {
            for shell in Shell::ALL {
                if let Plan::Carry { from, .. } = p.plan(shell) {
                    let path = p.runner_path(&self.data, from);
                    write_if_changed(&path, &p.runner(from, &self.data))
                        .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
                }
            }
        }
        Ok(plugins)
    }
}
