// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Attacks on our own Tor program. Conversations through the real one are in `tests/tor`. See ADR-0029.

use alkanet_routes_tor::{Own, Tor};
use std::io::ErrorKind;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

const SERVICE: &str = "example.onion:4600";

fn own(folder: &Path, is_genuine: impl Fn(&Path) -> bool + Send + Sync + 'static) -> Tor {
    Tor::own(Own {
        folder: folder.to_owned(),
        data: folder.join("data"),
        is_genuine: Box::new(is_genuine),
        more: Vec::new(),
    })
}

#[test]
fn a_program_that_is_not_the_pinned_one_is_never_started() {
    let asked = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&asked);
    let expected = std::env::temp_dir();
    let tor = own(&expected.clone(), move |folder| {
        assert_eq!(folder, expected);
        count.fetch_add(1, Ordering::Relaxed);
        false
    });
    for attempt in 1..=2 {
        let error = tor.connect(SERVICE, b"lane").unwrap_err();
        assert_eq!(error.kind(), ErrorKind::PermissionDenied);
        assert_eq!(asked.load(Ordering::Relaxed), attempt, "asked each time");
        assert_eq!(tor.process(), None);
        assert!(!tor.is_running());
    }
}

#[test]
fn a_missing_program_is_an_error_and_not_a_crash() {
    let tor = own(Path::new("no such folder"), |_| true);
    assert!(tor.connect(SERVICE, b"lane").is_err());
    assert!(!tor.is_running());
}

#[test]
fn tor_is_not_started_for_an_ordinary_address() {
    let tor = own(Path::new("."), |_| panic!("nobody needs Tor for this"));
    let error = tor.connect("relay.example:4600", b"lane").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::InvalidInput);
}
