// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The slot for the keychain of the system. See ADR-0070.

use crate::{read_system, remove_system, replace_system};
use std::fs;
use std::path::PathBuf;

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("alkanet-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn turning_on_writes_the_slot_and_turning_off_deletes_it() {
    let folder = folder("slot");
    assert_eq!(read_system(&folder).unwrap(), None);
    replace_system(&folder, b"first").unwrap();
    assert_eq!(
        read_system(&folder).unwrap().as_deref(),
        Some(&b"first"[..])
    );
    replace_system(&folder, b"second").unwrap();
    assert_eq!(
        read_system(&folder).unwrap().as_deref(),
        Some(&b"second"[..])
    );
    remove_system(&folder).unwrap();
    assert_eq!(read_system(&folder).unwrap(), None);
    remove_system(&folder).unwrap();
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 0, "nothing is left");
    fs::remove_dir_all(&folder).unwrap();
}

/// A write that stopped before its rename leaves the new file half written next to the old one.
#[test]
fn an_interrupted_write_leaves_the_old_or_the_new_slot() {
    let folder = folder("slot-interrupted");
    replace_system(&folder, b"old slot").unwrap();
    fs::write(folder.join("keys.system.new"), b"new s").unwrap();
    assert_eq!(
        read_system(&folder).unwrap().as_deref(),
        Some(&b"old slot"[..])
    );
    replace_system(&folder, b"new slot").unwrap();
    assert_eq!(
        read_system(&folder).unwrap().as_deref(),
        Some(&b"new slot"[..])
    );
    assert!(!folder.join("keys.system.new").exists());
    fs::write(folder.join("keys.system.new"), b"half").unwrap();
    remove_system(&folder).unwrap();
    assert_eq!(
        fs::read_dir(&folder).unwrap().count(),
        0,
        "no half slot stays"
    );
    fs::remove_dir_all(&folder).unwrap();
}
