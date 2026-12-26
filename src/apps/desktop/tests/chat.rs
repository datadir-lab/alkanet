// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Two desktop apps without windows, talking through a real relay on this computer.

use alkanet_messaging_ui::{Panel, Screen, view};
use alkanet_relays_core::{Limits, MAX_MESSAGE, Mailboxes};
use alkanet_routes_direct::{read, write};
use rune::{Env, Key, KeyEvent, Runtime};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::Duration;

/// The smallest window that the app allows.
const WINDOW: (f32, f32) = (640.0, 420.0);
const PASSPHRASE: &str = "seven quiet lanterns";

/// A relay that answers one connection after the other.
fn start_relay() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port is free");
    let address = listener
        .local_addr()
        .expect("it has an address")
        .to_string();
    thread::spawn(move || {
        let mut mailboxes = Mailboxes::new(Limits::default());
        for mut connection in listener.incoming().map_while(Result::ok) {
            if let Ok(request) = read(&mut connection, MAX_MESSAGE) {
                let _ = write(&mut connection, &mailboxes.answer(&request, 1));
            }
        }
    });
    address
}

/// An app that is used through its screen only.
struct App {
    runtime: Runtime<Screen>,
    news: Receiver<()>,
    folder: Arc<Folder>,
}

/// A folder that is deleted after the test.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Arc<Self> {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let name = format!("alkanet-desktop-{}-{number}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&path);
        Arc::new(Self(path))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl App {
    fn start(name: &str, relay: &str) -> Self {
        let mut app = Self::open(Folder::new());
        app.runtime
            .update(|screen, _| screen.relay = rune::TextEdit::default());
        app.fill("name", name);
        app.fill("relay", relay);
        app.fill("passphrase", PASSPHRASE);
        app.fill("repeated", PASSPHRASE);
        app.press("start");
        app
    }

    /// Opens the window, and stays on the first screen.
    fn open(folder: Arc<Folder>) -> Self {
        let (sender, news) = channel();
        let changed = Arc::new(move || {
            let _ = sender.send(());
        });
        let env = Env {
            system_dark: true,
            scale: 1.0,
        };
        let screen = alkanet_desktop::screen(changed, folder.0.clone());
        let runtime = Runtime::new(screen, view, WINDOW, env);
        Self {
            runtime,
            news,
            folder,
        }
    }

    /// Closes the window, and opens it again.
    fn restart(self) -> Self {
        let Self {
            runtime, folder, ..
        } = self;
        drop(runtime);
        Self::open(folder)
    }

    fn problem(&self) -> String {
        self.runtime.state.problem.clone().unwrap_or_default()
    }

    fn draw(&mut self) {
        for _ in 0..30 {
            self.runtime.frame(1.0 / 30.0);
        }
    }

    fn press(&mut self, key: &str) {
        self.draw();
        let place = self.runtime.find(key);
        let (x, y) =
            place.unwrap_or_else(|| panic!("`{key}` is not on the screen: {}", self.seen()));
        assert!(
            (0.0..WINDOW.0).contains(&x) && (0.0..WINDOW.1).contains(&y),
            "`{key}` is outside the window, at {x}, {y}"
        );
        self.runtime.pointer_down(x, y);
        self.runtime.pointer_up(x, y);
        self.draw();
    }

    fn fill(&mut self, field: &str, content: &str) {
        self.press(field);
        self.runtime
            .key(KeyEvent::from(Key::Text(content.to_owned())));
        self.draw();
    }

    fn wait(&mut self, what: &str, reached: impl Fn(&Screen) -> bool) {
        while !reached(&self.runtime.state) {
            let news = self.news.recv_timeout(Duration::from_secs(30));
            assert!(news.is_ok(), "still waiting for: {what}, {}", self.seen());
            self.runtime.update(|screen, _| {
                screen.refresh();
            });
        }
        self.draw();
    }

    /// What a failed test needs to tell.
    fn seen(&self) -> String {
        let screen = &self.runtime.state;
        let chats = screen
            .chats
            .iter()
            .map(|chat| (&chat.name, chat.messages.len()));
        format!(
            "{:?}, problem {:?}, open {}, chats {:?}",
            screen.panel,
            screen.problem,
            screen.open.is_some(),
            chats.collect::<Vec<_>>()
        )
    }

    fn texts(&self) -> Vec<String> {
        let chat = self.runtime.state.open_chat();
        let messages = chat.into_iter().flat_map(|chat| &chat.messages);
        messages.map(|message| message.text.clone()).collect()
    }
}

/// Ana and Ben, after Ben used Ana's invite.
fn ana_and_ben() -> (App, App) {
    let relay = start_relay();
    let (mut ana, mut ben) = (App::start("Ana", &relay), App::start("Ben", &relay));

    ana.press("invite");
    let Panel::NewInvite(invite) = ana.runtime.state.panel.clone() else {
        panic!("the invite is shown");
    };
    ana.press("done");
    ben.press("use-invite");
    ben.fill("contact-name", "Ana");
    ben.fill("invite-field", &invite);
    ben.press("add");
    ana.wait("Ben is a contact", |screen| screen.open_chat().is_some());
    (ana, ben)
}

#[test]
fn two_people_chat_through_the_screen() {
    let (mut ana, mut ben) = ana_and_ben();
    ben.fill("draft", "Hello Ana! 🌿");
    ben.press("send");
    assert_eq!(ben.runtime.state.draft.text, "", "the field is empty again");
    ana.wait("Ben's message", |screen| {
        !screen.chats[0].messages.is_empty()
    });
    assert_eq!(ana.texts(), ["Hello Ana! 🌿"]);

    ana.fill("draft", "Hi Ben");
    ana.runtime.key(KeyEvent::from(Key::Enter));
    ana.draw();
    ben.wait("Ana's answer", |screen| screen.chats[0].messages.len() == 2);
    assert_eq!(ben.texts(), ["Hello Ana! 🌿", "Hi Ben"]);
    assert!(
        ben.runtime.find("message-1").is_some(),
        "it is on the screen"
    );

    ana.press("compare");
    ben.press("compare");
    assert!(matches!(ana.runtime.state.panel, Panel::Safety(_)));
    assert_eq!(ana.runtime.state.panel, ben.runtime.state.panel);
}

#[test]
fn a_damaged_invite_is_explained_and_nothing_is_lost() {
    let mut ben = App::start("Ben", "127.0.0.1:1");
    ben.press("use-invite");
    ben.fill("contact-name", "Ana");
    ben.fill("invite-field", "alkanet:abc");
    ben.press("add");
    assert!(ben.problem().contains("not a complete invite"));
    assert_eq!(ben.runtime.state.contact_name.text, "Ana");
    assert!(ben.runtime.find("problem").is_some());
}

#[test]
fn starting_needs_a_name() {
    let app = App::start(" ", "127.0.0.1:1");
    assert!(!app.runtime.state.is_connected());
    assert!(app.runtime.find("problem").is_some());
}

#[test]
fn chats_are_locked_after_closing_and_deleted_chats_stay_away() {
    let (ana, mut ben) = ana_and_ben();
    ben.fill("draft", "remember this");
    ben.press("send");

    let mut ben = ben.restart();
    assert!(ben.runtime.find("name").is_none(), "only the passphrase");
    ben.fill("passphrase", "seven quiet lantern");
    ben.press("start");
    assert!(ben.problem().contains("does not open"), "{}", ben.seen());
    ben.fill("passphrase", "s");
    ben.press("start");
    assert!(ben.runtime.state.is_connected(), "{}", ben.seen());
    assert!(ben.runtime.state.passphrase.is_empty());
    assert_eq!(ben.texts(), ["remember this"]);

    ben.press("delete");
    ben.press("done");
    assert_eq!(ben.texts(), ["remember this"], "nothing was confirmed");
    ben.press("delete");
    ben.press("confirm-delete");
    assert_eq!(ben.runtime.state.chats, []);
    let mut ben = ben.restart();
    ben.fill("passphrase", PASSPHRASE);
    ben.press("start");
    assert!(ben.runtime.state.is_connected() && ben.runtime.state.chats.is_empty());
    drop(ana);
}

#[test]
fn a_new_passphrase_is_long_and_typed_twice() {
    let mut app = App::open(Folder::new());
    app.fill("name", "Ana");
    app.fill("passphrase", "too short");
    app.press("start");
    assert!(app.problem().contains("different"), "{}", app.seen());
    app.fill("repeated", "too short");
    app.press("start");
    assert!(app.problem().contains("12 characters"), "{}", app.seen());
    assert!(!app.runtime.state.is_connected());
}
