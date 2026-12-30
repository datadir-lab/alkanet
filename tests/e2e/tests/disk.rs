// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Clients with a real clock, real encryption and real files, and a relay in memory.

use alkanet_crypto_core::{Identity, Moment};
use alkanet_crypto_signal::{SignalSessions, SystemRandom};
use alkanet_crypto_vault::{Cost, PassphraseVault};
use alkanet_envelope_core::Media;
use alkanet_messaging_core::{Attachment, Client, MAX_ATTACHMENT, Message, Names, Profile, State};
use alkanet_messaging_disk::{Disk, OpenError};
use alkanet_messaging_driver::{Device, Surroundings, now};
use alkanet_routes_core::Mode;
use e2e_tests::relay::Relay;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

/// Real time after which waiting counts as a failure.
const PATIENCE: Duration = Duration::from_secs(20);

/// Fast enough for tests, and far too weak for people.
const CHEAP: Cost = Cost {
    memory: 64,
    passes: 1,
    lanes: 4,
};

/// A folder that is deleted afterwards, also if the test fails.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("alkanet-e2e-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        Self(path)
    }

    /// Everything in all files, one after another.
    fn bytes(&self) -> Vec<u8> {
        let files = fs::read_dir(&self.0).expect("the folder exists");
        let read = |file: std::io::Result<fs::DirEntry>| fs::read(file?.path());
        files
            .flat_map(|file| read(file).expect("files can be read"))
            .collect()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct App {
    device: Device<SignalSessions>,
    news: Receiver<()>,
}

fn open(
    folder: &Path,
    passphrase: &str,
    relay: &Relay,
) -> Result<(Disk<PassphraseVault>, Client<SignalSessions>), OpenError> {
    let (disk, saved) = Disk::open(folder, Box::new(SystemRandom), |locked| match locked {
        Some(locked) => PassphraseVault::unlock(locked, passphrase),
        None => PassphraseVault::create(passphrase, CHEAP, &mut SystemRandom),
    })?;
    let restored =
        Client::restore(&saved, now(&mut SystemRandom)).map_err(|_| OpenError::Damaged)?;
    let profile = Profile {
        name: "Hollyhock".to_owned(),
        relay: relay.address("memory"),
    };
    let new = || {
        Client::new(
            SignalSessions::new(&mut SystemRandom),
            profile,
            Mode::Fast,
            now(&mut SystemRandom),
        )
    };
    Ok((disk, restored.unwrap_or_else(new)))
}

impl App {
    fn start(folder: &Folder, relay: &Relay) -> Self {
        let opened = open(&folder.0, "correct passphrase", relay);
        let (disk, client) = opened.expect("the passphrase is right");
        let (sender, news) = channel();
        let relay = relay.clone();
        let surroundings = Surroundings {
            random: Box::new(SystemRandom),
            store: Box::new(disk),
            routes: vec![Mode::Fast],
            connection: Box::new(move |request| relay.answer(&request.bytes, 1)),
            changed: Box::new(move || {
                let _ = sender.send(());
            }),
        };
        let device = Device::start(client, surroundings);
        Self { device, news }
    }

    fn me(&self) -> Identity {
        self.device.act(|client, _| client.me())
    }

    fn messages(&self, with: Identity) -> Vec<(State, String)> {
        let shown = |message: &Message| (message.state, message.text.clone());
        self.device.act(|client, _| {
            let contact = client.contacts().get(&with);
            contact.map_or_else(Vec::new, |contact| {
                contact.messages.iter().map(shown).collect()
            })
        })
    }

    /// How much of the last picture is here.
    fn pieces(&self, with: Identity) -> usize {
        self.device.act(|client, _| {
            let contact = client.contacts().get(&with);
            let message = contact.and_then(|contact| contact.messages.last());
            let picture = message.and_then(|message| message.attachment.as_ref());
            picture.map_or(0, Attachment::arrived)
        })
    }

    fn write(&self, to: Identity, text: &str) {
        let written = self
            .device
            .act(|client, moment| client.write(to, text, moment));
        written.expect("they know each other");
        assert_eq!(self.device.problem(), None);
    }

    fn allows(&self, with: Identity) -> bool {
        let allow = |client: &mut Client<_>, moment: Moment<'_>| client.allow(with, moment);
        self.device.act(allow).is_ok()
    }

    fn wait(&self, reached: impl Fn(&Self) -> bool) {
        let deadline = Instant::now() + PATIENCE;
        while !reached(self) {
            assert!(Instant::now() < deadline, "still waiting");
            let news = self.news.recv_timeout(PATIENCE);
            news.expect("something changes within 20 seconds");
        }
    }

    fn quit(self) {
        drop(self.device);
    }
}

fn contains(bytes: &[u8], text: &[u8]) -> bool {
    bytes.windows(text.len()).any(|window| window == text)
}

/// Nothing that someone wrote, and nobody's name, relay or key may be readable.
fn check_files(folder: &Folder, identities: [Identity; 2]) {
    let bytes = folder.bytes();
    assert!(bytes.len() > 1_000);
    let texts = [
        "lighthouse",
        "harbour",
        "Anemone",
        "Hollyhock",
        "memory",
        "passphrase",
    ];
    for text in texts {
        assert!(!contains(&bytes, text.as_bytes()), "{text} is readable");
    }
    for identity in identities {
        assert!(
            !contains(&bytes, &identity.0[1..]),
            "an identity is readable"
        );
    }
}

/// Ben uses an invite from Ana, who has to allow him.
fn introduce(ana: &App, ben: &App) -> (Identity, Identity) {
    let invite = ana
        .device
        .act(|client, moment| client.invite("Hollyhock", moment));
    let names = Names {
        theirs: "Anemone",
        ours: "",
    };
    let accepted = ben
        .device
        .act(|client, moment| client.accept(&invite.expect("keys are made"), names, moment));
    assert_eq!(accepted, Ok(ana.me()));
    (ana.me(), ben.me())
}

#[test]
fn chats_continue_after_closing_the_app_and_files_show_nothing() {
    let relay = Relay::default();
    let folders = (Folder::new("ana"), Folder::new("ben"));
    let (ana, ben) = (
        App::start(&folders.0, &relay),
        App::start(&folders.1, &relay),
    );
    let (ana_id, ben_id) = introduce(&ana, &ben);
    ben.write(ana_id, "meet at the lighthouse");
    ana.wait(|ana| ana.allows(ben_id));
    ana.wait(|ana| {
        ana.messages(ben_id) == [(State::Received, "meet at the lighthouse".to_owned())]
    });
    ana.quit();

    ben.write(ana_id, "or at the harbour");
    ben.wait(|ben| {
        ben.messages(ana_id)
            .last()
            .is_some_and(|(state, _)| *state == State::Sent)
    });
    ben.quit();
    let ana = App::start(&folders.0, &relay);
    assert_eq!(ana.me(), ana_id);
    ana.wait(|ana| ana.messages(ben_id).len() == 2);
    ana.write(ben_id, "harbour is fine");
    ana.wait(|ana| {
        ana.messages(ben_id)
            .last()
            .is_some_and(|(state, _)| *state == State::Sent)
    });
    ana.quit();
    let ben = App::start(&folders.1, &relay);
    ben.wait(|ben| {
        ben.messages(ana_id).last() == Some(&(State::Received, "harbour is fine".to_owned()))
    });
    ben.quit();

    check_files(&folders.0, [ana_id, ben_id]);
    check_files(&folders.1, [ana_id, ben_id]);
}

/// With real encryption, and both apps closed on the way.
#[test]
fn a_picture_arrives_although_both_apps_are_closed_in_between() {
    let relay = Relay::default();
    let folders = (Folder::new("sends"), Folder::new("receives"));
    let start = || {
        let start = |folder| App::start(folder, &relay);
        (start(&folders.0), start(&folders.1))
    };
    let (ana, ben) = start();
    let (ana_id, ben_id) = introduce(&ana, &ben);
    ana.wait(|ana| ana.allows(ben_id));
    let picture = b"lighthouse".repeat(MAX_ATTACHMENT / 10);
    let sent = ana
        .device
        .act(|client, moment| client.attach(ben_id, Media::Picture, &picture, moment));
    sent.expect("it is not too large");
    ben.wait(|ben| ben.pieces(ana_id) > 0);
    ana.quit();
    ben.quit();

    let (ana, ben) = start();
    ben.wait(|ben| ben.pieces(ana_id) == 16);
    let last = ben.device.act(|client, _| {
        let message = client.contacts()[&ana_id].messages.last();
        message.map(|message| message.id)
    });
    // Read from the disk, as when it is shown (ADR-0057).
    let shown = ben.device.reader().read(ana_id, last.expect("it arrived"));
    assert!(shown == Some(picture), "it is the same picture");
    ana.wait(|ana| {
        ana.messages(ben_id)
            .last()
            .is_some_and(|(state, _)| *state == State::Sent)
    });
    ana.quit();
    ben.quit();
    check_files(&folders.0, [ana_id, ben_id]);
    check_files(&folders.1, [ana_id, ben_id]);
}

#[test]
fn a_wrong_passphrase_changes_nothing() {
    let folder = Folder::new("wrong");
    let short = open(&folder.0, "short", &Relay::default()).err();
    let refused = |error| Some(OpenError::Locked(error));
    assert_eq!(
        short,
        refused(alkanet_crypto_core::CryptoError::ShortPassphrase)
    );
    let relay = Relay::default();
    let app = App::start(&folder, &relay);
    let me = app.me();
    app.quit();
    let wrong = open(&folder.0, "another passphrase", &relay).err();
    assert_eq!(wrong, refused(alkanet_crypto_core::CryptoError::Invalid));
    assert_eq!(App::start(&folder, &relay).me(), me);
}
