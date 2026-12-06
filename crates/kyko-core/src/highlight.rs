//! Colours for the command line being typed, the way fish colours it, for any shell: the
//! command green when it can run and red when nothing has that name, options, quoted text,
//! and paths that exist underlined. kyko only colours text the shell left in its plain colour,
//! so a shell that colours its own line (fish, zsh-syntax-highlighting) keeps its colours.

/// What a piece of the command line is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The command, and something runs by that name.
    Command,
    /// The command, and nothing has that name.
    Unknown,
    /// An option: `-x`, `--long`.
    Option,
    /// Quoted text.
    Quoted,
    /// An argument naming a file or folder that exists.
    Path,
    /// `|`, `;`, `&&`, `>` and the like.
    Operator,
}

/// A piece of the command line: byte range in the line and what it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub kind: Kind,
}

/// Words that run in every shell without being a program: builtins and keywords.
const BUILTINS: &[&str] = &[
    ".",
    ":",
    "[",
    "[[",
    "alias",
    "bg",
    "bind",
    "break",
    "builtin",
    "case",
    "cd",
    "command",
    "complete",
    "continue",
    "declare",
    "dirs",
    "disown",
    "do",
    "done",
    "echo",
    "elif",
    "else",
    "end",
    "esac",
    "eval",
    "exec",
    "exit",
    "export",
    "false",
    "fc",
    "fg",
    "fi",
    "for",
    "function",
    "functions",
    "getopts",
    "hash",
    "help",
    "history",
    "if",
    "jobs",
    "kill",
    "let",
    "local",
    "logout",
    "noglob",
    "popd",
    "printf",
    "pushd",
    "pwd",
    "read",
    "readonly",
    "return",
    "set",
    "setopt",
    "shift",
    "source",
    "test",
    "then",
    "time",
    "trap",
    "true",
    "type",
    "typeset",
    "ulimit",
    "umask",
    "unalias",
    "unset",
    "unsetopt",
    "until",
    "wait",
    "where",
    "which",
    "while",
    "abbr",
    "and",
    "or",
    "not",
    "begin",
    "contains",
    "emit",
    "funced",
    "funcsave",
    "status",
    "string",
    "math",
    "argparse",
];

/// True for a shell builtin or keyword.
pub fn is_builtin(word: &str) -> bool {
    BUILTINS.contains(&word)
}

/// Splits `line` and says what each piece is. `known` says whether a command name runs (a
/// program on `PATH`, a builtin, or a name the user ran before, which covers aliases);
/// `exists` whether an argument names a file or folder.
pub fn spans(line: &str, known: impl Fn(&str) -> bool, exists: impl Fn(&str) -> bool) -> Vec<Span> {
    let mut out = Vec::new();
    let mut command_next = true;
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if c == b' ' || c == b'\t' {
            i += 1;
            continue;
        }
        if matches!(c, b'|' | b';' | b'&' | b'>' | b'<' | b'(' | b')') {
            let start = i;
            while i < bytes.len() && matches!(bytes[i], b'|' | b';' | b'&' | b'>' | b'<') {
                i += 1;
            }
            if i == start {
                i += 1;
            }
            let op = &line[start..i];
            // After a redirection comes a file name, after anything else a new command.
            command_next = !op.starts_with(['>', '<']);
            out.push(Span {
                start,
                end: i,
                kind: Kind::Operator,
            });
            continue;
        }
        let start = i;
        let mut quote: Option<u8> = None;
        let mut quoted = false;
        while i < bytes.len() {
            let b = bytes[i];
            match quote {
                Some(q) if b == q => quote = None,
                Some(_) => {}
                None if b == b'\\' => i += 1,
                None if b == b'\'' || b == b'"' => {
                    quote = Some(b);
                    quoted = true;
                }
                None if matches!(b, b' ' | b'\t' | b'|' | b';' | b'&' | b'>' | b'<' | b')') => {
                    break;
                }
                None => {}
            }
            i += 1;
        }
        let end = i.min(bytes.len());
        let word = &line[start..end];
        let kind = if command_next && word.contains('=') && !word.starts_with('=') && !quoted {
            // `NAME=value cmd`: an assignment, the command is still to come.
            None
        } else if command_next {
            command_next = false;
            Some(if known(&unescape(word)) {
                Kind::Command
            } else {
                Kind::Unknown
            })
        } else if quoted {
            Some(Kind::Quoted)
        } else if word.starts_with('-') {
            Some(Kind::Option)
        } else if exists(&unescape(word)) {
            Some(Kind::Path)
        } else {
            None
        };
        if let Some(kind) = kind {
            out.push(Span { start, end, kind });
        }
    }
    out
}

/// `word` with its backslash escapes taken out.
pub fn unescape(word: &str) -> String {
    let mut out = String::with_capacity(word.len());
    let mut chars = word.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(n) = chars.next() {
                out.push(n);
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(line: &str) -> Vec<(&str, Kind)> {
        let known = |w: &str| matches!(w, "ls" | "git" | "cd" | "ll") || is_builtin(w);
        let exists = |w: &str| matches!(w, "Documents" | "/etc" | "My Files");
        spans(line, known, exists)
            .into_iter()
            .map(|s| (&line[s.start..s.end], s.kind))
            .collect()
    }

    #[test]
    fn commands_options_paths_and_operators_are_told_apart() {
        use Kind::*;
        assert_eq!(
            kinds("ls -la Documents"),
            [("ls", Command), ("-la", Option), ("Documents", Path)]
        );
        assert_eq!(kinds("gti status"), [("gti", Unknown)]);
        assert_eq!(
            kinds("ls | grpe x"),
            [("ls", Command), ("|", Operator), ("grpe", Unknown)]
        );
        assert_eq!(
            kinds("cd /etc && ll"),
            [
                ("cd", Command),
                ("/etc", Path),
                ("&&", Operator),
                ("ll", Command)
            ]
        );
        assert_eq!(
            kinds("echo 'a b' \"c\""),
            [("echo", Command), ("'a b'", Quoted), ("\"c\"", Quoted)]
        );
        assert_eq!(
            kinds("ls My\\ Files"),
            [("ls", Command), ("My\\ Files", Path)]
        );
        assert_eq!(kinds("LANG=C ls"), [("ls", Command)]);
        assert_eq!(
            kinds("ls > Documents"),
            [("ls", Command), (">", Operator), ("Documents", Path)]
        );
        assert_eq!(kinds("git ch"), [("git", Command)]);
    }

    #[test]
    fn escapes_come_out() {
        assert_eq!(unescape("My\\ Files"), "My Files");
        assert_eq!(unescape("a\\\\b"), "a\\b");
    }
}
