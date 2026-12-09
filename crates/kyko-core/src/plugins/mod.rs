//! Shell plugins from any shell's world, in every shell kyko starts.
//!
//! The user picks plugins on the Plugins page (or `kyko plugins add`): an oh-my-zsh plugin, a
//! Fisher plugin, a bash-it file, any git repository, or a tool such as zoxide. kyko keeps a copy
//! of each under its data folder and writes one loader per shell (`load.bash`, `load.zsh`,
//! `load.fish`) that its shell integration sources after the user's own startup files.
//!
//! A plugin runs as it is in the shells it was written for. In the others kyko carries over what
//! can be carried ([`translate`]): its aliases and variables are rewritten for that shell, and its
//! commands become small wrappers that run them in the plugin's own shell. What only makes sense
//! inside its own shell (key bindings, line-editor widgets, functions that change the folder) is
//! listed as left out, with the catalog's suggestion for that shell where it has one.

pub mod catalog;
pub mod cli;
pub mod emit;
pub mod list;
pub mod render;
pub mod report;
pub mod scan;
pub mod source;
pub mod store;
pub mod translate;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod update_tests;

use std::ffi::OsString;
use std::path::PathBuf;

/// The shells kyko integrates with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Shell {
    Bash,
    Zsh,
    Fish,
}

impl Shell {
    pub const ALL: [Shell; 3] = [Shell::Bash, Shell::Zsh, Shell::Fish];

    pub fn name(self) -> &'static str {
        match self {
            Shell::Bash => "bash",
            Shell::Zsh => "zsh",
            Shell::Fish => "fish",
        }
    }

    pub fn from_name(name: &str) -> Option<Shell> {
        Shell::ALL.into_iter().find(|s| s.name() == name)
    }
}

/// `<data>/kyko/plugins`: `$XDG_DATA_HOME`, else `$HOME/.local/share`. Copies of the plugins,
/// the loaders and the wrappers' runners live here.
pub fn data_dir(env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let get = |k: &str| env(k).filter(|v| !v.is_empty());
    get("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| get("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .map(|d| d.join("kyko/plugins"))
}

/// `<config>/kyko/plugins.toml`: the plugins the user chose, next to `config.toml`.
pub fn list_path(env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    crate::paths::config_path(env).map(|p| p.with_file_name("plugins.toml"))
}
