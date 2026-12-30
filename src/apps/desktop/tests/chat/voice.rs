// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Voice messages through the screen, with a microphone that tests speak into. See ADR-0042.

use crate::app::{App, ana_and_ben, become_contacts, start_relay};
use alkanet_desktop::sound::Sounds;
use alkanet_messaging_ui::Speed;
use alkanet_voice_core::RATE;
use rune::{AudioClipPlayer, AudioInputError, AudioInputFeeder, AudioInputStream};
use std::sync::{Arc, Mutex, PoisonError};

/// The microphone of one app, once it was turned on.
#[derive(Clone, Default)]
pub struct Microphone(Arc<Mutex<Option<AudioInputFeeder>>>);

impl Microphone {
    pub fn sounds(&self) -> Sounds {
        let place = Arc::clone(&self.0);
        Sounds {
            microphone: Arc::new(move |config| {
                let (stream, feeder) = AudioInputStream::open_synthetic(config)?;
                *place.lock().unwrap_or_else(PoisonError::into_inner) = Some(feeder);
                Ok(stream)
            }),
            speaker: Arc::new(AudioClipPlayer::open_silent),
        }
    }

    fn is_on(&self) -> bool {
        let feeder = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        feeder.as_ref().is_some_and(AudioInputFeeder::is_active)
    }

    /// A tone, `tenths` of a second long.
    pub fn hear(&self, tenths: usize) {
        let feeder = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let feeder = feeder.as_ref().expect("it was turned on");
        for _ in 0..tenths {
            feeder.push_sine(220.0, 0.3, RATE / 10);
        }
    }
}

fn recordings(app: &App) -> Vec<Vec<u8>> {
    let chat = app.runtime.state.open_chat();
    let messages = chat.into_iter().flat_map(|chat| &chat.messages);
    let all = messages.filter_map(|message| Some((message, message.attachment.as_ref()?)));
    let state = &app.runtime.state;
    all.filter_map(|(message, _)| state.bytes(message))
        .collect()
}

fn seconds(app: &App) -> Option<usize> {
    let draft = app.runtime.state.recording.as_ref();
    draft.map(|draft| draft.seconds)
}

/// Records two and a half seconds, listens to them and sends them.
pub fn send_voice(ben: &mut App) {
    assert!(!ben.microphone.is_on());
    ben.press("record");
    assert!(ben.microphone.is_on());
    ben.wait_for("recording");
    ben.microphone.hear(25);
    ben.wait("two seconds", |screen| {
        screen
            .recording
            .as_ref()
            .is_some_and(|draft| draft.seconds == 2)
    });
    ben.press("stop");
    assert!(!ben.microphone.is_on());
    ben.press("listen");
    assert!(ben.runtime.state.playing.is_some());
    assert!(recordings(ben).is_empty(), "nothing is sent without asking");
    ben.press("send-recording");
    assert!(ben.runtime.find("record").is_some(), "{}", ben.seen());
}

#[test]
fn a_voice_message_is_recorded_heard_and_played_by_the_other() {
    let (mut ana, mut ben) = ana_and_ben();
    send_voice(&mut ben);
    ana.wait_for("voice");
    let arrived = recordings(&ana);
    assert_eq!(arrived.len(), 1);
    assert_eq!(arrived[0].len(), 24_000, "three whole seconds");
    assert_eq!(arrived, recordings(&ben));
    ana.press("play");
    let playing = |app: &App| app.runtime.state.playing.expect("it is playing");
    assert!(playing(&ana).is_running);
    ana.press("speed");
    assert_eq!(playing(&ana).speed, Speed::Faster);
    ana.press("play");
    assert!(!playing(&ana).is_running, "it is paused");
}

/// An attack on ourselves: the microphone stays on, and nobody notices.
#[test]
fn the_microphone_is_never_on_for_a_chat_that_nobody_sees() {
    let relay = start_relay();
    let [mut ana, mut ben, mut eve] = ["Ana", "Ben", "Eve"].map(|name| App::start(name, &relay));
    become_contacts((&mut ana, "Ana"), (&mut ben, "Ben"));
    become_contacts((&mut ana, "Ana"), (&mut eve, "Eve"));
    ana.choose("Ben");
    ana.press("record");
    ana.microphone.hear(12);
    ana.open_from_list("Eve");
    assert!(!ana.microphone.is_on());
    assert!(
        ana.runtime.find("send-recording").is_none(),
        "it is for Ben"
    );
    ana.press("record");
    assert!(ana.problem().contains("another chat"), "{}", ana.seen());
    assert!(!ana.microphone.is_on());
    ana.open_from_list("Ben");
    assert_eq!(seconds(&ana), Some(1), "nothing is lost");
    ana.press("discard");
    assert_eq!(seconds(&ana), None);
    assert_eq!(recordings(&ana), Vec::<Vec<u8>>::new());
}

#[test]
fn a_recording_of_a_deleted_chat_is_gone() {
    let (_ana, mut ben) = ana_and_ben();
    ben.press("record");
    ben.microphone.hear(12);
    ben.press("about");
    ben.press("delete");
    ben.press("confirm-delete");
    assert!(!ben.microphone.is_on());
    assert_eq!(seconds(&ben), None);
}

#[test]
fn a_missing_microphone_is_explained() {
    let (_ana, mut ben) = ana_and_ben();
    ben.press("record");
    ben.press("send-recording");
    assert!(
        ben.problem().contains("Nothing was recorded"),
        "{}",
        ben.seen()
    );
    let without = Sounds {
        microphone: Arc::new(|_| Err(AudioInputError::Unsupported)),
        ..ben.microphone.sounds()
    };
    let mut ben = ben.restart_with(without);
    ben.press("record");
    assert!(ben.problem().contains("No microphone"), "{}", ben.seen());
    assert_eq!(seconds(&ben), None);
}
