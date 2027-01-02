// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0018 for phones: CI builds and checks the Android test app.

use architecture_tests::source::read;

#[test]
fn phone_builds_are_checked() {
    let workflow = read(".github/workflows/android.yml");
    for step in [
        "cargo xtask android features",
        "cargo xtask android build",
        "cargo xtask android check",
        "tests/devices/android/emulator.py",
        "schedule:",
    ] {
        assert!(
            workflow.contains(step),
            "ADR-0018: the Android workflow must run `{step}`"
        );
    }
    for abi in ["arm64-v8a", "armeabi-v7a"] {
        assert!(
            workflow.contains(&format!("abi: {abi}, target")),
            "ADR-0018: CI must build {abi}"
        );
    }
    for path in ["src/messaging/ui/**", "tests/devices/**", "Cargo.lock"] {
        assert!(
            workflow.contains(&format!("- {path}")),
            "ADR-0018: a change to {path} must start the Android checks"
        );
    }
    let manifest = read("tests/devices/android/AndroidManifest.xml");
    assert!(
        !manifest.contains("uses-permission") && !manifest.contains("debuggable"),
        "ADR-0018: the Android test app asks for no permission and is not debuggable"
    );
    let checks = read("xtask/src/android/scan.rs");
    for marker in [
        "RuneHlsEngine",
        "RuneMediaPlayer",
        "java/net/URL",
        "HttpURLConnection",
        "java/net/Socket",
        "rune-inspect",
        "14inspect_socket",
    ] {
        assert!(
            checks.contains(marker),
            "ADR-0018: the APK check must look for {marker}"
        );
    }
}
