//! The command line being typed: what was typed (for suggestions), cutting from it, select all.

use kyko_term::*;

const A: &str = "\x1b]133;A\x07";
const B: &str = "\x1b]133;B\x07";
const C: &str = "\x1b]133;C\x07";

fn prompt(e: &mut Emulator, typed: &str) {
    e.feed(format!("{A}$ {B}{typed}").as_bytes());
}

#[test]
fn typed_input_is_the_text_before_the_cursor() {
    let mut e = Emulator::new(20, 6, 100);
    prompt(&mut e, "git st");
    let t = e.typed_input().unwrap();
    assert_eq!(t.text, "git st");
    assert_eq!((t.col, t.row), (8, 0));
}

#[test]
fn no_typed_input_when_text_follows_the_cursor() {
    let mut e = Emulator::new(20, 6, 100);
    // A shell that drew its own suggestion after the cursor, or a cursor moved back.
    prompt(&mut e, "git status");
    e.feed(b"\x1b[4D");
    assert_eq!(e.typed_input(), None);
}

#[test]
fn no_typed_input_while_a_command_runs_or_when_empty() {
    let mut e = Emulator::new(20, 6, 100);
    prompt(&mut e, "  ");
    assert_eq!(e.typed_input(), None);
    e.feed(format!("ls\r\n{C}").as_bytes());
    assert_eq!(e.typed_input(), None);
    // No marks at all: nothing is known about a command line.
    let mut plain = Emulator::new(20, 6, 100);
    plain.feed(b"$ ls");
    assert_eq!(plain.typed_input(), None);
}

#[test]
fn typed_input_follows_a_wrapped_line() {
    let mut e = Emulator::new(10, 6, 100);
    prompt(&mut e, "echo abcdefghij");
    let t = e.typed_input().unwrap();
    assert_eq!(t.text, "echo abcdefghij");
    assert_eq!((t.col, t.row), (7, 1));
}

#[test]
fn cut_without_a_selection_takes_the_whole_command_line() {
    let mut e = Emulator::new(20, 6, 100);
    prompt(&mut e, "echo hi");
    e.feed(b"\x1b[3D");
    let (text, keys) = e.cut_input().unwrap();
    assert_eq!(text, "echo hi");
    // To the end (3 rights), then 7 Backspaces.
    let mut want = b"\x1b[C".repeat(3);
    want.extend(b"\x7f".repeat(7));
    assert_eq!(keys, want);
}

#[test]
fn cut_takes_a_selection_inside_the_command_line() {
    let mut e = Emulator::new(20, 6, 100);
    prompt(&mut e, "echo hello there");
    // Select "hello" (columns 7 to 11).
    e.select_start(7, 0, SelectKind::Simple, false);
    e.select_update(11, 0, true);
    let (text, keys) = e.cut_input().unwrap();
    assert_eq!(text, "hello");
    // Cursor at 18: back 6 to after "hello", then 5 Backspaces.
    let mut want = b"\x1b[D".repeat(6);
    want.extend(b"\x7f".repeat(5));
    assert_eq!(keys, want);
}

#[test]
fn cut_refuses_a_selection_outside_the_command_line() {
    let mut e = Emulator::new(20, 6, 100);
    prompt(&mut e, "echo hi");
    // The prompt sign itself.
    e.select_start(0, 0, SelectKind::Simple, false);
    e.select_update(3, 0, true);
    assert_eq!(e.cut_input(), None);
    // Output on screen, not at a prompt.
    let mut out = Emulator::new(20, 6, 100);
    out.feed(b"some output");
    out.select_start(0, 0, SelectKind::Simple, false);
    out.select_update(3, 0, true);
    assert_eq!(out.cut_input(), None);
}

#[test]
fn select_all_takes_history_and_screen() {
    let mut e = Emulator::new(10, 3, 100);
    e.feed(b"one\r\ntwo\r\nthree\r\nfour");
    assert!(!e.has_selection());
    e.select_all();
    assert!(e.has_selection());
    assert_eq!(
        e.selection_text().unwrap().trim_end(),
        "one\ntwo\nthree\nfour"
    );
}
