use super::*;

fn c(w: &str) -> Candidate {
    Candidate::new(w)
}

#[test]
fn the_last_word_starts_after_the_last_unescaped_space() {
    assert_eq!(last_word("gi"), (0, true));
    assert_eq!(last_word("git chec"), (4, false));
    assert_eq!(last_word("cat My\\ Do"), (4, false));
    assert_eq!(last_word("echo 'a b"), (5, false));
    assert_eq!(last_word("ls | gr"), (5, true));
    assert_eq!(last_word("cd foo && ma"), (10, true));
    assert_eq!(last_word("  ls"), (2, true));
}

#[test]
fn only_what_every_match_shares_is_drawn() {
    let all = [c("start"), c("status"), c("stop")];
    assert_eq!(shared_rest("sta", &all), None);
    assert_eq!(shared_rest("star", &all).as_deref(), Some("t"));
    assert_eq!(
        shared_rest("s", &[c("stash"), c("stat")]).as_deref(),
        Some("ta")
    );
    assert_eq!(shared_rest("/us", &[c("/usr/")]).as_deref(), Some("r/"));
    assert_eq!(shared_rest("x", &all), None);
    assert_eq!(shared_rest("start", &all), None);
    assert_eq!(shared_rest("é", &[c("éa"), c("éb")]), None);
}

#[test]
fn files_and_folders_are_found_from_the_pane_folder() {
    let dir = std::env::temp_dir().join(format!("kyko-complete-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("Documents/notes")).unwrap();
    std::fs::create_dir_all(dir.join(".config")).unwrap();
    std::fs::write(dir.join("Downloads list.txt"), "").unwrap();
    std::fs::write(dir.join("Documents/notes/todo.md"), "").unwrap();
    let words =
        |w: &str| -> Vec<String> { paths(&dir, &dir, w).into_iter().map(|c| c.word).collect() };
    assert_eq!(words("Doc"), ["Documents/"]);
    assert_eq!(words("Do"), ["Documents/", "Downloads\\ list.txt"]);
    assert_eq!(words("Documents/notes/t"), ["Documents/notes/todo.md"]);
    assert_eq!(words("~/Documents/n"), ["~/Documents/notes/"]);
    assert!(words("").iter().all(|w| !w.starts_with('.')));
    assert_eq!(words(".co"), [".config/"]);
    let abs = format!("{}/Doc", dir.display());
    assert_eq!(words(&abs), [format!("{}/Documents/", dir.display())]);
    assert!(words("nothing/here").is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn programs_on_path_are_listed_once_each() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("kyko-complete-bin-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("a")).unwrap();
    std::fs::create_dir_all(dir.join("b")).unwrap();
    for (d, name, mode) in [
        ("a", "gitk", 0o755),
        ("b", "gitk", 0o755),
        ("b", "git", 0o755),
        ("b", "gizmo", 0o644),
    ] {
        let p = dir.join(d).join(name);
        std::fs::write(&p, "").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(mode)).unwrap();
    }
    let path = format!("{}:{}", dir.join("a").display(), dir.join("b").display());
    let names: Vec<String> = commands(&path, "gi").into_iter().map(|c| c.word).collect();
    assert_eq!(names, ["git", "gitk"]);
    assert!(which(&path, "git").is_some());
    assert!(which(&path, "gizmo").is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn fish_lines_give_words_and_descriptions() {
    let got = parse_fish("checkout\tSwitch branches\n--color\n\n");
    assert_eq!(
        got,
        [
            Candidate {
                word: "checkout".into(),
                about: "Switch branches".into()
            },
            c("--color"),
        ]
    );
}

#[test]
fn fish_completes_subcommands_when_it_is_installed() {
    let path = std::env::var("PATH").unwrap_or_default();
    let Some(fish_bin) = which(&path, "fish") else {
        return;
    };
    let got = fish(
        &fish_bin,
        "git chec",
        Path::new("/"),
        Duration::from_secs(5),
    )
    .unwrap();
    assert!(got.iter().any(|c| c.word == "checkout"), "{got:?}");
}

#[test]
fn words_are_escaped_the_way_a_shell_reads_them() {
    assert_eq!(escape("todo list.md"), "todo\\ list.md");
    assert_eq!(escape("~/a~b"), "~/a\\~b");
    assert_eq!(escape("it's(1)"), "it\\'s\\(1\\)");
    assert_eq!(escape("--color=auto"), "--color=auto");
    let got = parse_fish("notes/todo list.md\n");
    assert_eq!(got[0].word, "notes/todo\\ list.md");
    assert_eq!(
        shared_rest("notes/todo\\ l", &got).as_deref(),
        Some("ist.md")
    );
}
