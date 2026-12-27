// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Keys of the authorities that say which relays belong to the network. The Tor program for Linux and macOS
//! comes without a tool for this, so `openssl` makes them, new ones for each run.

use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

const IDENTITY: &str = "authority_identity_key";
const SIGNING: &str = "authority_signing_key";
/// Git for Windows brings it, but not every terminal finds it.
const PROGRAMS: [&str; 2] = ["openssl", r"C:\Program Files\Git\usr\bin\openssl.exe"];

/// Writes the keys and the certificate of an authority, and returns its fingerprint. The format is in
/// section 3.1 of <https://spec.torproject.org/dir-spec>.
pub fn create(folder: &Path, address: &str) -> String {
    for name in [IDENTITY, SIGNING] {
        // Tor reads only the older format. Some versions of openssl always write it, and have no option.
        let make = |options: &[&str]| {
            let arguments = [&["genrsa"], options, &["-out", name, "2048"]].concat();
            openssl(folder, &arguments, &[])
        };
        make(&["-traditional"])
            .or_else(|| make(&[]))
            .expect("openssl makes a key");
    }
    let (identity, signing) = (public(folder, IDENTITY), public(folder, SIGNING));
    let key = ask(
        folder,
        &[
            "rsa",
            "-in",
            IDENTITY,
            "-RSAPublicKey_out",
            "-outform",
            "DER",
        ],
        &[],
    );
    let digest = sha1(folder, &key);
    let mut fingerprint = String::new();
    for byte in &digest {
        write!(fingerprint, "{byte:02X}").expect("text can always grow");
    }
    let cross = sign(folder, SIGNING, &digest);
    let mut text = format!(
        "dir-key-certificate-version 3\ndir-address {address}\nfingerprint {fingerprint}\n\
         dir-key-published 2026-01-01 00:00:00\ndir-key-expires 2036-01-01 00:00:00\n\
         dir-identity-key\n{identity}dir-signing-key\n{signing}dir-key-crosscert\n\
         -----BEGIN ID SIGNATURE-----\n{cross}-----END ID SIGNATURE-----\ndir-key-certification\n"
    );
    let signature = sign(folder, IDENTITY, &sha1(folder, text.as_bytes()));
    text += "-----BEGIN SIGNATURE-----\n";
    text += &signature;
    text += "-----END SIGNATURE-----\n";
    fs::write(folder.join("authority_certificate"), text).expect("the folder can be written");
    fingerprint
}

fn public(folder: &Path, key: &str) -> String {
    text(&ask(folder, &["rsa", "-in", key, "-RSAPublicKey_out"], &[]))
}

fn sha1(folder: &Path, bytes: &[u8]) -> Vec<u8> {
    ask(folder, &["dgst", "-sha1", "-binary"], bytes)
}

fn sign(folder: &Path, key: &str, digest: &[u8]) -> String {
    let padding = "rsa_padding_mode:pkcs1";
    let arguments = ["pkeyutl", "-sign", "-inkey", key, "-pkeyopt", padding];
    let signature = ask(folder, &arguments, digest);
    text(&ask(folder, &["base64"], &signature))
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace('\r', "")
}

fn ask(folder: &Path, arguments: &[&str], input: &[u8]) -> Vec<u8> {
    openssl(folder, arguments, input).unwrap_or_else(|| panic!("openssl {arguments:?} works"))
}

fn openssl(folder: &Path, arguments: &[&str], input: &[u8]) -> Option<Vec<u8>> {
    let start = |program: &&str| {
        let mut command = Command::new(program);
        command.args(arguments).current_dir(folder);
        command.stdin(Stdio::piped()).stdout(Stdio::piped());
        command.stderr(Stdio::null()).spawn().ok()
    };
    let mut child = PROGRAMS
        .iter()
        .find_map(start)
        .expect("openssl is installed");
    let mut pipe = child.stdin.take().expect("input is piped");
    // A program that does not want the input may have closed it.
    let _ = pipe.write_all(input);
    drop(pipe);
    let output = child.wait_with_output().ok()?;
    output.status.success().then_some(output.stdout)
}
