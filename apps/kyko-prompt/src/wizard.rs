//! `kyko-prompt configure`: a few questions, each showing the prompt every answer gives, then
//! the choices are saved to `[prompt]` in kyko's config. The next prompt in every kyko tab
//! has the new look.

use std::io::{BufRead, Write};
use std::process::ExitCode;

use crate::{Git, Input, Part, Shell, render_with};
use kyko_core::config::{
    PromptConfig, PromptIcons, PromptItem, PromptSeparator, PromptStyle, PromptUse,
};

/// A sample of what a prompt shows, for the pictures.
pub fn sample() -> Input {
    Input {
        shell: Shell::Fish,
        status: 0,
        duration_ms: 5_000,
        jobs: 0,
        cwd: "/home/you/src/kyko".into(),
        home: "/home/you".into(),
        venv: None,
        git: Some(Git {
            head: "main".into(),
            modified: true,
            ahead: 1,
            ..Git::default()
        }),
        node: None,
        rust: Some("1.90.0".into()),
        time: Some((9, 41)),
        user: "you".into(),
        host: "box".into(),
        ssh: false,
        root: false,
    }
}

/// One question: its text and its answers, each a name and the settings it makes.
type Answer = (&'static str, Box<dyn Fn(&mut PromptConfig)>);

fn questions(c: &PromptConfig) -> Vec<(&'static str, Vec<Answer>)> {
    let mut q: Vec<(&'static str, Vec<Answer>)> = vec![
        (
            "Style",
            vec![
                (
                    "Lean",
                    Box::new(|c: &mut PromptConfig| c.style = PromptStyle::Lean) as _,
                ),
                (
                    "Classic",
                    Box::new(|c: &mut PromptConfig| c.style = PromptStyle::Classic),
                ),
                (
                    "Rainbow",
                    Box::new(|c: &mut PromptConfig| c.style = PromptStyle::Rainbow),
                ),
            ],
        ),
        (
            "Lines",
            vec![
                (
                    "One line",
                    Box::new(|c: &mut PromptConfig| c.two_lines = false) as _,
                ),
                (
                    "Two lines",
                    Box::new(|c: &mut PromptConfig| c.two_lines = true),
                ),
            ],
        ),
    ];
    if c.style != PromptStyle::Lean {
        q.push((
            "Separators",
            vec![
                (
                    "Angled",
                    Box::new(|c: &mut PromptConfig| c.separator = PromptSeparator::Angled) as _,
                ),
                (
                    "Round",
                    Box::new(|c: &mut PromptConfig| c.separator = PromptSeparator::Round),
                ),
                (
                    "Slanted",
                    Box::new(|c: &mut PromptConfig| c.separator = PromptSeparator::Slanted),
                ),
                (
                    "Flat",
                    Box::new(|c: &mut PromptConfig| c.separator = PromptSeparator::Flat),
                ),
            ],
        ));
    }
    q.push((
        "Icons",
        vec![
            (
                "None",
                Box::new(|c: &mut PromptConfig| c.icons = PromptIcons::None) as _,
            ),
            (
                "A few",
                Box::new(|c: &mut PromptConfig| c.icons = PromptIcons::Few),
            ),
            (
                "Many",
                Box::new(|c: &mut PromptConfig| c.icons = PromptIcons::Many),
            ),
        ],
    ));
    q.push((
        "Right side",
        vec![
            (
                "Nothing",
                Box::new(|c: &mut PromptConfig| set_right(c, &[])) as _,
            ),
            (
                "Time",
                Box::new(|c: &mut PromptConfig| set_right(c, &[PromptItem::Time])),
            ),
            (
                "Tools and time",
                Box::new(|c: &mut PromptConfig| {
                    set_right(
                        c,
                        &[
                            PromptItem::Python,
                            PromptItem::Node,
                            PromptItem::Rust,
                            PromptItem::Duration,
                            PromptItem::Jobs,
                            PromptItem::Time,
                        ],
                    )
                }),
            ),
        ],
    ));
    if c.two_lines {
        q.push((
            "Frame",
            vec![
                (
                    "No frame",
                    Box::new(|c: &mut PromptConfig| c.frame = false) as _,
                ),
                ("Frame", Box::new(|c: &mut PromptConfig| c.frame = true)),
            ],
        ));
    }
    q.push((
        "Spacing",
        vec![
            (
                "Compact",
                Box::new(|c: &mut PromptConfig| c.blank_line = false) as _,
            ),
            (
                "Sparse",
                Box::new(|c: &mut PromptConfig| c.blank_line = true),
            ),
        ],
    ));
    q.push((
        "Prompt symbol",
        vec![
            (
                "❯",
                Box::new(|c: &mut PromptConfig| c.symbol = "❯".into()) as _,
            ),
            ("$", Box::new(|c: &mut PromptConfig| c.symbol = "$".into())),
            ("λ", Box::new(|c: &mut PromptConfig| c.symbol = "λ".into())),
            ("›", Box::new(|c: &mut PromptConfig| c.symbol = "›".into())),
        ],
    ));
    q.push((
        "Over your shell's own prompt?",
        vec![
            (
                "Only when the shell has none",
                Box::new(|c: &mut PromptConfig| c.use_ = PromptUse::Auto) as _,
            ),
            (
                "Always (over fish themes, a PS1, Tide)",
                Box::new(|c: &mut PromptConfig| c.use_ = PromptUse::Always),
            ),
        ],
    ));
    q
}

/// The right side holds `items`; whatever moves there leaves the left.
fn set_right(c: &mut PromptConfig, items: &[PromptItem]) {
    c.right = items.to_vec();
    let base = PromptConfig::default().left;
    c.left = base.into_iter().filter(|i| !items.contains(i)).collect();
}

/// Draws the prompt `c` gives, indented, `columns` wide.
fn picture(c: &PromptConfig, columns: u16) -> String {
    let text = render_with(&sample(), c, columns.saturating_sub(4), Part::Whole);
    let mut out = String::new();
    for line in text.trim_end_matches(' ').split('\n') {
        out.push_str("    ");
        out.push_str(line);
        out.push_str("\x1b[0m\n");
    }
    out
}

/// Runs the questions on the terminal and saves the answers.
pub fn run() -> ExitCode {
    let columns = std::env::var("COLUMNS")
        .ok()
        .and_then(|c| c.parse().ok())
        .unwrap_or(80u16)
        .min(100);
    let mut cfg = crate::load_config();
    let stdin = std::io::stdin();
    let mut lines = stdin.lock().lines();
    let mut out = std::io::stdout();
    let mut n = 0;
    loop {
        let qs = questions(&cfg);
        let Some((title, answers)) = qs.get(n) else {
            break;
        };
        let _ = write!(
            out,
            "\x1b[2J\x1b[H\x1b[1mkyko prompt\x1b[0m  ({} of {})\n\n\x1b[1m{title}\x1b[0m\n\n",
            n + 1,
            qs.len()
        );
        for (k, (name, apply)) in answers.iter().enumerate() {
            let mut c = cfg.clone();
            apply(&mut c);
            let _ = write!(out, "({}) {name}\n{}\n", k + 1, picture(&c, columns));
        }
        let _ = write!(
            out,
            "Pick 1-{}{}, or q to stop without saving: ",
            answers.len(),
            if n > 0 { ", b to go back" } else { "" }
        );
        let _ = out.flush();
        let Some(Ok(line)) = lines.next() else {
            return ExitCode::from(1);
        };
        match line.trim() {
            "q" => {
                let _ = writeln!(out, "Nothing was changed.");
                return ExitCode::SUCCESS;
            }
            "b" if n > 0 => n -= 1,
            a => {
                if let Some((_, apply)) = a
                    .parse::<usize>()
                    .ok()
                    .and_then(|k| answers.get(k.wrapping_sub(1)))
                {
                    apply(&mut cfg);
                    n += 1;
                }
            }
        }
    }
    let _ = write!(
        out,
        "\x1b[2J\x1b[H\x1b[1mYour prompt\x1b[0m\n\n{}\nSave it? (y/n) ",
        picture(&cfg, columns)
    );
    let _ = out.flush();
    if !matches!(lines.next(), Some(Ok(l)) if l.trim().eq_ignore_ascii_case("y")) {
        let _ = writeln!(out, "Nothing was changed.");
        return ExitCode::SUCCESS;
    }
    match crate::save_config(&cfg) {
        Ok(path) => {
            let _ = writeln!(
                out,
                "Saved to {path}. Every kyko tab shows it from its next prompt."
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("kyko-prompt: could not save: {e}");
            ExitCode::from(1)
        }
    }
}
