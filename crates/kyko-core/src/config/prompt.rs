//! `[prompt]`: how kyko's prompt looks, in bash, zsh and fish alike. `kyko-prompt` reads it
//! before each prompt, so a change shows at the next one.

use super::reader::{Reader, Section};
use toml::Table;

/// When kyko draws the prompt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptUse {
    /// Only when the shell has no prompt of its own (and starship is not running).
    Auto,
    /// Always, over the shell's own prompt (a fish theme, a PS1 in `.bashrc`, starship).
    Always,
    Off,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptStyle {
    /// Coloured text, no backgrounds.
    Lean,
    /// Items on a grey bar, parted by thin lines.
    Classic,
    /// Each item on its own colour, joined by separator shapes (powerline).
    Rainbow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptIcons {
    None,
    /// The folder, git and tool icons.
    Few,
    /// An icon on every item.
    Many,
}

/// The shape between items in the rainbow style.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptSeparator {
    Angled,
    Round,
    Slanted,
    Flat,
}

/// Something the prompt can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptItem {
    /// The folder.
    Dir,
    /// Branch, changes and how far ahead or behind.
    Git,
    /// The Python virtual environment.
    Python,
    /// Node's version, in a folder with a `package.json`.
    Node,
    /// Rust's version, in a folder with a `Cargo.toml`.
    Rust,
    /// How long the last command took (from 3 seconds).
    Duration,
    /// Jobs in the background.
    Jobs,
    /// The time the prompt was drawn.
    Time,
    /// `user@host`, over ssh or as root only.
    User,
}

impl PromptItem {
    pub const ALL: [(&'static str, PromptItem); 9] = [
        ("dir", PromptItem::Dir),
        ("git", PromptItem::Git),
        ("python", PromptItem::Python),
        ("node", PromptItem::Node),
        ("rust", PromptItem::Rust),
        ("duration", PromptItem::Duration),
        ("jobs", PromptItem::Jobs),
        ("time", PromptItem::Time),
        ("user", PromptItem::User),
    ];

    pub fn name(self) -> &'static str {
        PromptItem::ALL
            .iter()
            .find(|(_, i)| *i == self)
            .map_or("", |(n, _)| n)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PromptConfig {
    pub use_: PromptUse,
    pub style: PromptStyle,
    /// The items on one line and the input on the next.
    pub two_lines: bool,
    pub left: Vec<PromptItem>,
    /// Items at the right edge of the first line.
    pub right: Vec<PromptItem>,
    pub icons: PromptIcons,
    pub separator: PromptSeparator,
    /// `╭─` and `╰─` joining the two lines.
    pub frame: bool,
    /// An empty line before each prompt.
    pub blank_line: bool,
    /// What the input follows: `❯`, `$`, `λ`…
    pub symbol: String,
    pub time_24h: bool,
}

impl Default for PromptConfig {
    fn default() -> Self {
        use PromptItem::*;
        PromptConfig {
            use_: PromptUse::Auto,
            style: PromptStyle::Lean,
            two_lines: true,
            left: vec![Dir, Git, Python, Duration, Jobs],
            right: Vec::new(),
            icons: PromptIcons::Few,
            separator: PromptSeparator::Angled,
            frame: false,
            blank_line: false,
            symbol: "❯".into(),
            time_24h: true,
        }
    }
}

pub(crate) const KEYS: &[&str] = &[
    "use",
    "style",
    "two_lines",
    "left",
    "right",
    "icons",
    "separator",
    "frame",
    "blank_line",
    "symbol",
    "time_24h",
];

/// Item names, parted by spaces: `"dir git python"`. Unknown names are warned about and
/// left out; each item shows once.
pub fn parse_items(text: &str) -> (Vec<PromptItem>, Vec<String>) {
    let mut out = Vec::new();
    let mut bad = Vec::new();
    for word in text.split([' ', ',']).filter(|w| !w.is_empty()) {
        match PromptItem::ALL.iter().find(|(n, _)| *n == word) {
            Some((_, i)) if !out.contains(i) => out.push(*i),
            Some(_) => {}
            None => bad.push(word.to_string()),
        }
    }
    (out, bad)
}

/// Items as written in the file.
pub fn items_text(items: &[PromptItem]) -> String {
    items.iter().map(|i| i.name()).collect::<Vec<_>>().join(" ")
}

impl Reader {
    pub(crate) fn prompt(&mut self, root: &Table) -> PromptConfig {
        let d = PromptConfig::default();
        let s = self.section(root, "prompt", "prompt", KEYS);
        let left = self.items(&s, "left", d.left.clone());
        let right = self.items(&s, "right", d.right.clone());
        let symbol = match self.string(&s, "symbol") {
            Some(v) if !v.trim().is_empty() && v.chars().count() <= 8 && !v.contains('\n') => {
                v.to_string()
            }
            Some(_) => {
                self.warn("prompt.symbol", "empty, too long or more than one line");
                d.symbol.clone()
            }
            None => d.symbol.clone(),
        };
        PromptConfig {
            use_: self.choice(
                &s,
                "use",
                &[
                    ("auto", PromptUse::Auto),
                    ("always", PromptUse::Always),
                    ("off", PromptUse::Off),
                ],
                d.use_,
            ),
            style: self.choice(
                &s,
                "style",
                &[
                    ("lean", PromptStyle::Lean),
                    ("classic", PromptStyle::Classic),
                    ("rainbow", PromptStyle::Rainbow),
                ],
                d.style,
            ),
            two_lines: self.bool(&s, "two_lines", d.two_lines),
            left,
            right,
            icons: self.choice(
                &s,
                "icons",
                &[
                    ("none", PromptIcons::None),
                    ("few", PromptIcons::Few),
                    ("many", PromptIcons::Many),
                ],
                d.icons,
            ),
            separator: self.choice(
                &s,
                "separator",
                &[
                    ("angled", PromptSeparator::Angled),
                    ("round", PromptSeparator::Round),
                    ("slanted", PromptSeparator::Slanted),
                    ("flat", PromptSeparator::Flat),
                ],
                d.separator,
            ),
            frame: self.bool(&s, "frame", d.frame),
            blank_line: self.bool(&s, "blank_line", d.blank_line),
            symbol,
            time_24h: self.bool(&s, "time_24h", d.time_24h),
        }
    }

    fn items(&mut self, s: &Section, key: &str, default: Vec<PromptItem>) -> Vec<PromptItem> {
        let Some(text) = self.string(s, key) else {
            return default;
        };
        let (items, bad) = parse_items(text);
        if !bad.is_empty() {
            let names: Vec<&str> = PromptItem::ALL.iter().map(|(n, _)| *n).collect();
            self.warn(
                format!("prompt.{key}"),
                format!("unknown {}: use {}", bad.join(", "), names.join(", ")),
            );
        }
        items
    }
}
