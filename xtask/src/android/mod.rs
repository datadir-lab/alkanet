// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The Android test app in `tests/devices/android`: its build and the checks of its APKs (ADR-0018).

mod pin;
mod scan;
mod stage;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const APP: &str = "tests/devices/android";
const PACKAGE: &str = "alkanet-devices-android";
const OUT: &str = "target/android";
const ABIS: [&str; 3] = ["arm64-v8a", "armeabi-v7a", "x86_64"];

/// `cargo xtask android <features|tool|build|check> ...`
pub fn run(args: &[&str]) -> Result<(), String> {
    match args {
        ["features"] => features(),
        ["tool"] => tool(),
        ["build", abi, profile] if ABIS.contains(abi) => build(abi, profile == &"release"),
        ["check", apk, profile] => check(Path::new(apk), profile == &"release"),
        _ => Err(
            "usage: cargo xtask android features | tool | build <abi> <release|debug> | \
                  check <apk> <release|debug>"
                .to_owned(),
        ),
    }
}

fn read(path: &str) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))
}

fn output(program: &str, args: &[&str]) -> Result<Vec<u8>, String> {
    let out = Command::new(program)
        .args(args)
        .stderr(Stdio::inherit())
        .output()
        .map_err(|error| format!("{program}: {error}"))?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(format!("{program} {} failed", args.join(" ")))
    }
}

fn status(program: &str, args: &[&str]) -> Result<(), String> {
    let done = Command::new(program).args(args).status();
    match done {
        Ok(done) if done.success() => Ok(()),
        _ => Err(format!("{program} {} failed", args.join(" "))),
    }
}

fn report(what: &str, problems: &[String]) -> Result<(), String> {
    if problems.is_empty() {
        println!("android: {what}: ok");
        Ok(())
    } else {
        Err(format!("ADR-0018: {what}:\n  {}", problems.join("\n  ")))
    }
}

/// The Rune features that a phone gets.
fn features() -> Result<(), String> {
    let args = [
        "tree", "--locked", "-p", PACKAGE, "-e", "features", "--prefix", "none",
    ];
    let tree = output(
        "cargo",
        &[&args[..], &["--target", "aarch64-linux-android"]].concat(),
    )?;
    report(
        "Rune features for phones",
        &scan::features(&String::from_utf8_lossy(&tree)),
    )
}

fn rev() -> Result<String, String> {
    let rev = pin::pinned(&read("Cargo.toml")?)?;
    report("Cargo.lock", &pin::lock(&read("Cargo.lock")?, &rev))?;
    Ok(rev)
}

/// Installs the build tool of the pinned Rune into `target/android/tool`.
fn tool() -> Result<(), String> {
    let rev = rev()?;
    let root = format!("{OUT}/tool");
    let installed = format!("{root}/.crates.toml");
    if !read(&installed).is_ok_and(|list| pin::tool(&list, &rev).is_empty()) {
        let args = [
            "install",
            "--locked",
            "--git",
            pin::RUNE,
            "--rev",
            &rev,
            "--root",
            &root,
        ];
        status("cargo", &[&args[..], &["rune-cli"]].concat())?;
    }
    report("build tool", &pin::tool(&read(&installed)?, &rev))
}

fn kotlin_host(rev: &str) -> Result<PathBuf, String> {
    status("cargo", &["fetch", "--locked"])?;
    let home = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cargo")))
        .ok_or("neither CARGO_HOME nor HOME is set")?;
    let short = rev.get(..7).unwrap_or(rev);
    let checkouts = home.join("git/checkouts");
    let entries =
        fs::read_dir(&checkouts).map_err(|error| format!("{}: {error}", checkouts.display()))?;
    entries
        .filter_map(Result::ok)
        .map(|entry| {
            entry
                .path()
                .join(short)
                .join("crates/rune/android/src/main/java/dev/rune")
        })
        .find(|folder| folder.is_dir())
        .ok_or(format!(
            "no checkout of Rune {short} in {}",
            checkouts.display()
        ))
}

/// Builds one APK of the test app. Debug builds are debuggable and can open the inspection socket.
fn build(abi: &str, release: bool) -> Result<(), String> {
    let rev = rev()?;
    tool()?;
    let host = kotlin_host(&rev)?;
    report("Kotlin host", &pin::kotlin(&host.to_string_lossy(), &rev))?;
    let profile = if release { "release" } else { "debug" };
    let staged = PathBuf::from(format!("{OUT}/kotlin"));
    stage::copy(&host, &staged)?;
    let manifest = manifest(release)?;
    let out = format!("{OUT}/apk/{profile}/{abi}");
    let staged = staged.to_string_lossy().into_owned();
    let mut args = vec![
        "android",
        "build",
        "-p",
        PACKAGE,
        "--abi",
        abi,
        "--min-sdk",
        "26",
        "--android-manifest",
        &manifest,
        "--rune-kotlin-dir",
        &staged,
        "--target-dir",
        OUT,
        "--out-dir",
        &out,
    ];
    if release {
        args.extend(["--release", "--minify"]);
    } else {
        args.extend(["--features", "inspect"]);
    }
    status(&format!("{OUT}/tool/bin/rune"), &args)?;
    name_apk(&out, profile, abi)
}

/// The manifest of the app. A debug build is debuggable, so that it can be inspected.
fn manifest(release: bool) -> Result<String, String> {
    let manifest = format!("{APP}/AndroidManifest.xml");
    if release {
        return Ok(manifest);
    }
    let debuggable = "<application android:debuggable=\"true\"";
    let debug = read(&manifest)?.replacen("<application", debuggable, 1);
    let path = format!("{OUT}/AndroidManifest.debug.xml");
    fs::write(&path, debug).map_err(|error| format!("{path}: {error}"))?;
    Ok(path)
}

/// Copies the APK that the tool built in `out` to a name that says what it is.
fn name_apk(out: &str, profile: &str, abi: &str) -> Result<(), String> {
    let built = fs::read_dir(out)
        .map_err(|error| format!("{out}: {error}"))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .find(|path| path.extension().is_some_and(|extension| extension == "apk"))
        .ok_or(format!("no APK in {out}"))?;
    let named = format!("{OUT}/alkanet-devices-{profile}-{abi}.apk");
    fs::copy(&built, &named).map_err(|error| format!("{named}: {error}"))?;
    println!("android: built {named}");
    Ok(())
}

/// Checks an APK: release builds have nothing of the list in ADR-0018; debug builds can inspect.
fn check(apk: &Path, release: bool) -> Result<(), String> {
    let apk = apk.to_string_lossy().into_owned();
    let native = output("unzip", &["-p", &apk, "lib/*/*.so"])?;
    if !release {
        return if scan::can_inspect(&native) {
            println!("android: {apk}: the debug build can open the inspection socket");
            Ok(())
        } else {
            Err(format!(
                "ADR-0018: {apk}: the debug build cannot open the inspection socket"
            ))
        };
    }
    let xmltree = output(
        &aapt2()?,
        &["dump", "xmltree", "--file", "AndroidManifest.xml", &apk],
    )?;
    report(
        &format!("{apk} manifest"),
        &scan::manifest(&String::from_utf8_lossy(&xmltree)),
    )?;
    report(
        &format!("{apk} DEX"),
        &scan::dex(&output("unzip", &["-p", &apk, "classes*.dex"])?),
    )?;
    for text in scan::INSPECTION.iter().chain(scan::DEVELOPER_TOOLS.iter()) {
        let found = scan::context(&native, text);
        if !found.is_empty() {
            println!("android: {apk}: `{text}` appears in: {found}");
        }
    }
    report(&format!("{apk} native library"), &scan::native(&native))?;
    let download = fs::metadata(&apk)
        .map_err(|error| format!("{apk}: {error}"))?
        .len();
    let listing = String::from_utf8_lossy(&output("unzip", &["-Zt", &apk])?).into_owned();
    let installed = listing
        .split(", ")
        .find_map(|part| part.strip_suffix(" bytes uncompressed"));
    println!(
        "android: {apk}: download {download} bytes, installed {} bytes",
        installed.unwrap_or("?")
    );
    report(&format!("{apk} size"), &scan::size(download))
}

fn aapt2() -> Result<String, String> {
    let sdk = std::env::var("ANDROID_HOME").map_err(|_| "ANDROID_HOME is not set".to_owned())?;
    let tools = Path::new(&sdk).join("build-tools");
    let mut versions: Vec<PathBuf> = fs::read_dir(&tools)
        .map_err(|error| format!("{}: {error}", tools.display()))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path().join("aapt2")))
        .filter(|path| path.is_file())
        .collect();
    versions.sort();
    versions
        .pop()
        .map(|path| path.to_string_lossy().into_owned())
        .ok_or("no aapt2 in the SDK".to_owned())
}
