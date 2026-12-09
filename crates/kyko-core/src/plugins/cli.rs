//! `kyko plugins …`: the Plugins page's work, from the command line (and for uQ Settings).

use super::source::Source;
use super::store::Store;
use super::{catalog, report};

pub const USAGE: &str = "usage: kyko plugins [list|catalog|add SOURCE…|remove ID|on ID|off ID|up ID|down ID|update [--check]|refresh] [--json]

SOURCE is omz:NAME (oh-my-zsh), owner/repo[/path] (GitHub, as Fisher and zinit name them),
a git address, a folder, or tool:NAME. Plugins load in every shell kyko starts: as written in
their own shell, and carried over (aliases, settings, commands) to the others.
update says which commit each plugin moved from and to and which files differ;
update --check looks without changing anything.";

/// Runs one `kyko plugins` command. Answers the exit status and what to print.
pub fn run(args: &[String], shell: &str) -> (u8, String) {
    let json = args.iter().any(|a| a == "--json");
    let words: Vec<&str> = args
        .iter()
        .map(String::as_str)
        .filter(|a| *a != "--json")
        .collect();
    let Some(store) = Store::from_env() else {
        return fail(json, "no data folder (HOME is not set)".into());
    };
    let (cmd, rest) = words
        .split_first()
        .map_or(("list", &[][..]), |(c, r)| (*c, r));
    let result = match cmd {
        "list" | "refresh" => return list(&store, shell, json),
        "catalog" if !json => return (0, catalog_text()),
        "catalog" => return list(&store, shell, true),
        "add" if !rest.is_empty() => add(&store, rest),
        "remove" | "on" | "off" | "up" | "down" if rest.len() == 1 => change(&store, cmd, rest[0]),
        "update" if rest.is_empty() => update(&store, true),
        "update" if rest == ["--check"] => update(&store, false),
        "help" | "--help" | "-h" => return (0, USAGE.into()),
        _ => return (2, USAGE.into()),
    };
    match result {
        Ok(msg) if json => (
            0,
            serde_json::json!({"ok": true, "message": msg}).to_string(),
        ),
        Ok(msg) => (0, msg),
        Err(e) => fail(json, e),
    }
}

fn fail(json: bool, e: String) -> (u8, String) {
    match json {
        true => (1, serde_json::json!({"ok": false, "error": e}).to_string()),
        false => (1, format!("kyko: {e}")),
    }
}

fn list(store: &Store, shell: &str, json: bool) -> (u8, String) {
    let (list, error) = match store.list() {
        Ok(l) => (l, String::new()),
        Err(e) => (Default::default(), e),
    };
    let plugins = match store.write(&list) {
        Ok(p) => p,
        Err(e) => return fail(json, e),
    };
    let r = report::json(&plugins, shell, &error, &report::on_path);
    if json {
        return (0, r.to_string());
    }
    let mut out = String::new();
    if !error.is_empty() {
        out.push_str(&format!("{error}\n"));
    }
    if plugins.is_empty() {
        out.push_str("No plugins yet. `kyko plugins catalog` lists some; `kyko plugins add omz:git` adds one.\n");
    }
    for p in r["plugins"].as_array().into_iter().flatten() {
        out.push_str(&format!(
            "{}  ({})\n",
            p["id"].as_str().unwrap_or(""),
            p["source"].as_str().unwrap_or("")
        ));
        for s in ["bash", "zsh", "fish"] {
            out.push_str(&format!(
                "    {s:<5} {}\n",
                p["shells"][s]["text"].as_str().unwrap_or("")
            ));
        }
    }
    (0, out)
}

fn catalog_text() -> String {
    let mut out = String::new();
    for i in catalog::all() {
        out.push_str(&format!("{:<48} {:<10} {}\n", i.source, i.world, i.about));
    }
    out
}

fn add(store: &Store, sources: &[&str]) -> Result<String, String> {
    let mut list = store.list()?;
    let mut added = Vec::new();
    for s in sources {
        let src = Source::parse(s)?;
        if let Source::Tool(name) = &src
            && catalog::find(name).is_none()
        {
            return Err(format!("tool:{name} is not in the catalog"));
        }
        store.fetch(&src)?;
        if list.add(s)? {
            added.push(src.id());
        }
    }
    store.save(&list)?;
    store.write(&list)?;
    Ok(match added.is_empty() {
        true => "already added".into(),
        false => format!("added {}; new tabs load it", added.join(", ")),
    })
}

fn change(store: &Store, cmd: &str, id: &str) -> Result<String, String> {
    let mut list = store.list()?;
    let i = list
        .find(id)
        .ok_or_else(|| format!("{id} is not in the list"))?;
    let src = Source::parse(&list.plugins[i].source)?;
    match cmd {
        "remove" => {
            list.remove(id);
            store.forget(&src, &list);
        }
        "on" | "off" => {
            list.set_enabled(id, cmd == "on");
        }
        _ => {
            list.shift(id, cmd == "up");
        }
    }
    store.save(&list)?;
    store.write(&list)?;
    Ok(format!("{id}: done; new tabs see the change"))
}

fn update(store: &Store, apply: bool) -> Result<String, String> {
    let list = store.list()?;
    let (changes, errors) = store.update(&list, apply);
    if apply {
        store.write(&list)?;
    }
    if !errors.is_empty() {
        return Err(errors.join("; "));
    }
    let lines: Vec<String> = changes.iter().map(|c| c.line()).collect();
    Ok(match (apply, lines.is_empty()) {
        (_, true) => "up to date".into(),
        (true, false) => format!(
            "updated {}; new tabs load the new versions",
            lines.join("; ")
        ),
        (false, false) => format!("an update would change {}", lines.join("; ")),
    })
}
