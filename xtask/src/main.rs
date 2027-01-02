// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Repository automation: `cargo xtask <command>`.

mod android;
mod fuzz;
mod gate;
mod hooks;
mod measure;
mod policy;
mod toolchain;
mod tor;

use std::process::ExitCode;

const USAGE: &str = "\
Usage: cargo xtask <command>

  android ...         build and check the Android test app (see tests/devices/android)
  gate commit         format and staged secret scan (pre-commit hook)
  gate checks         format, lint, build and tests
  gate policy         dependencies, SBOM, vulnerabilities, workflows and secrets
  gate push           the fast part of `checks` and `policy` (pre-push hook)
  gate all            the same, and also the tests of parts that did not change
  hooks [--force]     write the Git hooks into this clone, and only there
  fuzz <target> [--seconds N]
                      fuzz one decoder with the nightly of tests/fuzz (60 seconds)
  measure             run the measurements that tests skip, one at a time
  tor                 get the pinned Tor program for the tests, and print its folder
  plugins <folder>    put the plugins next to the app in this folder
  tor-release         check the pinned Tor against the signature of the Tor Project
  commit-msg <file>   check a commit message file
  check-pr            check the pull request described by PR_* variables
  check-main          check the headers that a push to main added (PUSH_BEFORE, PUSH_AFTER)
  toolchain           check that the Rust in use is the one in rust-toolchain.toml
  sync-issues         update the issues linked from that pull request
  guard-pr            check a `gh pr` command given as hook input on stdin";

/// Tells the calling agent tool to block the command and show the reason.
const BLOCK: u8 = 2;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (result, failure) = match args.as_slice() {
        ["android", rest @ ..] => (android::run(rest), 1),
        ["gate", tier] => (gate::run(tier), 1),
        ["hooks"] => (hooks::install(false), 1),
        ["hooks", "--force"] => (hooks::install(true), 1),
        ["fuzz", rest @ ..] => (fuzz::run(rest), 1),
        ["measure"] => (measure::run(), 1),
        ["tor"] => (tor::fetch(), 1),
        ["plugins", folder] => (tor::install(folder), 1),
        ["tor-release"] => (tor::release::check(), 1),
        ["commit-msg", path] => (policy::commit::check_file(path), 1),
        ["check-pr"] => (policy::pull_request::check_environment(), 1),
        ["check-main"] => (policy::history::check_main(), 1),
        ["toolchain"] => (toolchain::check(), 1),
        ["sync-issues"] => (policy::issues::sync(), 1),
        ["guard-pr"] => (policy::guard::check_stdin(), BLOCK),
        _ => (Err(USAGE.to_owned()), 1),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(failure)
        }
    }
}
