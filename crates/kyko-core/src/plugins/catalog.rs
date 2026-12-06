//! The catalog the Plugins page offers: favourites from oh-my-zsh, the zsh world, Fisher,
//! bash-it, and tools that work in every shell (`catalog.toml`, compiled in).

use std::collections::BTreeMap;

use serde::Deserialize;

use super::Shell;

const TEXT: &str = include_str!("catalog.toml");

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Item {
    pub source: String,
    pub name: String,
    pub world: String,
    pub about: String,
    #[serde(default)]
    pub instead: BTreeMap<String, String>,
    #[serde(default)]
    pub late: bool,
    /// A tool: the program, its Arch package, and its start-up line and variables per shell.
    #[serde(default)]
    pub needs: Option<String>,
    #[serde(default)]
    pub package: Option<String>,
    #[serde(default)]
    pub init: BTreeMap<String, String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
}

impl Item {
    pub fn instead(&self, shell: Shell) -> Option<&str> {
        self.instead.get(shell.name()).map(String::as_str)
    }

    pub fn init(&self, shell: Shell) -> Option<&str> {
        self.init.get(shell.name()).map(String::as_str)
    }
}

#[derive(Deserialize)]
struct File {
    plugin: Vec<Item>,
}

/// Every catalog entry, in the catalog's order.
pub fn all() -> &'static [Item] {
    static ITEMS: std::sync::OnceLock<Vec<Item>> = std::sync::OnceLock::new();
    ITEMS.get_or_init(|| {
        toml::from_str::<File>(TEXT)
            .map(|f| f.plugin)
            .unwrap_or_default()
    })
}

/// The catalog entry for this plugin id, if it is one.
pub fn find(id: &str) -> Option<&'static Item> {
    all()
        .iter()
        .find(|i| super::source::Source::parse(&i.source).is_ok_and(|s| s.id() == id))
}
