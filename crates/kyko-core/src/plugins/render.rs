//! The loaders kyko's shell integration sources (`load.bash`, `load.zsh` and `fpath.zsh`,
//! `load.fish`), the runners that let one shell run another shell's plugin commands
//! (`run/<id>.<shell>`), and what the Plugins page shows for each plugin in each shell.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use super::Shell;
use super::catalog::{self, Item};
use super::emit::{self, quote, sq};
use super::list::{Entry, List};
use super::scan::{Layout, scan};
use super::source::Source;
use super::translate::Parts;

const HEADER: &str =
    "# Written by kyko from plugins.toml (Preferences › Plugins); changes here are replaced.\n";

/// One chosen plugin, read from disk.
pub struct Plugin {
    pub id: String,
    pub entry: Entry,
    pub source: Source,
    pub item: Option<&'static Item>,
    /// Its files, when kyko has them (always `None` for a tool).
    pub layout: Option<Layout>,
}

pub fn resolve(list: &List, data: &Path, home: &Path) -> Vec<Plugin> {
    list.plugins
        .iter()
        .filter_map(|e| {
            let source = Source::parse(&e.source).ok()?;
            let id = source.id();
            let layout = source
                .files(data, home)
                .filter(|p| p.exists())
                .map(|p| scan(&p, &id));
            Some(Plugin {
                item: catalog::find(&id),
                id,
                entry: e.clone(),
                source,
                layout,
            })
        })
        .collect()
}

/// How a plugin reaches one shell.
pub enum Plan {
    /// Loaded as it is written.
    Native,
    /// A tool's start-up line.
    Tool,
    /// Carried over from the plugin's own shell.
    Carry {
        from: Shell,
        parts: Parts,
    },
    Nothing,
}

impl Plugin {
    pub fn is_omz(&self) -> bool {
        matches!(self.source, Source::Omz(_))
    }

    fn is_bash_it(&self) -> bool {
        self.source.canonical().starts_with("Bash-it/bash-it/")
    }

    pub fn late(&self) -> bool {
        self.item.is_some_and(|i| i.late)
    }

    pub fn plan(&self, shell: Shell) -> Plan {
        if matches!(self.source, Source::Tool(_)) {
            return match self.item.and_then(|i| i.init(shell)) {
                Some(_) => Plan::Tool,
                None => Plan::Nothing,
            };
        }
        let Some(l) = &self.layout else {
            return Plan::Nothing;
        };
        if l.runs_in(shell) {
            return Plan::Native;
        }
        let order = match shell {
            Shell::Fish => [Shell::Zsh, Shell::Bash],
            Shell::Bash => [Shell::Zsh, Shell::Fish],
            Shell::Zsh => [Shell::Bash, Shell::Fish],
        };
        for from in order {
            if l.runs_in(from) {
                let parts = l.parts(from);
                if parts.aliases.is_empty()
                    && parts.exports.is_empty()
                    && parts.commands.iter().all(|c| c.left_out.is_some())
                {
                    return Plan::Nothing;
                }
                return Plan::Carry { from, parts };
            }
        }
        Plan::Nothing
    }

    /// The runner a wrapper in another shell calls: `<data>/run/<id>.<from>`.
    pub fn runner_path(&self, data: &Path, from: Shell) -> PathBuf {
        data.join("run")
            .join(format!("{}.{}", self.id, from.name()))
    }

    /// The runner's text: load the plugin quietly in its own shell, then run `$1` with the rest.
    pub fn runner(&self, from: Shell, data: &Path) -> String {
        let mut s = format!(
            "{HEADER}# Runs one of {}'s commands for another shell.\n",
            self.id
        );
        let l = self.layout.as_ref().expect("a carried plugin has files");
        match from {
            Shell::Zsh => {
                s.push_str(
                    "autoload -Uz colors 2>/dev/null && colors 2>/dev/null\ncompdef() { :; }\n{\n",
                );
                s.push_str(&self.omz_prelude(data));
                for f in &l.zsh {
                    let _ = writeln!(s, "    . {}", sq(&f.to_string_lossy()));
                }
                s.push_str("} 2>/dev/null\n__kyko_cmd=$1; shift\neval \"$__kyko_cmd\"' \"$@\"'\n");
            }
            Shell::Bash => {
                s.push_str("shopt -s expand_aliases\n");
                if self.is_bash_it() {
                    s.push_str(&self.bash_it_prelude(data));
                }
                s.push_str("{\n");
                for f in &l.bash {
                    let _ = writeln!(s, "    . {}", sq(&f.to_string_lossy()));
                }
                s.push_str("} 2>/dev/null\n__kyko_cmd=$1; shift\neval \"$__kyko_cmd\"' \"$@\"'\n");
            }
            Shell::Fish => {
                s.push_str(&fish_paths(l));
                for f in &l.fish {
                    let _ = writeln!(
                        s,
                        "source {} 2>/dev/null",
                        emit::fish_sq(&f.to_string_lossy())
                    );
                }
                s.push_str("set -l __kyko_cmd $argv[1]\nset -e argv[1]\neval $__kyko_cmd (string escape -- $argv)\n");
            }
        }
        s
    }

    /// oh-my-zsh's helpers its plugins call (git_current_branch, open_command, clipcopy).
    fn omz_prelude(&self, data: &Path) -> String {
        if !self.is_omz() {
            return String::new();
        }
        let repo = self.source.repo_dir(data).unwrap_or_default();
        let r = repo.to_string_lossy();
        let mut s = format!(
            "    (( ${{+ZSH}} )) || typeset -g ZSH={}\n    : ${{ZSH_CACHE_DIR:=${{XDG_CACHE_HOME:-$HOME/.cache}}/kyko/omz}}\n    mkdir -p \"$ZSH_CACHE_DIR/completions\" 2>/dev/null\n",
            sq(&r)
        );
        for lib in ["functions", "git", "clipboard"] {
            let _ = writeln!(s, "    . {}", sq(&format!("{r}/lib/{lib}.zsh")));
        }
        s
    }

    fn bash_it_prelude(&self, data: &Path) -> String {
        let repo = self.source.repo_dir(data).unwrap_or_default();
        format!(
            "BASH_IT=${{BASH_IT:-{}}}\n{}\n",
            sq(&repo.to_string_lossy()),
            emit::BASH_IT_STUBS
        )
    }
}

/// fish's function and completion folders for a Fisher-style plugin, after the user's own.
fn fish_paths(l: &Layout) -> String {
    let mut s = String::new();
    let root = l.root.to_string_lossy();
    for (on, dir, var) in [
        (l.fish_functions, "functions", "fish_function_path"),
        (l.fish_completions, "completions", "fish_complete_path"),
    ] {
        if on {
            let d = emit::fish_sq(&format!("{root}/{dir}"));
            let _ = writeln!(s, "set {var} ${var}[1] {d} ${var}[2..-1]");
        }
    }
    s
}

/// The loader for `shell`, in list order with the late ones last.
pub fn loader(plugins: &[Plugin], shell: Shell, data: &Path) -> String {
    let mut s = String::from(HEADER);
    if shell == Shell::Zsh {
        // Plugins call compdef as they load: start completion first if nothing has.
        s.push_str("(( ${+functions[compdef]} )) || { autoload -Uz compinit && mkdir -p \"${XDG_CACHE_HOME:-$HOME/.cache}/zsh\" && compinit -C -d \"${XDG_CACHE_HOME:-$HOME/.cache}/zsh/zcompdump-kyko-$ZSH_VERSION\" }\n");
    }
    let on: Vec<&Plugin> = plugins
        .iter()
        .filter(|p| p.entry.enabled && !p.late())
        .chain(plugins.iter().filter(|p| p.entry.enabled && p.late()))
        .collect();
    let mut omz_done = false;
    let mut bash_it_done = false;
    let mut recomp = false;
    for p in on {
        let plan = p.plan(shell);
        let _ = writeln!(s, "\n# {} ({})", p.id, p.entry.source);
        match plan {
            Plan::Nothing => s.push_str("# nothing to load in this shell\n"),
            Plan::Tool => {
                let item = p.item.expect("a tool is in the catalog");
                let mut body = String::new();
                for (k, v) in &item.env {
                    let _ = match shell {
                        Shell::Fish => writeln!(body, "    set -gx {k} {}", quote(shell, v)),
                        _ => writeln!(body, "    export {k}={}", sq(v)),
                    };
                }
                let _ = write!(body, "    {}", item.init(shell).unwrap_or(""));
                let program = item.needs.as_deref().unwrap_or("true");
                s.push_str(&emit::if_has(shell, program, &body));
                s.push('\n');
            }
            Plan::Native => {
                let l = p.layout.as_ref().expect("native means files");
                match shell {
                    Shell::Bash => {
                        if p.is_bash_it() && !bash_it_done {
                            s.push_str(&p.bash_it_prelude(data));
                            bash_it_done = true;
                        }
                        for f in &l.bash {
                            let _ = writeln!(s, ". {}", sq(&f.to_string_lossy()));
                        }
                    }
                    Shell::Zsh => {
                        if p.is_omz() && !omz_done {
                            s.push_str("{\n");
                            s.push_str(&p.omz_prelude(data));
                            s.push_str("} 2>/dev/null\n");
                            omz_done = true;
                        }
                        recomp |= l.zsh_fpath;
                        for f in &l.zsh {
                            let _ = writeln!(s, ". {}", sq(&f.to_string_lossy()));
                        }
                    }
                    Shell::Fish => {
                        s.push_str(&fish_paths(l));
                        for f in &l.fish {
                            let _ = writeln!(s, "source {}", emit::fish_sq(&f.to_string_lossy()));
                        }
                        let stems = l.fish_conf_stems();
                        if !stems.is_empty() {
                            let mark = data.join("state").join(format!("{}.installed", p.id));
                            let m = emit::fish_sq(&mark.to_string_lossy());
                            let _ = writeln!(s, "if not test -e {m}");
                            for st in stems {
                                let _ = writeln!(s, "    emit {st}_install");
                            }
                            let _ =
                                writeln!(s, "    mkdir -p (path dirname {m}); and touch {m}\nend");
                        }
                    }
                }
            }
            Plan::Carry { from, parts } => {
                let _ = writeln!(s, "# carried over from {}", from.name());
                for e in &parts.exports {
                    if let Some(line) = emit::export(shell, e) {
                        s.push_str(&line);
                        s.push('\n');
                    }
                }
                let runner = p.runner_path(data, from);
                let runner = runner.to_string_lossy();
                let mut wrapped = String::new();
                for a in parts
                    .aliases
                    .iter()
                    .filter(|a| emit::usable(shell, &a.name))
                {
                    if emit::alias_ok(shell, &a.value) {
                        s.push_str(&emit::alias(shell, a));
                        s.push('\n');
                    } else {
                        wrapped.push_str(&emit::wrapper(shell, &a.name, from, &runner));
                        wrapped.push('\n');
                    }
                }
                for c in parts
                    .commands
                    .iter()
                    .filter(|c| c.left_out.is_none() && emit::usable(shell, &c.name))
                {
                    wrapped.push_str(&emit::wrapper(shell, &c.name, from, &runner));
                    wrapped.push('\n');
                }
                if !wrapped.is_empty() {
                    s.push_str(&emit::if_has(shell, from.name(), wrapped.trim_end()));
                    s.push('\n');
                }
            }
        }
    }
    if shell == Shell::Fish && data.join("share/fish").exists() {
        let share = emit::fish_sq(&data.join("share").to_string_lossy());
        let _ = writeln!(
            s,
            "\n# A fish started from this one (Tide draws its prompt in one) finds the plugins too.\nset -l __kyko_dirs (string split : -- \"$XDG_DATA_DIRS\")\ntest -n \"$__kyko_dirs[1]\"; or set __kyko_dirs /usr/local/share /usr/share\ncontains -- {share} $__kyko_dirs; or set -gx --path XDG_DATA_DIRS {share} $__kyko_dirs"
        );
    }
    if shell == Shell::Zsh && recomp {
        s.push_str("\n# Completions added after compinit ran: read them in.\n(( ${+__kyko_plugins_recomp} )) && autoload -Uz compinit && compinit -C -d \"${XDG_CACHE_HOME:-$HOME/.cache}/zsh/zcompdump-kyko-$ZSH_VERSION\"\n");
    }
    s
}

/// `fpath.zsh`, sourced before compinit: the zsh plugins' folders, where their completion
/// functions are.
pub fn fpath(plugins: &[Plugin]) -> String {
    let mut s = String::from(HEADER);
    s.push_str("(( ${+functions[compdef]} )) && typeset -g __kyko_plugins_recomp=1\n");
    for p in plugins.iter().filter(|p| p.entry.enabled) {
        if let (Plan::Native, Some(l)) = (p.plan(Shell::Zsh), &p.layout) {
            let _ = writeln!(s, "fpath=({} $fpath)", sq(&l.root.to_string_lossy()));
        }
    }
    s
}
