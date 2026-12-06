//! The prompt as rich text for kyko's Preferences: the escape codes [`crate::render_with`]
//! writes, turned into coloured spans with the theme's colours.

use crate::{Part, render_with, wizard::sample};
use kyko_core::config::PromptConfig;

/// The sample prompt `cfg` gives (twice: after a command that worked and after one that
/// failed), in HTML, with `ansi` the theme's 16 colours and `fg` its text colour.
pub fn preview(cfg: &PromptConfig, ansi: &[u32; 16], fg: u32, columns: u16) -> String {
    let mut i = sample();
    let mut out = to_html(&render_with(&i, cfg, columns, Part::Whole), ansi, fg);
    out.push_str("<br>");
    i.status = 1;
    i.duration_ms = 0;
    out.push_str(&to_html(
        &render_with(&i, cfg, columns, Part::Whole),
        ansi,
        fg,
    ));
    out
}

#[derive(Clone, Copy, Default)]
struct Pen {
    fg: Option<u32>,
    bg: Option<u32>,
    bold: bool,
}

/// Text with SGR escapes as HTML spans. Other escapes (cursor moves) are dropped.
pub fn to_html(text: &str, ansi: &[u32; 16], default_fg: u32) -> String {
    let mut out = String::new();
    let mut pen = Pen::default();
    let mut chars = text.chars().peekable();
    let mut run = String::new();
    let flush = |out: &mut String, run: &mut String, pen: Pen| {
        if run.is_empty() {
            return;
        }
        let fg = pen.fg.unwrap_or(default_fg);
        let mut style = format!("color:#{fg:06x};");
        if let Some(b) = pen.bg {
            style.push_str(&format!("background-color:#{b:06x};"));
        }
        if pen.bold {
            style.push_str("font-weight:bold;");
        }
        out.push_str(&format!("<span style=\"{style}\">{}</span>", run));
        run.clear();
    };
    while let Some(c) = chars.next() {
        match c {
            '\x1b' => {
                if chars.peek() != Some(&'[') {
                    chars.next();
                    continue;
                }
                chars.next();
                let mut params = String::new();
                let mut fin = ' ';
                for p in chars.by_ref() {
                    if p.is_ascii_alphabetic() {
                        fin = p;
                        break;
                    }
                    params.push(p);
                }
                if fin == 'm' {
                    flush(&mut out, &mut run, pen);
                    apply(&mut pen, &params, ansi);
                }
            }
            '\x01' | '\x02' => {}
            '\n' => {
                flush(&mut out, &mut run, pen);
                out.push_str("<br>");
            }
            ' ' => run.push_str("&nbsp;"),
            '<' => run.push_str("&lt;"),
            '>' => run.push_str("&gt;"),
            '&' => run.push_str("&amp;"),
            c => run.push(c),
        }
    }
    flush(&mut out, &mut run, pen);
    out
}

fn apply(pen: &mut Pen, params: &str, ansi: &[u32; 16]) {
    let nums: Vec<u32> = params.split(';').map(|p| p.parse().unwrap_or(0)).collect();
    let mut k = 0;
    while k < nums.len() {
        match nums[k] {
            0 => *pen = Pen::default(),
            1 => pen.bold = true,
            n @ 30..=37 => pen.fg = Some(ansi[(n - 30) as usize]),
            n @ 90..=97 => pen.fg = Some(ansi[(n - 90 + 8) as usize]),
            38 | 48 if nums.get(k + 1) == Some(&5) => {
                let c = nums.get(k + 2).map(|n| ansi[(*n as usize).min(15)]);
                if nums[k] == 38 {
                    pen.fg = c;
                } else {
                    pen.bg = c;
                }
                k += 2;
            }
            _ => {}
        }
        k += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_become_spans_and_text_is_escaped() {
        let mut ansi = [0u32; 16];
        ansi[4] = 0x0000ff;
        ansi[2] = 0x00ff00;
        let h = to_html(
            "\x01\x1b[1;34m\x02a<b\x1b[0m \x1b[48;5;2;38;5;4mx\n",
            &ansi,
            0xffffff,
        );
        assert_eq!(
            h,
            "<span style=\"color:#0000ff;font-weight:bold;\">a&lt;b</span>\
             <span style=\"color:#ffffff;\">&nbsp;</span>\
             <span style=\"color:#0000ff;background-color:#00ff00;\">x</span><br>"
        );
    }

    #[test]
    fn the_preview_shows_a_good_and_a_failed_prompt() {
        let p = preview(&PromptConfig::default(), &[0x111111; 16], 0xeeeeee, 60);
        assert!(p.contains("main") && p.contains("✘&nbsp;1"), "{p}");
    }
}
