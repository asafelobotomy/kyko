//! An update says what moved: which commit each plugin came from and went to, which files.

use std::path::Path;
use std::process::Command;

use super::list::List;
use super::source::Source;
use super::store::{Change, Store};

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.org"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

#[test]
fn update_reports_the_commits_and_files_and_check_changes_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let up = tmp.path().join("upstream");
    std::fs::create_dir_all(&up).unwrap();
    git(&up, &["init", "-q", "-b", "main"]);
    std::fs::write(up.join("demo.plugin.zsh"), "alias a=b\n").unwrap();
    git(&up, &["add", "."]);
    git(&up, &["commit", "-q", "-m", "one"]);

    let store = Store {
        data: tmp.path().join("data"),
        home: tmp.path().join("home"),
        list_path: tmp.path().join("plugins.toml"),
    };
    let source = "someone/demo";
    let dir = Source::parse(source)
        .unwrap()
        .repo_dir(&store.data)
        .unwrap();
    std::fs::create_dir_all(dir.parent().unwrap()).unwrap();
    let url = format!("file://{}", up.display());
    git(
        tmp.path(),
        &["clone", "-q", "--depth", "1", &url, &dir.to_string_lossy()],
    );
    let mut list = List::default();
    list.add(source).unwrap();
    let first = git(&dir, &["rev-parse", "HEAD"]);

    assert_eq!(
        store.update(&list, true),
        (vec![], vec![]),
        "nothing moved yet"
    );

    std::fs::write(up.join("demo.plugin.zsh"), "alias a=c\n").unwrap();
    std::fs::write(up.join("extra.zsh"), "echo hi\n").unwrap();
    git(&up, &["add", "."]);
    git(&up, &["commit", "-q", "-m", "two"]);
    let second = git(&up, &["rev-parse", "HEAD"]);

    let want = vec![Change {
        name: dir.file_name().unwrap().to_string_lossy().into_owned(),
        from: first.clone(),
        to: second.clone(),
        files: vec!["demo.plugin.zsh".into(), "extra.zsh".into()],
    }];
    let (changes, errors) = store.update(&list, false);
    assert_eq!((&changes, &errors), (&want, &vec![]));
    assert_eq!(
        git(&dir, &["rev-parse", "HEAD"]),
        first,
        "a check switches nothing"
    );
    assert!(!dir.join("extra.zsh").exists());
    let line = changes[0].line();
    assert!(
        line.contains(&first[..7]) && line.contains(&second[..7]),
        "{line}"
    );
    assert!(
        line.ends_with("(2 files: demo.plugin.zsh, extra.zsh)"),
        "{line}"
    );

    assert_eq!(store.update(&list, true), (want, vec![]));
    assert_eq!(git(&dir, &["rev-parse", "HEAD"]), second);
    assert!(dir.join("extra.zsh").exists());
}
