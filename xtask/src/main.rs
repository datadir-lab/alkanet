//! Repository automation: `cargo xtask <command>`.

mod commit_msg;
mod gate;

use std::process::ExitCode;

const USAGE: &str = "\
Usage: cargo xtask <command>

  gate commit         format and staged secret scan (pre-commit hook)
  gate checks         format, lint and tests
  gate policy         dependency policy and full secret scan
  gate push           everything in `checks` and `policy` (pre-push hook)
  commit-msg <file>   check a commit message file
  check-title <text>  check a pull request title";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args.as_slice() {
        ["gate", tier] => gate::run(tier),
        ["commit-msg", path] => std::fs::read_to_string(path)
            .map_err(|error| format!("cannot read {path}: {error}"))
            .and_then(|message| commit_msg::check_message(&message)),
        ["check-title", title] => commit_msg::check_message(title),
        _ => Err(USAGE.to_owned()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
