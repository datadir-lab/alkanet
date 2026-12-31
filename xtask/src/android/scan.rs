// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What a release build for Android must not contain (ADR-0018). Each function returns the problems
//! it finds, so that a test can show that it fails.

/// Classes of Rune's Kotlin host that download over HTTP, around Tor.
pub const NETWORK_CLASSES: [&str; 2] = ["Ldev/rune/RuneHlsEngine;", "Ldev/rune/RuneMediaPlayer;"];

/// Java classes that open connections.
pub const NETWORK_REFERENCES: [&str; 3] = [
    "Ljava/net/URL;",
    "Ljava/net/HttpURLConnection;",
    "Ljava/net/Socket;",
];

/// Texts of the inspection socket's listener in the native library.
pub const INSPECTION: [&str; 2] = ["rune-inspect", "inspect socket listening"];

/// Texts of the code that runs developer tools: the module of the socket, and commands it accepts.
///
/// Rune always links a little of its developer tools crate, also with every feature off: a parser of
/// command-line options, which names `RUNE_INSPECT_SOCKET` in its help, a budget for performance
/// warnings, and empty stubs. These cannot listen or run tools, and an owner accepted them. So the check
/// looks for code that can, and a debug build must contain every one of these texts, which shows that
/// each is real (see `missing`).
pub const DEVELOPER_TOOLS: [&str; 3] = ["14inspect_socket", "capture.save", "tree.diff"];

/// Rune features that bring developer tools, a browser or media players.
pub const EXTRAS: [&str; 6] = [
    "devtools",
    "tooling",
    "hot",
    "web-browser",
    "media",
    "default",
];

/// The largest release APK for one processor, in bytes: the structure spec, section 4.
pub const MAX_APK: u64 = 40_000_000;

/// Problems in the output of `aapt2 dump xmltree --file AndroidManifest.xml`.
pub fn manifest(xmltree: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let mut in_permission = false;
    for line in xmltree.lines().map(str::trim) {
        if let Some(element) = line.strip_prefix("E: ") {
            in_permission = element.starts_with("uses-permission");
            continue;
        }
        let Some(attribute) = line.strip_prefix("A: ") else {
            continue;
        };
        if in_permission && attribute.contains(":name(") {
            let name = attribute.rsplit('=').next().unwrap_or_default();
            problems.push(format!("asks for the permission {name}"));
        }
        let is_true = attribute.ends_with("=true") || attribute.ends_with("0xffffffff");
        if attribute.contains(":debuggable(") && is_true {
            problems.push("is debuggable".to_owned());
        }
    }
    problems
}

/// Problems in the DEX files of an APK.
pub fn dex(bytes: &[u8]) -> Vec<String> {
    let mut problems = Vec::new();
    for class in NETWORK_CLASSES {
        if contains(bytes, class) {
            problems.push(format!("has the class {class}"));
        }
    }
    for class in NETWORK_REFERENCES {
        if contains(bytes, class) {
            problems.push(format!("refers to {class}"));
        }
    }
    problems
}

/// Problems in the native libraries of an APK.
pub fn native(bytes: &[u8]) -> Vec<String> {
    INSPECTION
        .iter()
        .chain(DEVELOPER_TOOLS.iter())
        .filter(|text| contains(bytes, text))
        .map(|text| format!("contains `{text}`"))
        .collect()
}

/// The texts of the list that a debug build lacks. A text that no debug build has would prove nothing
/// when a release build lacks it too.
pub fn missing(bytes: &[u8]) -> Vec<String> {
    INSPECTION
        .iter()
        .chain(DEVELOPER_TOOLS.iter())
        .filter(|text| !contains(bytes, text))
        .map(|text| format!("lacks `{text}`, so the check for it proves nothing"))
        .collect()
}

/// Problems in `cargo tree -e features --prefix none`: Rune features that a phone must not get.
pub fn features(tree: &str) -> Vec<String> {
    let mut found = Vec::new();
    for line in tree.lines().map(str::trim) {
        let Some(rest) = line.strip_prefix("rune feature \"") else {
            continue;
        };
        let name = rest.split('"').next().unwrap_or_default();
        if !found.contains(&name) {
            found.push(name);
        }
    }
    if found.is_empty() {
        return vec!["shows no feature of Rune, so nothing was checked".to_owned()];
    }
    EXTRAS
        .iter()
        .filter(|extra| found.contains(extra))
        .map(|extra| format!("turns on the Rune feature `{extra}`"))
        .collect()
}

/// Problems with the size of a release APK for one processor.
pub fn size(download: u64) -> Vec<String> {
    if download > MAX_APK {
        vec![format!("is {download} bytes, more than {MAX_APK}")]
    } else {
        Vec::new()
    }
}

/// The readable text around the first `text` in `bytes`, so that a person sees where it comes from.
pub fn context(bytes: &[u8], text: &str) -> String {
    let needle = text.as_bytes();
    let Some(at) = bytes
        .windows(needle.len())
        .position(|window| window == needle)
    else {
        return String::new();
    };
    let readable = |byte: &u8| byte.is_ascii_graphic() || *byte == b' ';
    let start = bytes[..at]
        .iter()
        .rposition(|byte| !readable(byte))
        .map_or(0, |i| i + 1);
    let start = start.max(at.saturating_sub(80));
    let end = bytes[at..]
        .iter()
        .position(|byte| !readable(byte))
        .map_or(bytes.len(), |i| at + i);
    let end = end.min(at + needle.len() + 80);
    String::from_utf8_lossy(&bytes[start..end]).into_owned()
}

fn contains(bytes: &[u8], text: &str) -> bool {
    let needle = text.as_bytes();
    bytes.windows(needle.len()).any(|window| window == needle)
}

#[cfg(test)]
#[path = "scan_tests.rs"]
mod tests;
