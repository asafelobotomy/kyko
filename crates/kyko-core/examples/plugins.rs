//! `cargo run -p kyko-core --example plugins -- list`: the `kyko plugins` command without the
//! window's Qt build, for trying plugins from a shell.
fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let shell = std::env::var("SHELL").unwrap_or_default();
    let (code, out) = kyko_core::plugins::cli::run(&args, &shell);
    println!("{out}");
    std::process::ExitCode::from(code)
}
