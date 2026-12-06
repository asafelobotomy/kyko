//! Reading a plugin written for one shell, to carry what can be carried to the others.
//!
//! This is not a shell parser. It reads the shapes plugins are written in: `alias name='value'`,
//! `export NAME=value`, `name() {` … `}` and `function name {` … `}` for bash and zsh, and for
//! fish `alias`, `abbr -a`, `set -gx` and one function per `functions/<name>.fish`. What it does
//! not recognise it leaves alone: the plugin's own shell still loads all of it.

use super::Shell;

/// One alias: the name and the command it stands for, quotes removed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alias {
    pub name: String,
    pub value: String,
}

/// A variable the plugin exports. `parts` keeps which text was single-quoted (taken literally)
/// and which may name other variables (`$HOME`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Export {
    pub name: String,
    pub parts: Vec<(String, bool)>,
}

/// A command the plugin defines, and why it cannot run from another shell when it cannot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    pub name: String,
    pub left_out: Option<&'static str>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Parts {
    pub aliases: Vec<Alias>,
    pub exports: Vec<Export>,
    pub commands: Vec<Command>,
    /// What only its own shell can do, once per kind: "key bindings", "line-editor widgets"...
    pub left_out: Vec<&'static str>,
}

impl Parts {
    fn leave(&mut self, why: &'static str) {
        if !self.left_out.contains(&why) {
            self.left_out.push(why);
        }
    }

    fn alias(&mut self, name: String, value: String) {
        if name_ok(&name) && !self.aliases.iter().any(|a| a.name == name) {
            self.aliases.push(Alias { name, value });
        }
    }

    fn command(&mut self, name: &str, body: &str, from: Shell) {
        if !name_ok(name) || name.starts_with('_') || self.commands.iter().any(|c| c.name == name) {
            return;
        }
        if HOOKS.contains(&name) {
            self.leave("prompt and folder hooks");
            return;
        }
        let left_out = changes_shell(body, from);
        self.commands.push(Command {
            name: name.to_string(),
            left_out,
        });
    }

    /// Adds what `text`, one file written for `from`, defines.
    pub fn read(&mut self, text: &str, from: Shell) {
        match from {
            Shell::Fish => read_fish(self, text),
            _ => read_sh(self, text, from),
        }
    }

    /// Adds `functions/<name>.fish`: fish loads it when `name` is first run.
    pub fn read_fish_function(&mut self, name: &str, text: &str) {
        self.command(name, text, Shell::Fish);
    }

    pub fn is_empty(&self) -> bool {
        self.aliases.is_empty() && self.exports.is_empty() && self.commands.is_empty()
    }
}

/// Names a shell function or alias can safely have in all three shells.
pub fn name_ok(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_.+-!@:".contains(c))
}

const HOOKS: &[&str] = &[
    "precmd",
    "preexec",
    "chpwd",
    "periodic",
    "zshaddhistory",
    "zshexit",
    "fish_prompt",
    "fish_right_prompt",
    "fish_greeting",
    "fish_title",
    "fish_mode_prompt",
    "command_not_found_handle",
    "command_not_found_handler",
];

fn has_word(body: &str, word: &str) -> bool {
    body.match_indices(word).any(|(i, _)| {
        let before = body[..i].chars().next_back();
        let after = body[i + word.len()..].chars().next();
        let edge = |c: Option<char>| c.is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_'));
        edge(before) && edge(after)
    })
}

/// Why a function cannot do its work from a shell of its own (it would change that shell, not
/// the user's), or `None` when it can.
fn changes_shell(body: &str, from: Shell) -> Option<&'static str> {
    let any = |words: &[&str]| words.iter().any(|w| has_word(body, w));
    if any(&[
        "zle",
        "bindkey",
        "BUFFER",
        "LBUFFER",
        "RBUFFER",
        "READLINE_LINE",
        "commandline",
    ]) || (from == Shell::Fish && any(&["bind"]))
    {
        return Some("edits the command line");
    }
    // A function that goes somewhere and comes back (extract) works anywhere; one that ends
    // somewhere else (take, gccd) only means something in the user's own shell.
    let last_move = body
        .lines()
        .rfind(|l| ["cd", "pushd", "popd"].iter().any(|w| has_word(l, w)) && !l.contains("(cd "));
    if let Some(l) = last_move
        && !(l.contains("pwd") || l.contains("PWD") || l.contains("cd -q -") || has_word(l, "popd"))
    {
        return Some("changes the folder");
    }
    let local = body.contains("localoptions") || body.contains("local_options");
    let sets = match from {
        Shell::Fish => any(&[
            "set -g",
            "set -U",
            "set -gx",
            "set --global",
            "set --universal",
        ]),
        _ => {
            any(&["export", "shopt"])
                || (!local && any(&["setopt", "unsetopt"]))
                || body.contains("typeset -g")
        }
    };
    sets.then_some("changes the shell's settings")
}

/// Joins lines that end with a backslash.
fn logical_lines(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for line in text.lines() {
        if let Some(head) = line.strip_suffix('\\') {
            cur.push_str(head);
            cur.push(' ');
        } else {
            cur.push_str(line);
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// One shell word from the start of `s`: its pieces (text, single-quoted?) and what follows.
/// `None` when a quote does not close on this line.
pub fn word(s: &str) -> Option<(Vec<(String, bool)>, &str)> {
    let mut parts: Vec<(String, bool)> = Vec::new();
    let push = |t: &str, lit: bool, parts: &mut Vec<(String, bool)>| match parts.last_mut() {
        Some((last, l)) if *l == lit => last.push_str(t),
        _ => parts.push((t.to_string(), lit)),
    };
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b' ' | b'\t' | b';' | b'&' | b'|' => break,
            b'\'' => {
                let end = s[i + 1..].find('\'')? + i + 1;
                push(&s[i + 1..end], true, &mut parts);
                i = end + 1;
            }
            b'"' => {
                let mut j = i + 1;
                let mut t = String::new();
                loop {
                    let c = *b.get(j)?;
                    if c == b'"' {
                        break;
                    }
                    if c == b'\\' && matches!(b.get(j + 1), Some(b'"' | b'\\' | b'$' | b'`')) {
                        t.push(b[j + 1] as char);
                        j += 2;
                        continue;
                    }
                    let ch = s[j..].chars().next()?;
                    t.push(ch);
                    j += ch.len_utf8();
                }
                push(&t, false, &mut parts);
                i = j + 1;
            }
            b'\\' if i + 1 < b.len() => {
                let ch = s[i + 1..].chars().next()?;
                push(&ch.to_string(), true, &mut parts);
                i += 1 + ch.len_utf8();
            }
            _ => {
                let ch = s[i..].chars().next()?;
                push(&ch.to_string(), false, &mut parts);
                i += ch.len_utf8();
            }
        }
    }
    Some((parts, &s[i..]))
}

fn joined(parts: &[(String, bool)]) -> String {
    parts.iter().map(|(t, _)| t.as_str()).collect()
}

/// `name() {`, `name () {`, `function name {`, `function a b {`: the names, if the line opens a
/// function.
fn opens_function(line: &str) -> Option<Vec<String>> {
    let t = line.trim_start();
    if let Some(rest) = t.strip_prefix("function ") {
        let head = rest.split('{').next()?.trim();
        let names: Vec<String> = head
            .split_whitespace()
            .map(|n| n.trim_end_matches("()").to_string())
            .filter(|n| !n.is_empty() && n != "()")
            .collect();
        return (!names.is_empty() && rest.contains('{')).then_some(names);
    }
    let (name, rest) = t.split_once('(')?;
    let name = name.trim();
    let rest = rest.trim_start().strip_prefix(')')?.trim_start();
    (name_ok(name) && rest.starts_with('{')).then(|| vec![name.to_string()])
}

fn read_sh(p: &mut Parts, text: &str, from: Shell) {
    let lines = logical_lines(text);
    let mut i = 0;
    while i < lines.len() {
        let line = &lines[i];
        i += 1;
        let t = line.trim_start();
        if t.starts_with('#') {
            continue;
        }
        if let Some(names) = opens_function(line) {
            // The body ends at the first `}` alone at the start of a line (or on the same line).
            let mut body = String::from(line.as_str());
            let indent = line.len() - t.len();
            if !t.trim_end().ends_with('}') {
                while i < lines.len() {
                    let l = &lines[i];
                    i += 1;
                    body.push('\n');
                    body.push_str(l);
                    let lt = l.trim_start();
                    if lt.starts_with('}') && l.len() - lt.len() <= indent {
                        break;
                    }
                }
            }
            for n in names {
                p.command(&n, &body, from);
            }
            continue;
        }
        if has_word(t, "bindkey") || t.starts_with("bind ") {
            p.leave("key bindings");
        }
        if has_word(t, "zle") {
            p.leave("line-editor widgets");
        }
        if t.starts_with("compdef ") || t.starts_with("complete ") {
            p.leave("completions");
        }
        for (at, _) in line.match_indices("alias ") {
            if at > 0 && !matches!(line.as_bytes()[at - 1], b' ' | b'\t' | b';' | b'&' | b'|') {
                continue;
            }
            let rest = line[at + 6..].trim_start();
            if rest.starts_with('-') {
                continue; // global (-g) and suffix (-s) aliases are zsh's alone
            }
            let Some((name, value)) = rest.split_once('=') else {
                continue;
            };
            if let Some((parts, _)) = word(value) {
                p.alias(name.to_string(), joined(&parts));
            }
        }
        if let Some(rest) = t.strip_prefix("export ")
            && let Some((name, value)) = rest.split_once('=')
            && name_ok(name)
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            && let Some((parts, _)) = word(value)
            && !p.exports.iter().any(|e| e.name == name)
        {
            p.exports.push(Export {
                name: name.to_string(),
                parts,
            });
        }
    }
}

fn read_fish(p: &mut Parts, text: &str) {
    let mut depth = 0usize;
    for line in logical_lines(text) {
        let t = line.trim();
        if t.starts_with('#') {
            continue;
        }
        let first = t.split_whitespace().next().unwrap_or("");
        if first == "function" {
            if let Some(name) = t.split_whitespace().nth(1) {
                // A function in a conf.d file is still one of the plugin's commands.
                if depth == 0 && !t.contains("--on-") {
                    p.command(name, "", Shell::Fish);
                }
            }
            depth += 1;
            continue;
        }
        if matches!(first, "if" | "for" | "while" | "switch" | "begin") {
            depth += 1;
        }
        if first == "end" {
            depth = depth.saturating_sub(1);
        }
        if first == "bind" {
            p.leave("key bindings");
        }
        if first == "complete" {
            p.leave("completions");
        }
        if depth > 0 {
            continue;
        }
        let rest = t[first.len()..].trim_start();
        match first {
            "alias" => {
                let (name, value) = match rest.split_once(['=', ' ']) {
                    Some(nv) => nv,
                    None => continue,
                };
                if let Some((parts, _)) = word(value.trim_start()) {
                    p.alias(name.to_string(), joined(&parts));
                }
            }
            "abbr" => {
                let words: Vec<&str> = rest.split_whitespace().collect();
                let args: Vec<&&str> = words.iter().filter(|w| !w.starts_with('-')).collect();
                if words.iter().any(|w| matches!(*w, "-a" | "--add")) && args.len() >= 2 {
                    let at = rest.find(args[1]).unwrap_or(0);
                    if let Some((parts, _)) = word(&rest[at..]) {
                        p.alias(args[0].to_string(), joined(&parts));
                    }
                }
            }
            "set" => {
                let words: Vec<&str> = rest.split_whitespace().collect();
                if words.len() >= 3 && matches!(words[0], "-gx" | "-xg" | "-Ux" | "-xU") {
                    let at = rest.find(words[2]).unwrap_or(0);
                    if let Some((parts, _)) = word(&rest[at..])
                        && !p.exports.iter().any(|e| e.name == words[1])
                    {
                        p.exports.push(Export {
                            name: words[1].to_string(),
                            parts,
                        });
                    }
                }
            }
            _ => {}
        }
    }
}
