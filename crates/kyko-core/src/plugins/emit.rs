//! Writing what a plugin defines in another shell's words: aliases, variables, and wrappers
//! that run a command in the plugin's own shell.

use super::Shell;
use super::translate::{Alias, Export};

/// `'text'` for bash and zsh.
pub fn sq(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// `'text'` for fish, where a backslash and a quote are escaped inside single quotes.
pub fn fish_sq(s: &str) -> String {
    format!("'{}'", s.replace('\\', r"\\").replace('\'', r"\'"))
}

pub fn quote(shell: Shell, s: &str) -> String {
    match shell {
        Shell::Fish => fish_sq(s),
        _ => sq(s),
    }
}

/// Whether bash and zsh read `cmd` the same way, and it calls nothing only the plugin's own
/// shell has (`$(git_current_branch)` names a function of oh-my-zsh's).
fn sh_ok(cmd: &str) -> bool {
    !["$(", "`", "${(", "noglob ", "=(", "${!", "<(", ">("]
        .iter()
        .any(|p| cmd.contains(p))
}

/// Whether fish reads `cmd` as bash and zsh would.
pub fn fish_ok(cmd: &str) -> bool {
    let b = cmd.as_bytes();
    let odd_dollar = b.iter().enumerate().any(|(i, c)| {
        *c == b'$'
            && b.get(i + 1)
                .is_none_or(|n| !(n.is_ascii_alphabetic() || *n == b'_'))
    });
    sh_ok(cmd) && !odd_dollar && !["[[", "((", "\\", "{", "}"].iter().any(|p| cmd.contains(p))
}

/// Whether `alias` can be an alias in `shell`, or needs a wrapper.
pub fn alias_ok(shell: Shell, value: &str) -> bool {
    // A wrapper cannot change the user's folder: `cd "$(git rev-parse …)"` stays an alias, and
    // fish (3.4 and later) reads `$(…)` too.
    if value.starts_with("cd ") {
        return !value.contains('`') && !value.contains("${");
    }
    match shell {
        Shell::Fish => fish_ok(value),
        _ => sh_ok(value),
    }
}

/// Words fish keeps for itself: no function may have these names.
const FISH_RESERVED: &[&str] = &[
    "_", "and", "argparse", "begin", "break", "builtin", "case", "command", "continue", "else",
    "end", "eval", "exec", "for", "function", "if", "not", "or", "read", "return", "set", "status",
    "string", "switch", "test", "time", "while", "[", "!",
];

/// Whether `name` can be an alias or a function in `shell`.
pub fn usable(shell: Shell, name: &str) -> bool {
    shell != Shell::Fish || !FISH_RESERVED.contains(&name)
}

pub fn alias(shell: Shell, a: &Alias) -> String {
    match shell {
        Shell::Fish => format!("alias {} {}", a.name, fish_sq(&a.value)),
        _ => format!("alias {}={}", a.name, sq(&a.value)),
    }
}

/// `export NAME=…` / `set -gx NAME …`; `None` when the value runs a command.
pub fn export(shell: Shell, e: &Export) -> Option<String> {
    if e.parts
        .iter()
        .any(|(t, lit)| !lit && (t.contains("$(") || t.contains('`')))
    {
        return None;
    }
    let mut v = String::new();
    for (t, lit) in &e.parts {
        match (shell, lit) {
            (Shell::Fish, true) => v.push_str(&fish_sq(t)),
            (Shell::Fish, false) => {
                if !plain_braces(t) {
                    return None;
                }
                let t = t.replace("${", "{$");
                v.push('"');
                v.push_str(&t.replace('\\', r"\\").replace('"', "\\\""));
                v.push('"');
            }
            (_, true) => v.push_str(&sq(t)),
            (_, false) => {
                v.push('"');
                v.push_str(&t.replace('\\', r"\\").replace('"', "\\\""));
                v.push('"');
            }
        }
    }
    if v.is_empty() {
        v = "''".into();
    }
    Some(match shell {
        Shell::Fish if e.name.ends_with("PATH") => {
            format!("set -gx {} (string split : -- {v})", e.name)
        }
        Shell::Fish => format!("set -gx {} {v}", e.name),
        _ => format!("export {}={v}", e.name),
    })
}

/// Whether every `${…}` in `t` is a plain `${NAME}`, which fish writes `{$NAME}`.
fn plain_braces(t: &str) -> bool {
    t.split("${").skip(1).all(|rest| {
        rest.split_once('}').is_some_and(|(name, _)| {
            !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
    })
}

/// How a runner for a plugin written for `from` is started.
pub fn interpreter(from: Shell) -> &'static str {
    match from {
        Shell::Zsh => "zsh -f",
        Shell::Bash => "bash --norc --noprofile",
        Shell::Fish => "fish --no-config",
    }
}

/// A command in `shell` that runs `name` through the runner of a plugin written for `from`.
pub fn wrapper(shell: Shell, name: &str, from: Shell, runner: &str) -> String {
    let run = format!("{} {}", interpreter(from), quote(shell, runner));
    match shell {
        Shell::Fish => format!(
            "function {name} --description {}\n    {run} {name} $argv\nend",
            fish_sq(&format!("{name}, run in {}", from.name()))
        ),
        _ => format!("{name}() {{ {run} {} \"$@\"; }}", sq(name)),
    }
}

/// `if <shell> is installed` … `end`, around the wrappers that need it.
pub fn if_has(shell: Shell, program: &str, body: &str) -> String {
    match shell {
        Shell::Fish => format!("if type -q {program}\n{body}\nend"),
        _ => format!("if command -v {program} >/dev/null; then\n{body}\nfi"),
    }
}

/// The bash-it helpers its files call (`cite`, `about-plugin`, `_command_exists`…), as no-ops or
/// simple checks, where bash-it itself is not loaded.
pub const BASH_IT_STUBS: &str = r#"for __kyko_f in cite about about-plugin about-alias about-completion param example group url _bash-it-plugin-self-disable; do
    declare -F "$__kyko_f" >/dev/null || eval "$__kyko_f() { :; }"
done
unset __kyko_f
declare -F _command_exists >/dev/null || _command_exists() { type -P "$1" >/dev/null; }
declare -F _binary_exists >/dev/null || _binary_exists() { type -P "$1" >/dev/null; }"#;
