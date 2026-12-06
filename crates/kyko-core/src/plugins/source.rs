//! Where a plugin comes from, as the user writes it.
//!
//! - `omz:git`: a plugin from oh-my-zsh (`plugins/git`).
//! - `owner/repo`, `owner/repo/sub/path`: a GitHub repository, as Fisher and zinit name them.
//! - `https://host/owner/repo[.git]`, `https://github.com/o/r/tree/<branch>/<path>`,
//!   `git@host:owner/repo.git`: any git repository.
//! - `/a/folder`, `~/a/folder`: a plugin already on disk, used where it is.
//! - `tool:zoxide`: a program with an init line per shell, from the catalog.

use std::path::{Path, PathBuf};

const OMZ_URL: &str = "https://github.com/ohmyzsh/ohmyzsh";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    Omz(String),
    Git {
        url: String,
        /// Only this file or folder of the repository is the plugin.
        path: Option<String>,
    },
    Local(PathBuf),
    Tool(String),
}

fn word_ok(w: &str) -> bool {
    !w.is_empty()
        && w != "."
        && w != ".."
        && w.chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-+@".contains(c))
}

fn path_ok(p: &str) -> bool {
    p.split('/').all(word_ok)
}

/// `owner/repo[/path]` on GitHub.
fn short(text: &str) -> Option<Source> {
    let parts: Vec<&str> = text.split('/').collect();
    if parts.len() < 2 || !parts.iter().all(|p| word_ok(p)) {
        return None;
    }
    let path = (parts.len() > 2).then(|| parts[2..].join("/"));
    Some(Source::Git {
        url: format!("https://github.com/{}/{}", parts[0], parts[1]),
        path,
    })
}

fn url(text: &str) -> Result<Source, String> {
    let rest = text
        .strip_prefix("https://")
        .or_else(|| text.strip_prefix("http://"));
    if let Some(rest) = rest {
        let rest = rest.trim_end_matches('/');
        let parts: Vec<&str> = rest.split('/').collect();
        if parts.len() < 3 || !parts.iter().all(|p| word_ok(p)) {
            return Err(format!("{text}: not a repository address"));
        }
        let repo = parts[2].trim_end_matches(".git");
        // GitHub and GitLab's address of a folder: …/tree/<branch>/<path> (GitLab adds `-/`).
        let tail: Vec<&str> = parts[3..]
            .iter()
            .copied()
            .skip_while(|p| *p == "-")
            .collect();
        let path = match tail.as_slice() {
            ["tree" | "blob", _branch, path @ ..] if !path.is_empty() => Some(path.join("/")),
            [] => None,
            _ => return Err(format!("{text}: not a repository or a folder in one")),
        };
        return Ok(Source::Git {
            url: format!("https://{}/{}/{}", parts[0], parts[1], repo),
            path,
        });
    }
    if let Some(rest) = text.strip_prefix("git@") {
        let (host, repo) = rest
            .split_once(':')
            .ok_or_else(|| format!("{text}: not a repository address"))?;
        let repo = repo.trim_end_matches(".git");
        if !word_ok(host) || !path_ok(repo) || repo.split('/').count() != 2 {
            return Err(format!("{text}: not a repository address"));
        }
        return Ok(Source::Git {
            url: format!("https://{host}/{repo}"),
            path: None,
        });
    }
    Err(format!("{text}: not a repository address"))
}

impl Source {
    pub fn parse(text: &str) -> Result<Source, String> {
        let t = text.trim();
        if let Some(name) = t.strip_prefix("omz:") {
            return if word_ok(name) {
                Ok(Source::Omz(name.to_string()))
            } else {
                Err(format!("{t}: not an oh-my-zsh plugin name"))
            };
        }
        if let Some(name) = t.strip_prefix("tool:") {
            return if word_ok(name) {
                Ok(Source::Tool(name.to_string()))
            } else {
                Err(format!("{t}: not a tool name"))
            };
        }
        if t.starts_with('/') || t.starts_with("~/") {
            return Ok(Source::Local(PathBuf::from(t)));
        }
        if t.contains("://") || t.starts_with("git@") {
            return url(t);
        }
        short(t).ok_or_else(|| {
            format!("{t}: give omz:NAME, owner/repo, a git address, a folder or tool:NAME")
        })
    }

    /// The text kept in `plugins.toml`, which parses back to the same source.
    pub fn canonical(&self) -> String {
        match self {
            Source::Omz(n) => format!("omz:{n}"),
            Source::Tool(n) => format!("tool:{n}"),
            Source::Local(p) => p.to_string_lossy().into_owned(),
            Source::Git { url, path } => {
                let short = url.strip_prefix("https://github.com/");
                match (short, path) {
                    (Some(s), None) => s.to_string(),
                    (Some(s), Some(p)) => format!("{s}/{p}"),
                    (None, None) => url.clone(),
                    (None, Some(p)) => format!("{url}/tree/HEAD/{p}"),
                }
            }
        }
    }

    /// A short name, unique enough within one list: `omz-git`, `autopair.fish`, `zoxide`.
    pub fn id(&self) -> String {
        let last = |s: &str| s.rsplit('/').next().unwrap_or(s).to_string();
        match self {
            Source::Omz(n) => format!("omz-{n}"),
            Source::Tool(n) => n.clone(),
            Source::Local(p) => last(&p.to_string_lossy()),
            Source::Git { url, path: None } => last(url),
            Source::Git { url, path: Some(p) } => {
                let f = last(p);
                let f = f.trim_end_matches(".bash");
                let f = [".plugin", ".aliases", ".completion"]
                    .iter()
                    .fold(f, |f, x| f.trim_end_matches(x));
                format!("{}-{f}", last(url))
            }
        }
    }

    /// The repository to clone and the paths of it to check out (all of it when empty).
    pub fn repo(&self) -> Option<(String, Vec<String>)> {
        match self {
            Source::Omz(n) => Some((OMZ_URL.into(), vec![format!("plugins/{n}"), "lib".into()])),
            // A single file may source its neighbours (bash-it's general.aliases.bash does): take
            // its whole folder.
            Source::Git { url, path } => Some((
                url.clone(),
                path.iter()
                    .map(|p| match p.rsplit_once('/') {
                        Some((dir, f)) if f.contains('.') => dir.to_string(),
                        _ => p.clone(),
                    })
                    .collect(),
            )),
            _ => None,
        }
    }

    /// The clone's folder under `data`: `repos/github.com_owner_repo`.
    pub fn repo_dir(&self, data: &Path) -> Option<PathBuf> {
        let (url, _) = self.repo()?;
        let key = url.trim_start_matches("https://").replace(['/', ':'], "_");
        Some(data.join("repos").join(key))
    }

    /// Where the plugin's own files are: a folder, or a single file.
    pub fn files(&self, data: &Path, home: &Path) -> Option<PathBuf> {
        match self {
            Source::Omz(n) => Some(self.repo_dir(data)?.join("plugins").join(n)),
            Source::Git { path, .. } => {
                let d = self.repo_dir(data)?;
                Some(path.as_ref().map_or(d.clone(), |p| d.join(p)))
            }
            Source::Local(p) => Some(match p.strip_prefix("~") {
                Ok(rest) => home.join(rest),
                Err(_) => p.clone(),
            }),
            Source::Tool(_) => None,
        }
    }
}
