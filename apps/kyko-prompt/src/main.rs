use std::process::ExitCode;

use kyko_core::config::{PromptItem, PromptUse};
use kyko_prompt::{Input, Part, Shell, facts, git_status, render_with, wizard};

const USAGE: &str = "usage: kyko-prompt render --shell bash|zsh|fish [--status N] [--duration MS] \
[--jobs N] [--columns N] [--part whole|right]
       kyko-prompt use          when kyko draws the prompt: auto, always or off
       kyko-prompt configure    pick how the prompt looks, by answering a few questions";

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("--version" | "-V") => {
            println!("kyko-prompt {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Some("use") => {
            println!(
                "{}",
                match kyko_prompt::load_config().use_ {
                    PromptUse::Auto => "auto",
                    PromptUse::Always => "always",
                    PromptUse::Off => "off",
                }
            );
            ExitCode::SUCCESS
        }
        Some("configure") => wizard::run(),
        Some("render") => render(args),
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn render(mut args: impl Iterator<Item = String>) -> ExitCode {
    let (mut shell, mut status, mut duration_ms, mut jobs) = (None, 0i32, 0u64, 0u32);
    let (mut columns, mut part) = (80u16, Part::Whole);
    while let Some(flag) = args.next() {
        let value = args.next();
        let v = value.as_deref();
        match flag.as_str() {
            "--shell" => shell = v.and_then(Shell::parse),
            "--status" => status = v.and_then(|v| v.parse().ok()).unwrap_or(0),
            "--duration" => duration_ms = v.and_then(|v| v.parse().ok()).unwrap_or(0),
            "--jobs" => jobs = v.and_then(|v| v.parse().ok()).unwrap_or(0),
            "--columns" => columns = v.and_then(|v| v.parse().ok()).unwrap_or(80),
            "--part" => {
                part = if v == Some("right") {
                    Part::Right
                } else {
                    Part::Whole
                }
            }
            _ => {
                eprintln!("kyko-prompt: unknown option {flag}\n{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    let Some(shell) = shell else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let columns = facts::tty_columns().unwrap_or(columns);
    let cfg = kyko_prompt::load_config();
    let wants =
        |item| (part == Part::Whole && cfg.left.contains(&item)) || cfg.right.contains(&item);
    let cwd = std::env::current_dir().unwrap_or_default();
    let venv = std::env::var("VIRTUAL_ENV")
        .ok()
        .and_then(|v| v.rsplit('/').next().map(str::to_string))
        .filter(|v| !v.is_empty());
    let node = (wants(PromptItem::Node) && facts::in_project(&cwd, "package.json"))
        .then(|| facts::first_line("node", &["--version"]))
        .flatten()
        .map(|l| facts::node_version(&l));
    let rust = (wants(PromptItem::Rust) && facts::in_project(&cwd, "Cargo.toml"))
        .then(|| facts::first_line("rustc", &["--version"]))
        .flatten()
        .map(|l| facts::rust_version(&l));
    let input = Input {
        shell,
        status,
        duration_ms,
        jobs,
        cwd: cwd.to_string_lossy().into_owned(),
        home: std::env::var("HOME").unwrap_or_default(),
        venv,
        git: wants(PromptItem::Git).then(|| git_status(&cwd)).flatten(),
        node,
        rust,
        time: wants(PromptItem::Time).then(facts::local_time).flatten(),
        user: std::env::var("USER").unwrap_or_default(),
        host: facts::host_name(),
        ssh: std::env::var_os("SSH_CONNECTION").is_some() || std::env::var_os("SSH_TTY").is_some(),
        root: facts::is_root(),
    };
    print!("{}", render_with(&input, &cfg, columns, part));
    ExitCode::SUCCESS
}
