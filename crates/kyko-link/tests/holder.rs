//! The link against a real `kykod`.
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use kyko_link::{Event, Link};
use kyko_proto::SpawnSpec;
use kyko_term::Colors;

struct Holder {
    child: Child,
    socket: PathBuf,
    _dir: tempfile::TempDir,
}

/// Builds `kykod` (a no-op when it is current) and returns the path cargo reports for it, so the
/// test does not guess the target directory.
fn kykod() -> PathBuf {
    let out = Command::new(env!("CARGO"))
        .args(["build", "-p", "kykod", "--message-format=json"])
        .stderr(Stdio::inherit())
        .output()
        .expect("cargo runs");
    assert!(out.status.success(), "could not build kykod");
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .filter(|l| l.contains("\"executable\":\""))
        .filter_map(|l| {
            let rest = l.split("\"executable\":\"").nth(1)?;
            rest.split('"').next().map(PathBuf::from)
        })
        .find(|p| p.file_name().is_some_and(|n| n == "kykod"))
        .expect("cargo reports the kykod executable")
}

impl Holder {
    fn start() -> Holder {
        let dir = tempfile::tempdir().unwrap();
        let socket = dir.path().join("kyko").join("hold.sock");
        let child = Command::new(kykod())
            .arg("--socket")
            .arg(&socket)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("kykod is built (run `cargo build --workspace` first)");
        let end = Instant::now() + Duration::from_secs(5);
        while !Path::new(&socket).exists() {
            assert!(Instant::now() < end, "kykod did not listen");
            std::thread::sleep(Duration::from_millis(10));
        }
        Holder {
            child,
            socket,
            _dir: dir,
        }
    }
}

impl Holder {
    /// A window's link. Retried briefly: the socket file exists from bind(), before kykod
    /// listens (refused), and kykod refuses a second window while a closed one is still live.
    fn link(&self) -> Link {
        let end = Instant::now() + Duration::from_secs(5);
        loop {
            match Link::connect(&self.socket, 100) {
                Ok(l) => return l,
                Err(e) => {
                    assert!(Instant::now() < end, "no link to kykod: {e}");
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
        }
    }
}

impl Drop for Holder {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn spec(pane: u32, shell: &str, args: &[&str]) -> SpawnSpec {
    SpawnSpec {
        pane,
        shell: shell.into(),
        args: args.iter().map(|a| a.to_string()).collect(),
        cwd: String::new(),
        env: vec![("TERM".into(), "xterm-256color".into())],
        cols: 40,
        rows: 6,
        ring_bytes: 0,
    }
}

fn screen(link: &Link, pane: u32) -> String {
    let snap = link.pane(pane).unwrap().emulator().snapshot(&Colors {
        fg: 0xffffff,
        bg: 0,
        cursor: 0xffffff,
        ansi: [0; 16],
    });
    snap.cells
        .chunks(usize::from(snap.cols))
        .map(|row| {
            row.iter()
                .map(|c| c.ch)
                .collect::<String>()
                .trim_end()
                .to_string()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn pump_until(link: &mut Link, what: &str, done: impl Fn(&Link) -> bool) {
    let end = Instant::now() + Duration::from_secs(5);
    while !done(link) {
        assert!(Instant::now() < end, "timed out waiting for {what}");
        link.pump(Duration::from_millis(50)).unwrap();
    }
}

#[test]
fn spawn_type_and_see_the_screen() {
    let h = Holder::start();
    let mut link = h.link();
    link.spawn(spec(1, "/bin/sh", &[])).unwrap();
    link.attach(1).unwrap();
    link.input(1, b"echo kyko-link-$((6*7))\n").unwrap();
    pump_until(&mut link, "the echo", |l| {
        screen(l, 1).contains("kyko-link-42")
    });
}

#[test]
fn a_paste_longer_than_a_frame_arrives_whole() {
    let h = Holder::start();
    let mut link = h.link();
    // Raw mode: no line length limit, no echo of the 3 MB.
    link.spawn(spec(
        1,
        "/bin/sh",
        &["-c", "stty raw -echo; head -c 3000000 | wc -c; sleep 5"],
    ))
    .unwrap();
    link.attach(1).unwrap();
    pump_until(&mut link, "raw mode", |_| true);
    std::thread::sleep(Duration::from_millis(300));
    link.input(1, &vec![b'a'; 3_000_000]).unwrap();
    pump_until(&mut link, "the count", |l| screen(l, 1).contains("3000000"));
}

#[test]
fn a_new_window_finds_the_pane_and_its_screen() {
    let h = Holder::start();
    {
        let mut first = h.link();
        first.spawn(spec(7, "/bin/sh", &[])).unwrap();
        first.attach(7).unwrap();
        first.input(7, b"echo before-restart\n").unwrap();
        pump_until(&mut first, "the echo", |l| {
            screen(l, 7).contains("before-restart")
        });
        first.save_layout(b"layout".to_vec()).unwrap();
    }
    // Reconnect: kykod refuses a second window while the first is live; `link` retries.
    let mut second = h.link();
    assert_eq!(second.pane_ids(), vec![7]);
    assert_eq!(second.layout, b"layout");
    second.attach(7).unwrap();
    pump_until(&mut second, "the replay", |l| {
        screen(l, 7).contains("before-restart")
    });
}

#[test]
fn an_exit_is_reported() {
    let h = Holder::start();
    let mut link = h.link();
    link.spawn(spec(2, "/bin/sh", &["-c", "exit 3"])).unwrap();
    link.attach(2).unwrap();
    let end = Instant::now() + Duration::from_secs(5);
    loop {
        assert!(Instant::now() < end, "no Exited");
        if link
            .pump(Duration::from_millis(50))
            .unwrap()
            .contains(&Event::Exited { pane: 2, status: 3 })
        {
            break;
        }
    }
    assert_eq!(link.pane(2).unwrap().exited, Some(3));
}

#[test]
fn a_dead_socket_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    assert!(Link::connect(&dir.path().join("none.sock"), 10).is_err());
}

#[test]
fn a_waiting_link_wakes_for_the_window_and_for_the_holder() {
    let h = Holder::start();
    let mut link = h.link();
    let (waker, wakeups) = kyko_link::waker().unwrap();
    link.spawn(spec(1, "/bin/sh", &["-c", "sleep 1.5; echo late; sleep 5"]))
        .unwrap();
    link.attach(1).unwrap();
    // The start's own news (the replay, the program's name) is over once a while is quiet.
    while !link.pump(Duration::from_millis(250)).unwrap().is_empty() {}

    // Several wakes before the wait are one early return, and none is left for the next wait.
    for _ in 0..3 {
        waker.wake();
    }
    assert!(link.pump_or_wake(&wakeups).unwrap().is_empty());

    let from = Instant::now();
    let late = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(100));
        waker.wake();
    });
    while from.elapsed() < Duration::from_millis(90) {
        link.pump_or_wake(&wakeups).unwrap();
    }
    // The last waker went with its thread; a link that nobody can wake still sleeps.
    late.join().unwrap();

    let mut rounds = 0;
    while !screen(&link, 1).contains("late") {
        assert!(from.elapsed() < Duration::from_secs(5), "no output");
        link.pump_or_wake(&wakeups).unwrap();
        rounds += 1;
    }
    assert!(rounds < 20, "it slept between news, {rounds} rounds");
}

#[test]
fn a_window_waits_for_the_one_before_it_to_leave() {
    let h = Holder::start();
    let first = Link::connect(&h.socket, 100).unwrap();
    assert!(
        Link::connect_within(&h.socket, 100, Duration::from_millis(50)).is_err(),
        "one window at a time"
    );
    let leaving = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        drop(first);
    });
    assert!(Link::connect_within(&h.socket, 100, Duration::from_secs(5)).is_ok());
    leaving.join().unwrap();
}
