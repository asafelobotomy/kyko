//! `plugins.toml`: the plugins the user chose, in the order they load.
//!
//! ```toml
//! [[plugin]]
//! source = "omz:git"
//!
//! [[plugin]]
//! source = "jorgebucaran/autopair.fish"
//! enabled = false
//! ```

use serde::{Deserialize, Serialize};

const HEADER: &str =
    "# kyko's shell plugins: Preferences › Plugins, or `kyko plugins`. They load in this order.\n";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// As the user gave it: `omz:git`, `owner/repo`, a git URL, a folder, `tool:zoxide`.
    pub source: String,
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub enabled: bool,
}

fn yes() -> bool {
    true
}

fn is_true(b: &bool) -> bool {
    *b
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct List {
    #[serde(default, rename = "plugin")]
    pub plugins: Vec<Entry>,
}

impl List {
    /// The list in `text`; an empty text is an empty list.
    pub fn parse(text: &str) -> Result<List, String> {
        toml::from_str(text).map_err(|e| format!("plugins.toml: {}", e.message()))
    }

    pub fn to_text(&self) -> String {
        let body = toml::to_string(self).unwrap_or_default();
        format!("{HEADER}{body}")
    }

    /// Where the plugin with this id is in the list.
    pub fn find(&self, id: &str) -> Option<usize> {
        self.plugins
            .iter()
            .position(|e| super::source::Source::parse(&e.source).is_ok_and(|s| s.id() == id))
    }

    /// Adds `source` at the end; false when the same plugin is in the list already.
    pub fn add(&mut self, source: &str) -> Result<bool, String> {
        let s = super::source::Source::parse(source)?;
        if self.find(&s.id()).is_some() {
            return Ok(false);
        }
        self.plugins.push(Entry {
            source: s.canonical(),
            enabled: true,
        });
        Ok(true)
    }

    pub fn remove(&mut self, id: &str) -> bool {
        match self.find(id) {
            Some(i) => {
                self.plugins.remove(i);
                true
            }
            None => false,
        }
    }

    pub fn set_enabled(&mut self, id: &str, on: bool) -> bool {
        match self.find(id) {
            Some(i) => {
                self.plugins[i].enabled = on;
                true
            }
            None => false,
        }
    }

    /// Moves a plugin one place earlier (`up`) or later in the load order.
    pub fn shift(&mut self, id: &str, up: bool) -> bool {
        let Some(i) = self.find(id) else { return false };
        let j = if up { i.checked_sub(1) } else { Some(i + 1) };
        match j {
            Some(j) if j < self.plugins.len() => {
                self.plugins.swap(i, j);
                true
            }
            _ => false,
        }
    }
}
