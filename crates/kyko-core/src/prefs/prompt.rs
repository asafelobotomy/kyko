//! The Prompt page: `[prompt]`, how kyko's prompt looks in bash, zsh and fish.

use super::{Item, Kind, Page};
use crate::config::{
    PromptConfig, PromptIcons, PromptSeparator, PromptStyle, PromptUse, items_text,
};
use serde_json::{Value as Json, json};

pub const PROMPT: Page = Page {
    id: "prompt",
    title: "Prompt",
    items: &[
        Item {
            key: "prompt.use",
            label: "Use kyko's prompt",
            help: "Auto: only where the shell has no prompt of its own. Always: also over a fish theme (Tide), a PS1 or PROMPT in your files. Starship keeps its own. Applies to new tabs.",
            kind: Kind::Choice(&["auto", "always", "off"]),
        },
        Item {
            key: "prompt.style",
            label: "Style",
            help: "Lean: coloured text. Classic: items on a dark bar. Rainbow: each item on its own colour (needs a Nerd Font).",
            kind: Kind::Choice(&["lean", "classic", "rainbow"]),
        },
        Item {
            key: "prompt.two_lines",
            label: "Two lines",
            help: "The items on one line and what you type on the next.",
            kind: Kind::Bool,
        },
        Item {
            key: "prompt.left",
            label: "Items on the left",
            help: "In order, parted by spaces: dir git python node rust duration jobs time user.",
            kind: Kind::Text,
        },
        Item {
            key: "prompt.right",
            label: "Items on the right",
            help: "The same names, drawn at the right edge.",
            kind: Kind::Text,
        },
        Item {
            key: "prompt.icons",
            label: "Icons",
            help: "Nerd Font icons: none, a few (folder, git, tools) or many.",
            kind: Kind::Choice(&["none", "few", "many"]),
        },
        Item {
            key: "prompt.separator",
            label: "Separators",
            help: "The shapes between items in the classic and rainbow styles.",
            kind: Kind::Choice(&["angled", "round", "slanted", "flat"]),
        },
        Item {
            key: "prompt.frame",
            label: "Frame",
            help: "Joins the two lines with ╭─ and ╰─.",
            kind: Kind::Bool,
        },
        Item {
            key: "prompt.blank_line",
            label: "Blank line before each prompt",
            help: "More room between one command's output and the next prompt.",
            kind: Kind::Bool,
        },
        Item {
            key: "prompt.symbol",
            label: "Prompt symbol",
            help: "What you type after: ❯, $, λ, › or anything up to 8 characters. Green, or red after a failed command.",
            kind: Kind::Text,
        },
        Item {
            key: "prompt.time_24h",
            label: "24-hour time",
            help: "For the time item: 14:05, or 2:05 PM when off.",
            kind: Kind::Bool,
        },
    ],
};

/// The page's values, by key.
pub fn values(p: &PromptConfig, v: &mut Json) {
    v["prompt.use"] = json!(match p.use_ {
        PromptUse::Auto => "auto",
        PromptUse::Always => "always",
        PromptUse::Off => "off",
    });
    v["prompt.style"] = json!(match p.style {
        PromptStyle::Lean => "lean",
        PromptStyle::Classic => "classic",
        PromptStyle::Rainbow => "rainbow",
    });
    v["prompt.two_lines"] = json!(p.two_lines);
    v["prompt.left"] = json!(items_text(&p.left));
    v["prompt.right"] = json!(items_text(&p.right));
    v["prompt.icons"] = json!(match p.icons {
        PromptIcons::None => "none",
        PromptIcons::Few => "few",
        PromptIcons::Many => "many",
    });
    v["prompt.separator"] = json!(match p.separator {
        PromptSeparator::Angled => "angled",
        PromptSeparator::Round => "round",
        PromptSeparator::Slanted => "slanted",
        PromptSeparator::Flat => "flat",
    });
    v["prompt.frame"] = json!(p.frame);
    v["prompt.blank_line"] = json!(p.blank_line);
    v["prompt.symbol"] = json!(p.symbol);
    v["prompt.time_24h"] = json!(p.time_24h);
}
