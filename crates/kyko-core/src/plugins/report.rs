//! What the Plugins page and `kyko plugins list --json` show: each chosen plugin in each shell,
//! and the catalog.

use serde_json::{Value, json};

use super::Shell;
use super::catalog;
use super::render::{Plan, Plugin};
use super::source::Source;

/// Whether `program` is on `PATH`.
pub fn on_path(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| {
        std::env::split_paths(&p).any(|d| {
            let f = d.join(program);
            f.is_file()
        })
    })
}

fn plural(n: usize, one: &str) -> String {
    match n {
        1 => format!("1 {one}"),
        _ => format!("{n} {one}s"),
    }
}

/// `{how, text}` for one plugin in one shell. `how` is one of `as-is`, `tool`, `carried`,
/// `instead`, `none`, `missing`, `off`.
pub fn status(p: &Plugin, shell: Shell, has: &dyn Fn(&str) -> bool) -> Value {
    let s = |how: &str, text: String| json!({"how": how, "text": text});
    if !p.entry.enabled {
        return s("off", "Turned off".into());
    }
    let instead = p.item.and_then(|i| i.instead(shell));
    match p.plan(shell) {
        Plan::Native => s("as-is", "Runs as written".into()),
        Plan::Tool => {
            let item = p.item.expect("a tool is in the catalog");
            let program = item.needs.as_deref().unwrap_or("");
            if program.is_empty() || has(program) {
                s("tool", format!("Starts {}", item.name))
            } else {
                let pkg = item.package.as_deref().unwrap_or(program);
                s("missing", format!("Install the {pkg} package to use it"))
            }
        }
        Plan::Carry { from, parts } => {
            let (cmds, out): (Vec<_>, Vec<_>) =
                parts.commands.iter().partition(|c| c.left_out.is_none());
            let wrapped = cmds.len()
                + parts
                    .aliases
                    .iter()
                    .filter(|a| !super::emit::alias_ok(shell, &a.value))
                    .count();
            let mut bits = Vec::new();
            if !parts.aliases.is_empty() {
                bits.push(plural(parts.aliases.len(), "alias").replace("aliass", "aliases"));
            }
            if !parts.exports.is_empty() {
                bits.push(plural(parts.exports.len(), "setting"));
            }
            if !cmds.is_empty() {
                bits.push(plural(cmds.len(), "command"));
            }
            let mut text = format!("Carried over from {}: {}", from.name(), bits.join(", "));
            let mut left: Vec<String> = parts.left_out.iter().map(|s| s.to_string()).collect();
            let mut why: Vec<&str> = out.iter().filter_map(|c| c.left_out).collect();
            why.dedup();
            for w in why {
                let names: Vec<&str> = out
                    .iter()
                    .filter(|c| c.left_out == Some(w))
                    .map(|c| c.name.as_str())
                    .collect();
                left.push(format!("{} ({w})", names.join(", ")));
            }
            if !left.is_empty() {
                text.push_str(&format!(". Left out: {}", left.join("; ")));
            }
            if let Some(i) = instead {
                text.push_str(&format!(". For the rest: {i}"));
            }
            if wrapped > 0 && !has(from.name()) {
                text.push_str(&format!(". Its commands need {} installed", from.name()));
            }
            s("carried", text)
        }
        Plan::Nothing => {
            if p.layout.is_none() && !matches!(p.source, Source::Tool(_)) {
                s("missing", "Not downloaded yet: press Update".into())
            } else if let Some(i) = instead {
                s("instead", format!("Use instead: {i}"))
            } else {
                let own = p
                    .layout
                    .as_ref()
                    .map(|l| {
                        l.native()
                            .iter()
                            .map(|s| s.name())
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .unwrap_or_default();
                let why = match own.is_empty() {
                    true => "kyko found no shell files in it".to_string(),
                    false => format!("it only works inside {own}"),
                };
                s("none", format!("Not in {}: {why}", shell.name()))
            }
        }
    }
}

fn plugin_json(p: &Plugin, has: &dyn Fn(&str) -> bool) -> Value {
    let item = p.item;
    let shells: serde_json::Map<String, Value> = Shell::ALL
        .iter()
        .map(|s| (s.name().to_string(), status(p, *s, has)))
        .collect();
    json!({
        "id": p.id,
        "source": p.entry.source,
        "name": item.map_or(p.id.clone(), |i| i.name.clone()),
        "world": item.map_or_else(|| world(p), |i| i.world.clone()),
        "about": item.map_or(String::new(), |i| i.about.clone()),
        "enabled": p.entry.enabled,
        "shells": shells,
    })
}

/// Where a plugin outside the catalog comes from, by what its files are.
fn world(p: &Plugin) -> String {
    if p.is_omz() {
        return "oh-my-zsh".into();
    }
    p.layout
        .as_ref()
        .and_then(|l| l.native().first().map(|s| s.name().to_string()))
        .unwrap_or_else(|| "unknown".into())
}

/// The page's whole state. `shell` is the user's own shell, which the page shows first.
pub fn json(plugins: &[Plugin], shell: &str, error: &str, has: &dyn Fn(&str) -> bool) -> Value {
    let chosen: Vec<&str> = plugins.iter().map(|p| p.id.as_str()).collect();
    let catalog: Vec<Value> = catalog::all()
        .iter()
        .filter_map(|i| {
            let id = Source::parse(&i.source).ok()?.id();
            Some(json!({
                "id": id,
                "source": i.source,
                "name": i.name,
                "world": i.world,
                "about": i.about,
                "added": chosen.contains(&id.as_str()),
                "installed": i.needs.as_deref().is_none_or(has),
                "package": i.package,
            }))
        })
        .collect();
    json!({
        "shell": crate::integration::shell_name(shell),
        "error": error,
        "plugins": plugins.iter().map(|p| plugin_json(p, has)).collect::<Vec<_>>(),
        "catalog": catalog,
    })
}
