//! The prompt as `[prompt]` in kyko's config describes it: lean, classic or rainbow, on one
//! line or two, with items on the left and at the right edge. Colours are the terminal's 16
//! (so the kyko or uQ theme restyles it) and the icons are Nerd Font glyphs.

use crate::{Input, Out, duration, short_dir};
use kyko_core::config::{PromptConfig, PromptIcons, PromptItem, PromptSeparator, PromptStyle};

/// One item as drawn: its icon, text and colour (0–15).
struct Seg {
    icon: &'static str,
    text: String,
    color: u8,
}

/// The items `which` makes for `i`, the ones with nothing to say left out.
fn segs(i: &Input, cfg: &PromptConfig, which: &[PromptItem]) -> Vec<Seg> {
    let many = cfg.icons == PromptIcons::Many;
    let few = cfg.icons != PromptIcons::None;
    let icon = |on: bool, glyph: &'static str| if on { glyph } else { "" };
    which
        .iter()
        .filter_map(|item| match item {
            PromptItem::Dir => Some(Seg {
                icon: icon(few, "\u{f07c} "),
                text: short_dir(&i.cwd, &i.home),
                color: 4,
            }),
            PromptItem::Git => i.git.as_ref().map(|g| {
                let mut text = g.head.clone();
                let flags: String = [(g.staged, "+"), (g.modified, "!"), (g.untracked, "?")]
                    .iter()
                    .filter(|(on, _)| *on)
                    .map(|(_, f)| *f)
                    .collect();
                let mut sync = String::new();
                if g.ahead > 0 {
                    sync.push_str(&format!("⇡{}", g.ahead));
                }
                if g.behind > 0 {
                    sync.push_str(&format!("⇣{}", g.behind));
                }
                if !flags.is_empty() || !sync.is_empty() {
                    text.push_str(&format!(" [{flags}{sync}]"));
                }
                let dirty = g.staged || g.modified || g.untracked;
                Seg {
                    icon: icon(few, "\u{e0a0} "),
                    text,
                    color: if cfg.style == PromptStyle::Rainbow && !dirty {
                        2
                    } else if cfg.style == PromptStyle::Rainbow {
                        3
                    } else {
                        5
                    },
                }
            }),
            PromptItem::Python => i.venv.as_ref().map(|v| Seg {
                icon: icon(few, "\u{e73c} "),
                text: v.clone(),
                color: 6,
            }),
            PromptItem::Node => i.node.as_ref().map(|v| Seg {
                icon: icon(few, "\u{e718} "),
                text: v.clone(),
                color: 2,
            }),
            PromptItem::Rust => i.rust.as_ref().map(|v| Seg {
                icon: icon(few, "\u{e7a8} "),
                text: v.clone(),
                color: 1,
            }),
            PromptItem::Duration => duration(i.duration_ms).map(|d| Seg {
                icon: icon(true, "\u{f252} "),
                text: d,
                color: 3,
            }),
            PromptItem::Jobs => (i.jobs > 0).then(|| Seg {
                icon: icon(true, "✦"),
                text: i.jobs.to_string(),
                color: 6,
            }),
            PromptItem::Time => i.time.map(|(h, m)| Seg {
                icon: icon(many, "\u{f017} "),
                text: if cfg.time_24h {
                    format!("{h:02}:{m:02}")
                } else {
                    let pm = if h >= 12 { "PM" } else { "AM" };
                    format!("{}:{m:02} {pm}", (h + 11) % 12 + 1)
                },
                color: 8,
            }),
            PromptItem::User => (i.ssh || i.root).then(|| Seg {
                icon: icon(many, "\u{f007} "),
                text: format!("{}@{}", i.user, i.host),
                color: if i.root { 1 } else { 3 },
            }),
        })
        .collect()
}

/// The glyphs of a separator: (between two coloured items, thin line inside one bar, the end).
fn shapes(sep: PromptSeparator, right: bool) -> (&'static str, &'static str, &'static str) {
    match (sep, right) {
        (PromptSeparator::Angled, false) => ("\u{e0b0}", "\u{e0b1}", "\u{e0b0}"),
        (PromptSeparator::Angled, true) => ("\u{e0b2}", "\u{e0b3}", "\u{e0b2}"),
        (PromptSeparator::Round, false) => ("\u{e0b4}", "\u{e0b5}", "\u{e0b4}"),
        (PromptSeparator::Round, true) => ("\u{e0b6}", "\u{e0b7}", "\u{e0b6}"),
        (PromptSeparator::Slanted, false) => ("\u{e0bc}", "\u{e0bd}", "\u{e0bc}"),
        (PromptSeparator::Slanted, true) => ("\u{e0ba}", "\u{e0bb}", "\u{e0ba}"),
        (PromptSeparator::Flat, _) => ("", "│", ""),
    }
}

fn fg(c: u8) -> String {
    format!("38;5;{c}")
}
fn bg(c: u8) -> String {
    format!("48;5;{c}")
}

/// The items drawn in the configured style. `right`: for the right edge (shapes point left).
fn bar(o: &mut Out, segs: &[Seg], cfg: &PromptConfig, right: bool) {
    let (join, thin, end) = shapes(cfg.separator, right);
    match cfg.style {
        PromptStyle::Lean => {
            for (n, s) in segs.iter().enumerate() {
                if n > 0 {
                    o.plain(" ");
                }
                let code = if s.color == 8 {
                    "90".to_string()
                } else {
                    format!("1;{}", 30 + s.color)
                };
                o.styled(&code, &format!("{}{}", s.icon, s.text));
            }
        }
        PromptStyle::Classic => {
            // One grey bar, dark text, thin lines between the items.
            if segs.is_empty() {
                return;
            }
            if right {
                o.styled(&fg(8), end);
            }
            for (n, s) in segs.iter().enumerate() {
                if n > 0 {
                    o.styled(&format!("{};{}", bg(8), fg(0)), thin);
                }
                o.styled(
                    &format!("{};1;{}", bg(8), fg(0)),
                    &format!(" {}{} ", s.icon, s.text),
                );
            }
            if !right {
                o.styled(&fg(8), end);
            }
        }
        PromptStyle::Rainbow => {
            if segs.is_empty() {
                return;
            }
            let ink = format!("1;{}", fg(0));
            if right {
                o.styled(&fg(segs[0].color), end);
            }
            for (n, s) in segs.iter().enumerate() {
                if n > 0 && right {
                    o.styled(&format!("{};{}", bg(segs[n - 1].color), fg(s.color)), join);
                } else if n > 0 {
                    o.styled(&format!("{};{}", bg(s.color), fg(segs[n - 1].color)), join);
                }
                o.styled(
                    &format!("{};{ink}", bg(s.color)),
                    &format!(" {}{} ", s.icon, s.text),
                );
            }
            if !right {
                o.styled(&fg(segs[segs.len() - 1].color), end);
            }
        }
    }
}

/// How many cells `s` takes: one per character, two for wide ones. Escapes are not counted.
fn width(s: &str) -> usize {
    let mut n = 0;
    let mut in_esc = false;
    for c in s.chars() {
        match c {
            '\x1b' => in_esc = true,
            'm' if in_esc => in_esc = false,
            '\x01' | '\x02' => {}
            _ if in_esc => {}
            _ => n += if is_wide(c) { 2 } else { 1 },
        }
    }
    n
}

fn is_wide(c: char) -> bool {
    matches!(u32::from(c), 0x1100..=0x115f | 0x2e80..=0xa4cf | 0xac00..=0xd7a3 | 0xf900..=0xfaff
        | 0xfe30..=0xfe4f | 0xff00..=0xff60 | 0xffe0..=0xffe6 | 0x1f300..=0x1faff)
}

/// Which part of the prompt to draw: fish asks for the right-hand items on their own (its
/// `fish_right_prompt`) when the prompt is one line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Whole,
    Right,
}

/// The prompt, `columns` wide, for the shell in `i`.
pub fn render_with(i: &Input, cfg: &PromptConfig, columns: u16, part: Part) -> String {
    let new_out = |wrap| Out {
        shell: i.shell,
        text: String::new(),
        wrap,
    };
    let right = segs(i, cfg, &cfg.right);
    let mut r = new_out(true);
    bar(&mut r, &right, cfg, true);
    if part == Part::Right {
        // On two lines they are already drawn on the first.
        return if cfg.two_lines { String::new() } else { r.text };
    }
    let mut o = new_out(true);
    if cfg.blank_line {
        o.plain("\n");
    }
    let mut line = new_out(true);
    if cfg.two_lines && cfg.frame {
        line.styled("90", "╭─");
    }
    bar(&mut line, &segs(i, cfg, &cfg.left), cfg, false);
    o.raw(&line.text);
    if !right.is_empty() {
        let (lw, rw) = (width(&line.text), width(&r.text));
        let cols = usize::from(columns);
        if cfg.two_lines {
            // The first line is not edited: the right-hand items go after a run of spaces.
            if lw + rw < cols {
                o.plain(&" ".repeat(cols - lw - rw));
                o.raw(&r.text);
            }
        } else if i.shell != crate::Shell::Fish && lw + rw + 20 < cols {
            // Drawn at the right edge, then the cursor goes back; the shell is told they take
            // no room, so the line it edits is not moved.
            let mut z = new_out(false);
            bar(&mut z, &right, cfg, true);
            o.zero_width(&format!("\x1b7\x1b[{}G{}\x1b8", cols - rw + 1, z.text));
        }
    }
    if cfg.two_lines {
        o.plain("\n");
        if cfg.frame {
            o.styled("90", "╰─");
        }
    } else if !line.text.is_empty() {
        o.plain(" ");
    }
    if i.status != 0 {
        o.styled("1;31", &format!("✘ {} ", i.status));
    }
    o.styled(if i.status == 0 { "1;32" } else { "1;31" }, &cfg.symbol);
    o.plain(" ");
    o.text
}

#[cfg(test)]
mod tests;
