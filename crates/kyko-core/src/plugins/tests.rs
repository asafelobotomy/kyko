use std::path::{Path, PathBuf};
use std::process::Command;

use super::Shell;
use super::emit::{self, fish_ok, sq};
use super::list::List;
use super::render::{self, Plan};
use super::scan::scan;
use super::source::Source;
use super::translate::Parts;

fn git(url: &str, path: Option<&str>) -> Source {
    Source::Git {
        url: url.into(),
        path: path.map(str::to_string),
    }
}

#[test]
fn sources_parse_and_round_trip() {
    let gh = "https://github.com";
    let cases = [
        ("omz:git", Source::Omz("git".into()), "omz-git"),
        ("tool:zoxide", Source::Tool("zoxide".into()), "zoxide"),
        (
            "zsh-users/zsh-autosuggestions",
            git(&format!("{gh}/zsh-users/zsh-autosuggestions"), None),
            "zsh-autosuggestions",
        ),
        (
            "Bash-it/bash-it/aliases/available/general.aliases.bash",
            git(
                &format!("{gh}/Bash-it/bash-it"),
                Some("aliases/available/general.aliases.bash"),
            ),
            "bash-it-general",
        ),
        (
            "https://github.com/jorgebucaran/autopair.fish.git",
            git(&format!("{gh}/jorgebucaran/autopair.fish"), None),
            "autopair.fish",
        ),
        (
            "https://github.com/ohmyzsh/ohmyzsh/tree/master/plugins/git",
            git(&format!("{gh}/ohmyzsh/ohmyzsh"), Some("plugins/git")),
            "ohmyzsh-git",
        ),
        (
            "https://gitlab.com/a/b/-/tree/main/x",
            git("https://gitlab.com/a/b", Some("x")),
            "b-x",
        ),
        (
            "git@codeberg.org:a/b.git",
            git("https://codeberg.org/a/b", None),
            "b",
        ),
        ("~/my/plugin", Source::Local("~/my/plugin".into()), "plugin"),
    ];
    for (text, want, id) in cases {
        let s = Source::parse(text).unwrap_or_else(|e| panic!("{text}: {e}"));
        assert_eq!(s, want, "{text}");
        assert_eq!(s.id(), id, "{text}");
        assert_eq!(
            Source::parse(&s.canonical()).unwrap(),
            s,
            "{text} round trip"
        );
    }
    for bad in [
        "",
        "omz:",
        "omz:../x",
        "a",
        "a/../b",
        "https://x",
        "foo bar/baz",
        "tool:a b",
    ] {
        assert!(Source::parse(bad).is_err(), "{bad:?} should not parse");
    }
}

#[test]
fn a_single_file_brings_its_folder() {
    let s = Source::parse("Bash-it/bash-it/aliases/available/general.aliases.bash").unwrap();
    assert_eq!(s.repo().unwrap().1, ["aliases/available"]);
    assert_eq!(
        Source::parse("omz:git").unwrap().repo().unwrap().1,
        ["plugins/git", "lib"]
    );
}

#[test]
fn the_list_keeps_order_and_finds_by_id() {
    let mut l = List::parse("").unwrap();
    assert!(l.add("omz:git").unwrap());
    assert!(!l.add("omz:git").unwrap());
    assert!(l.add("https://github.com/IlanCosman/tide").unwrap());
    assert_eq!(l.plugins[1].source, "IlanCosman/tide");
    assert!(l.shift("tide", true));
    assert_eq!(l.plugins[0].source, "IlanCosman/tide");
    assert!(!l.shift("tide", true));
    assert!(l.set_enabled("omz-git", false));
    let back = List::parse(&l.to_text()).unwrap();
    assert_eq!(back, l);
    assert!(l.to_text().contains("enabled = false"));
    assert!(back.find("tide").is_some());
    assert!(l.remove("tide") && !l.remove("tide"));
}

const ZSH_PLUGIN: &str = r#"
alias gst='git status'
alias gbgD='LANG=C git branch -vv | awk '"'"'{print $1}'"'"''
(( 1 )) && alias gfa='git fetch --all' || alias gfa='git fetch'
alias -g G='| grep'
alias grt='cd "$(git rev-parse --show-toplevel || echo .)"'
export PLUGIN_HOME="$HOME/x"
bindkey '^G' widget
function hello() {
  echo "hello $1"
}
take() {
  mkdir -p "$1" && cd "$1"
}
extract() {
  setopt localoptions noautopushd
  local pwd=$PWD
  builtin cd -q "$1"
  builtin cd -q "$pwd"
}
function man \
  dman {
  command man "$@"
}
_private() { :; }
precmd() { :; }
"#;

#[test]
fn reads_a_zsh_plugin() {
    let mut p = Parts::default();
    p.read(ZSH_PLUGIN, Shell::Zsh);
    let names: Vec<&str> = p.aliases.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["gst", "gbgD", "gfa", "grt"]);
    assert_eq!(
        p.aliases[1].value,
        "LANG=C git branch -vv | awk '{print $1}'"
    );
    assert_eq!(p.aliases[2].value, "git fetch --all");
    let cmds: Vec<(&str, Option<&str>)> = p
        .commands
        .iter()
        .map(|c| (c.name.as_str(), c.left_out))
        .collect();
    assert_eq!(
        cmds,
        [
            ("hello", None),
            ("take", Some("changes the folder")),
            ("extract", None),
            ("man", None),
            ("dman", None),
        ]
    );
    assert_eq!(p.exports[0].name, "PLUGIN_HOME");
    assert!(p.left_out.contains(&"key bindings"));
    assert!(p.left_out.contains(&"prompt and folder hooks"));
}

#[test]
fn reads_a_fish_plugin() {
    let mut p = Parts::default();
    p.read(
        "alias ll 'ls -l'\nabbr -a gco git checkout\nset -gx EDITOR nvim\nbind \\e. foo\nfunction greet\n  echo hi\nend\nfunction _x --on-event fish_prompt\nend\n",
        Shell::Fish,
    );
    assert_eq!(p.aliases.len(), 2);
    assert_eq!(p.aliases[1].value, "git");
    assert_eq!(p.exports[0].name, "EDITOR");
    assert_eq!(p.commands[0].name, "greet");
    assert_eq!(p.left_out, ["key bindings"]);
    p.read_fish_function("jump", "function jump\n  cd $argv\nend\n");
    assert_eq!(p.commands[1].left_out, Some("changes the folder"));
}

#[test]
fn quoting() {
    assert_eq!(sq("it's"), r"'it'\''s'");
    assert_eq!(emit::fish_sq(r"a'b\c"), r"'a\'b\\c'");
    assert!(fish_ok("git status --short"));
    assert!(fish_ok("ls -A && echo $HOME"));
    for no in [
        "echo $1",
        "a `b`",
        "echo ${X}",
        "[[ -d x ]]",
        "x \\!w",
        "cmd $(fn)",
    ] {
        assert!(!fish_ok(no), "{no}");
    }
    assert!(emit::alias_ok(
        Shell::Fish,
        r#"cd "$(git rev-parse --show-toplevel)""#
    ));
    let mut p = Parts::default();
    p.read("export A=\"$HOME/b\"\nexport B='$lit'\nexport PATH=\"$HOME/bin:$PATH\"\nexport C=\"${X:-y}\"\n", Shell::Bash);
    let fish: Vec<Option<String>> = p
        .exports
        .iter()
        .map(|e| emit::export(Shell::Fish, e))
        .collect();
    assert_eq!(fish[0].as_deref(), Some("set -gx A \"$HOME/b\""));
    assert_eq!(fish[1].as_deref(), Some("set -gx B '$lit'"));
    assert_eq!(
        fish[2].as_deref(),
        Some("set -gx PATH (string split : -- \"$HOME/bin:$PATH\")")
    );
    assert_eq!(fish[3], None);
    assert_eq!(
        emit::export(Shell::Zsh, &p.exports[1]).as_deref(),
        Some("export B='$lit'")
    );
}

fn write(dir: &Path, name: &str, text: &str) {
    let p = dir.join(name);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

#[test]
fn scans_each_layout() {
    let t = tempfile::tempdir().unwrap();
    let z = t.path().join("zp");
    write(&z, "zp.plugin.zsh", "alias a=b\n");
    write(&z, "other.plugin.zsh", "");
    write(&z, "_zp", "#compdef zp\n");
    write(&z, "install.sh", "");
    let l = scan(&z, "zp");
    assert_eq!(l.zsh, [z.join("zp.plugin.zsh")]);
    assert!(l.zsh_fpath && l.bash.is_empty() && l.native() == [Shell::Zsh]);

    let f = t.path().join("fp");
    write(&f, "conf.d/fp.fish", "");
    write(&f, "functions/fp.fish", "");
    write(&f, "completions/fp.fish", "");
    let l = scan(&f, "fp");
    assert!(l.fish_functions && l.fish_completions);
    assert_eq!(l.fish_conf_stems(), ["fp"]);
    assert_eq!(l.native(), [Shell::Fish]);

    let b = t.path().join("b/x.aliases.bash");
    write(t.path(), "b/x.aliases.bash", "");
    assert_eq!(scan(&b, "x").bash, std::slice::from_ref(&b));
    let s = t.path().join("s");
    write(&s, "thing.sh", "");
    assert_eq!(scan(&s, "s").native(), [Shell::Bash]);
}

/// A store with one local zsh plugin, its loaders written.
fn store_with(plugin: &str) -> (tempfile::TempDir, PathBuf, Vec<render::Plugin>) {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("zp");
    write(&dir, "zp.plugin.zsh", plugin);
    let data = t.path().join("data");
    let mut list = List::default();
    list.add(&dir.to_string_lossy()).unwrap();
    let store = super::store::Store {
        data: data.clone(),
        home: t.path().into(),
        list_path: t.path().join("plugins.toml"),
    };
    let plugins = store.write(&list).unwrap();
    (t, data, plugins)
}

#[test]
fn plans_and_loaders() {
    let (_t, data, plugins) = store_with(ZSH_PLUGIN);
    let p = &plugins[0];
    assert!(matches!(p.plan(Shell::Zsh), Plan::Native));
    assert!(matches!(
        p.plan(Shell::Bash),
        Plan::Carry {
            from: Shell::Zsh,
            ..
        }
    ));
    let bash = std::fs::read_to_string(data.join("load.bash")).unwrap();
    assert!(bash.contains("alias gst='git status'"));
    assert!(bash.contains("hello() { zsh -f "));
    assert!(
        !bash.contains("take()"),
        "take changes the folder: left out"
    );
    let fish = std::fs::read_to_string(data.join("load.fish")).unwrap();
    assert!(fish.contains("alias gst 'git status'"));
    assert!(
        fish.contains("function gbgD --description"),
        "awk's $1 is wrapped for fish"
    );
    assert!(data.join("run/zp.zsh").is_file());
    let r = super::report::status(p, Shell::Fish, &|_| true);
    assert_eq!(r["how"], "carried");
    assert!(
        r["text"]
            .as_str()
            .unwrap()
            .contains("take (changes the folder)")
    );
}

fn have(shell: &str) -> bool {
    Command::new(shell)
        .arg("-c")
        .arg("true")
        .output()
        .is_ok_and(|o| o.status.success())
}

/// The loaders in real shells, where they are installed: a zsh plugin's alias and commands in
/// bash and fish, through the runner.
#[test]
fn a_zsh_plugin_runs_in_bash_and_fish() {
    if !have("zsh") {
        eprintln!("zsh is not installed: skipped");
        return;
    }
    let (_t, data, _) = store_with("alias hi='echo hi there'\nshout() { print -r -- ${(U)1}; }\n");
    let load = |s: &str| {
        data.join(format!("load.{s}"))
            .to_string_lossy()
            .into_owned()
    };
    if have("bash") {
        let out = Command::new("bash")
            .args([
                "--norc",
                "-c",
                &format!(". {}\nshout quiet", sq(&load("bash"))),
            ])
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout), "QUIET\n", "{out:?}");
    }
    if have("fish") {
        let out = Command::new("fish")
            .args([
                "--no-config",
                "-c",
                &format!("source {}; hi; shout loud", emit::fish_sq(&load("fish"))),
            ])
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "hi there\nLOUD\n",
            "{out:?}"
        );
    }
}
