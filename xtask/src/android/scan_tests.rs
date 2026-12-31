// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

use super::*;

const CLEAN_MANIFEST: &str = "\
N: android=http://schemas.android.com/apk/res/android (line=2)
  E: manifest (line=2)
    E: uses-sdk (line=7)
      A: http://schemas.android.com/apk/res/android:minSdkVersion(0x0101020c)=26
    E: application (line=12)
      A: http://schemas.android.com/apk/res/android:label(0x01010001)=\"Alkanet devices\"";

#[test]
fn a_manifest_without_permissions_passes() {
    assert_eq!(manifest(CLEAN_MANIFEST), Vec::<String>::new());
}

#[test]
fn a_manifest_that_asks_for_the_network_fails() {
    let asking = format!(
        "{CLEAN_MANIFEST}\n    E: uses-permission (line=9)\n      \
         A: http://schemas.android.com/apk/res/android:name(0x01010003)=\"android.permission.INTERNET\""
    );
    assert_eq!(
        manifest(&asking),
        ["asks for the permission \"android.permission.INTERNET\""]
    );
}

#[test]
fn a_manifest_that_asks_for_any_permission_fails() {
    let asking = format!(
        "{CLEAN_MANIFEST}\n    E: uses-permission-sdk-23 (line=9)\n      \
         A: http://schemas.android.com/apk/res/android:name(0x01010003)=\"android.permission.CAMERA\""
    );
    assert_eq!(manifest(&asking).len(), 1);
}

#[test]
fn a_debuggable_manifest_fails() {
    let debuggable = format!(
        "{CLEAN_MANIFEST}\n      A: http://schemas.android.com/apk/res/android:debuggable(0x0101000f)=true"
    );
    assert_eq!(manifest(&debuggable), ["is debuggable"]);
    let raw = debuggable.replace("=true", "=(type 0x12)0xffffffff");
    assert_eq!(manifest(&raw), ["is debuggable"]);
}

#[test]
fn dex_with_the_video_player_of_rune_fails() {
    for class in NETWORK_CLASSES {
        let bytes = format!("dex\n035\0Ldev/rune/RuneView;\0{class}\0");
        assert_eq!(dex(bytes.as_bytes()), [format!("has the class {class}")]);
    }
}

#[test]
fn dex_that_opens_connections_fails() {
    for class in NETWORK_REFERENCES {
        let bytes = format!("dex\n035\0Ljava/lang/String;\0{class}\0");
        assert_eq!(dex(bytes.as_bytes()), [format!("refers to {class}")]);
    }
}

#[test]
fn dex_with_only_the_screen_passes() {
    let bytes =
        b"dex\n035\0Ldev/rune/RuneView;\0Ljava/net/SocketTimeoutException;\0Landroid/net/Uri;\0";
    assert_eq!(dex(bytes), Vec::<String>::new());
}

#[test]
fn a_native_library_with_the_inspection_socket_fails() {
    let bytes = b"\x7fELF...localabstract:rune-inspect...inspect socket listening on...";
    assert_eq!(native(bytes).len(), 2);
}

#[test]
fn a_native_library_with_developer_tools_fails() {
    for text in DEVELOPER_TOOLS {
        let bytes = format!("\x7fELF...{text}...");
        assert_eq!(native(bytes.as_bytes()), [format!("contains `{text}`")]);
    }
}

#[test]
fn a_native_library_without_tools_passes() {
    let bytes = b"\x7fELF...rune_text...rune_a11y...";
    assert_eq!(native(bytes), Vec::<String>::new());
}

const TREE: &str = "\
alkanet-devices-android v0.0.0 (/alkanet/tests/devices/android)
rune v0.0.1 (https://github.com/anomalyco/rune?rev=fe9b5cfd#fe9b5cfd)
rune feature \"accessibility\"
rune feature \"text-edit\"
rune-host feature \"media\"";

#[test]
fn features_for_the_screens_pass() {
    assert_eq!(features(TREE), Vec::<String>::new());
}

#[test]
fn each_extra_feature_of_rune_fails() {
    for extra in EXTRAS {
        let tree = format!("{TREE}\nrune feature \"{extra}\"");
        assert_eq!(
            features(&tree),
            [format!("turns on the Rune feature `{extra}`")]
        );
    }
}

#[test]
fn a_tree_without_rune_fails() {
    assert_eq!(features("alkanet-devices-android v0.0.0").len(), 1);
}

#[test]
fn an_apk_over_the_limit_fails() {
    assert_eq!(size(MAX_APK), Vec::<String>::new());
    assert_eq!(size(MAX_APK + 1).len(), 1);
}

#[test]
fn the_context_of_a_match_is_the_readable_text_around_it() {
    let bytes = b"\0\x01RUNE_INSPECT_SOCKET\0more";
    assert_eq!(context(bytes, "INSPECT_SOCKET"), "RUNE_INSPECT_SOCKET");
    assert_eq!(context(bytes, "absent"), "");
}

#[test]
fn the_parser_and_stubs_that_rune_always_links_pass() {
    let bytes = b"\x7fELF...--cpu-boot-threadsRUNE_INSPECT_SOCKETRUNE_INSPECT_BACKGROUND...\
        _RNvNtNtNtCs1_13rune_devtools7tooling9perf_warn6budget9start_raw...";
    assert_eq!(native(bytes), Vec::<String>::new());
}

#[test]
fn a_debug_build_must_have_every_text_of_the_list() {
    let all = [&INSPECTION[..], &DEVELOPER_TOOLS[..]].concat().join("\0");
    assert_eq!(missing(all.as_bytes()), Vec::<String>::new());
    let without = all.replace("tree.diff", "");
    assert_eq!(missing(without.as_bytes()).len(), 1);
}
