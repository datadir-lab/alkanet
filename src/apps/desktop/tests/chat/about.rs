// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What can be chosen for one contact.

use crate::app::ana_and_ben;

#[test]
fn receipts_can_be_switched_off_for_one_contact() {
    let (mut ana, _ben) = ana_and_ben();
    let receipts = |app: &crate::app::App| app.runtime.state.chats[0].receipts;
    assert!(receipts(&ana));
    ana.press("about");
    ana.press("receipts");
    assert!(!receipts(&ana));
    ana.press("receipts");
    assert!(receipts(&ana));
}
