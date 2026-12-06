use super::*;
use crate::{Git, Shell};
use kyko_core::config::{PromptConfig, PromptItem, PromptSeparator, PromptStyle};

fn input() -> Input {
    Input {
        shell: Shell::Fish,
        status: 0,
        duration_ms: 0,
        jobs: 0,
        cwd: "/home/u/src".into(),
        home: "/home/u".into(),
        venv: None,
        git: Some(Git {
            head: "main".into(),
            ..Git::default()
        }),
        node: None,
        rust: Some("1.90.0".into()),
        time: Some((14, 5)),
        user: "u".into(),
        host: "box".into(),
        ssh: false,
        root: false,
    }
}

fn visible(s: &str) -> String {
    let mut out = String::new();
    let mut esc = false;
    for c in s.chars() {
        match c {
            '\x1b' => esc = true,
            'm' if esc => esc = false,
            _ if esc => {}
            _ => out.push(c),
        }
    }
    out
}

#[test]
fn lean_draws_coloured_text_on_two_lines() {
    let cfg = PromptConfig::default();
    let t = render_with(&input(), &cfg, 80, Part::Whole);
    assert_eq!(visible(&t), "\u{f07c} ~/src \u{e0a0} main\n❯ ");
    assert!(t.contains("\x1b[1;34m"));
}

#[test]
fn one_line_puts_the_symbol_after_the_items() {
    let cfg = PromptConfig {
        two_lines: false,
        symbol: "$".into(),
        ..PromptConfig::default()
    };
    let t = render_with(&input(), &cfg, 80, Part::Whole);
    assert_eq!(visible(&t), "\u{f07c} ~/src \u{e0a0} main $ ");
}

#[test]
fn right_items_are_padded_to_the_edge_on_the_first_line() {
    let cfg = PromptConfig {
        right: vec![PromptItem::Rust, PromptItem::Time],
        icons: kyko_core::config::PromptIcons::None,
        ..PromptConfig::default()
    };
    let t = visible(&render_with(&input(), &cfg, 40, Part::Whole));
    let first = t.lines().next().unwrap();
    assert_eq!(first.chars().count(), 40, "{first:?}");
    assert!(first.ends_with("1.90.0 14:05"), "{first:?}");
}

#[test]
fn right_items_that_do_not_fit_are_left_out() {
    let cfg = PromptConfig {
        right: vec![PromptItem::Rust],
        ..PromptConfig::default()
    };
    let t = visible(&render_with(&input(), &cfg, 20, Part::Whole));
    assert!(!t.contains("1.90.0"));
}

#[test]
fn one_line_right_items_go_to_the_edge_without_taking_room_in_bash() {
    let mut i = input();
    i.shell = Shell::Bash;
    let cfg = PromptConfig {
        two_lines: false,
        right: vec![PromptItem::Time],
        ..PromptConfig::default()
    };
    let t = render_with(&i, &cfg, 80, Part::Whole);
    assert!(t.contains("\x01\x1b7\x1b[76G"), "{t:?}");
    assert!(t.contains("\x1b8\x02"));
    // fish draws them itself, from `--part right`.
    i.shell = Shell::Fish;
    assert!(!render_with(&i, &cfg, 80, Part::Whole).contains("14:05"));
    assert!(render_with(&i, &cfg, 80, Part::Right).contains("14:05"));
}

#[test]
fn rainbow_puts_each_item_on_its_colour_with_shapes_between() {
    let cfg = PromptConfig {
        style: PromptStyle::Rainbow,
        ..PromptConfig::default()
    };
    let t = render_with(&input(), &cfg, 80, Part::Whole);
    assert!(t.contains("\x1b[48;5;4;1;38;5;0m"), "{t:?}");
    // From the folder's blue to git's green (clean).
    assert!(t.contains("\x1b[48;5;2;38;5;4m\u{e0b0}"), "{t:?}");
    assert!(t.contains("\x1b[38;5;2m\u{e0b0}"));
    let round = PromptConfig {
        separator: PromptSeparator::Round,
        ..cfg
    };
    assert!(render_with(&input(), &round, 80, Part::Whole).contains('\u{e0b4}'));
}

#[test]
fn classic_parts_items_with_thin_lines() {
    let cfg = PromptConfig {
        style: PromptStyle::Classic,
        ..PromptConfig::default()
    };
    let t = visible(&render_with(&input(), &cfg, 80, Part::Whole));
    assert!(
        t.contains(" \u{f07c} ~/src \u{e0b1} \u{e0a0} main \u{e0b0}"),
        "{t:?}"
    );
}

#[test]
fn frame_blank_line_and_a_failed_status() {
    let mut i = input();
    i.status = 2;
    let cfg = PromptConfig {
        frame: true,
        blank_line: true,
        ..PromptConfig::default()
    };
    let t = visible(&render_with(&i, &cfg, 80, Part::Whole));
    assert!(t.starts_with("\n╭─"), "{t:?}");
    assert!(t.ends_with("╰─✘ 2 ❯ "), "{t:?}");
}

#[test]
fn time_in_twelve_hours_and_user_over_ssh() {
    let mut i = input();
    i.ssh = true;
    let cfg = PromptConfig {
        left: vec![PromptItem::User, PromptItem::Time],
        time_24h: false,
        ..PromptConfig::default()
    };
    assert!(visible(&render_with(&i, &cfg, 80, Part::Whole)).starts_with("u@box 2:05 PM"));
    i.ssh = false;
    assert!(visible(&render_with(&i, &cfg, 80, Part::Whole)).starts_with("2:05 PM"));
}

#[test]
fn widths_skip_escapes_and_count_wide_characters_twice() {
    assert_eq!(width("\x01\x1b[1;34m\x02ab\x1b[0m"), 2);
    assert_eq!(width("日本"), 4);
}
