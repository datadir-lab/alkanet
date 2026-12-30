// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Pictures and recordings that can be opened once, through the screen. See ADR-0046.

use crate::app::{App, ana_and_ben};
use crate::photo::photo;
use alkanet_messaging_core::Message;
use alkanet_messaging_ui::Panel;

fn last(app: &App) -> Message {
    let chat = app.runtime.state.open_chat().expect("a chat is open");
    chat.messages.last().expect("there is a message").clone()
}

fn bytes(app: &App) -> Option<Vec<u8>> {
    let message = last(app);
    message.attachment.as_ref()?;
    app.runtime.state.bytes(&message)
}

/// Ben sends a picture that opens once.
fn send_picture(ben: &mut App) {
    ben.attach("photo.jpg", &photo(400, 200));
    ben.wait_for("send-picture");
    assert!(ben.runtime.find("once-limits").is_none());
    ben.press("once-picture");
    assert!(ben.runtime.find("once-limits").is_some(), "{}", ben.seen());
    ben.press("send-picture");
    ben.wait_for("once");
    assert_eq!(bytes(ben), None, "the author keeps no copy");
    assert!(!ben.runtime.state.once.picture, "the next one is not meant");
}

#[test]
fn a_picture_is_seen_once_and_then_gone() {
    let (mut ana, mut ben) = ana_and_ben();
    send_picture(&mut ben);
    ana.wait_for("open-once");
    assert!(ana.runtime.find("picture").is_none(), "it is not shown yet");
    ana.press("open-once");
    ana.wait_for("large-picture");
    assert_eq!(bytes(&ana), None, "it is erased while it is shown");
    ana.press("back");
    assert_eq!(ana.runtime.state.panel, Panel::Chat);
    assert!(ana.runtime.find("open-once").is_none(), "{}", ana.seen());
    assert!(last(&ana).notes.is_once && last(&ana).notes.is_gone);
    ana.runtime.update(|screen, _| screen.panel = Panel::Once);
    assert!(
        ana.runtime.find("large-picture").is_none(),
        "{}",
        ana.seen()
    );
}

#[test]
fn a_recording_is_heard_until_its_page_is_left() {
    let (mut ana, mut ben) = ana_and_ben();
    ben.press("record");
    ben.microphone.hear(12);
    ben.press("stop");
    ben.press("once-voice");
    ben.press("send-recording");
    assert!(!ben.runtime.state.once.voice, "the next one is not meant");
    ana.wait_for("open-once");
    ana.press("open-once");
    assert_eq!(bytes(&ana), None);
    // Read in the background, like a picture (ADR-0054).
    ana.wait_for("play");
    ana.press("play");
    assert!(ana.runtime.state.playing.is_some(), "{}", ana.seen());
    ana.press("back");
    assert!(ana.runtime.state.playing.is_none(), "it stops");
    assert!(ana.runtime.find("play").is_none(), "{}", ana.seen());
}
