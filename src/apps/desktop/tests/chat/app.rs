// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! An app without a window, and a relay for it.

pub use crate::meeting::{ana_and_ben, become_contacts};
pub use crate::relay::{nowhere, start_relay};
use crate::voice::Microphone;
use alkanet_crypto_keychain::Keychain;
use alkanet_desktop::Equipment;
use alkanet_desktop::sound::Sounds;
use alkanet_messaging_ui::{Input, Screen, view};
use alkanet_pictures_helper::Helper;
use rune::{Env, Key, KeyEvent, Runtime, TextEdit};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

/// The smallest window that the app allows.
const WINDOW: (f32, f32) = (640.0, 420.0);
/// For everything that has to arrive, also on a slow computer.
const PATIENCE: Duration = Duration::from_secs(90);
pub const PASSPHRASE: &str = "seven quiet lanterns";

/// Decodes pictures as the app does. The app starts itself for this, but here that would be the tests.
fn helper() -> Helper {
    let program = env!("CARGO_BIN_EXE_alkanet").into();
    let patience = Duration::from_secs(60);
    Helper::new(
        program,
        [alkanet_desktop::decoding::ARGUMENT.into()],
        patience,
    )
}

/// An app that is used through its screen only.
pub struct App {
    /// Large, and some tests have three apps.
    pub runtime: Box<Runtime<Screen>>,
    news: Receiver<()>,
    pub folder: Arc<Folder>,
    window: (f32, f32),
    pub microphone: Microphone,
}

/// A folder that is deleted after the test, and the keychain of its computer, which is kept in memory.
pub struct Folder(pub PathBuf, pub Option<Keychain>);

impl Folder {
    pub fn new() -> Arc<Self> {
        Self::with(Some(Keychain::in_memory()))
    }

    pub fn with(keychain: Option<Keychain>) -> Arc<Self> {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let name = format!("alkanet-desktop-{}-{number}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&path);
        Arc::new(Self(path, keychain))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl App {
    pub fn start(name: &str, relay: &str) -> Self {
        let mut app = Self::open(Folder::new());
        app.runtime
            .update(|screen, _| screen.relay = TextEdit::default());
        app.fill("name", name);
        app.fill("relay", relay);
        app.fill("passphrase", PASSPHRASE);
        app.fill("repeated", PASSPHRASE);
        app.press("start");
        app
    }

    /// Opens the window, and stays on the first screen.
    pub fn open(folder: Arc<Folder>) -> Self {
        Self::open_with(folder, WINDOW)
    }

    pub fn open_with(folder: Arc<Folder>, window: (f32, f32)) -> Self {
        let microphone = Microphone::default();
        let sounds = microphone.sounds();
        let mut app = Self::with_sounds(folder, window, sounds);
        app.microphone = microphone;
        app
    }

    fn with_sounds(folder: Arc<Folder>, window: (f32, f32), sounds: Sounds) -> Self {
        let (sender, news) = channel();
        let changed = Arc::new(move || {
            let _ = sender.send(());
        });
        let env = Env {
            system_dark: true,
            scale: 1.0,
        };
        let helper = Some(helper());
        let keychain = folder.1.clone();
        let equipment = Equipment {
            helper,
            sounds,
            keychain,
        };
        let screen = alkanet_desktop::screen(changed, folder.0.clone(), equipment);
        let runtime = Box::new(Runtime::new(screen, view, window, env));
        Self {
            runtime,
            news,
            folder,
            window,
            microphone: Microphone::default(),
        }
    }

    /// Closes the window, and opens it again.
    pub fn restart(self) -> Self {
        let Self {
            runtime, folder, ..
        } = self;
        drop(runtime);
        Self::open(folder)
    }

    /// Closes the window, and opens the chats again on a computer with other sound.
    pub fn restart_with(self, sounds: Sounds) -> Self {
        let Self {
            runtime, folder, ..
        } = self;
        drop(runtime);
        let mut app = Self::with_sounds(folder, WINDOW, sounds);
        app.fill("passphrase", PASSPHRASE);
        app.press("start");
        app
    }

    /// Everything that the screen says is wrong.
    pub fn problem(&self) -> String {
        let screen = &self.runtime.state;
        let of_fields = Input::ALL
            .iter()
            .filter(|input| self.runtime.find(input.key()).is_some())
            .filter_map(|input| screen.problem_of(*input));
        let all: Vec<_> = screen
            .problem
            .clone()
            .into_iter()
            .chain(of_fields)
            .collect();
        all.join(" ")
    }

    pub fn draw(&mut self) {
        for _ in 0..30 {
            self.runtime.frame(1.0 / 30.0);
        }
    }

    pub fn press(&mut self, key: &str) {
        self.draw();
        self.scroll_to(key);
        let place = self.runtime.find(key);
        let (x, y) =
            place.unwrap_or_else(|| panic!("`{key}` is not on the screen: {}", self.seen()));
        assert!(
            (0.0..self.window.0).contains(&x) && (0.0..self.window.1).contains(&y),
            "`{key}` is outside the window, at {x}, {y}"
        );
        self.runtime.pointer_down(x, y);
        self.runtime.pointer_up(x, y);
        self.draw();
    }

    /// The first screen can be longer than a small window.
    fn scroll_to(&mut self, key: &str) {
        let (width, height) = self.window;
        for _ in 0..40 {
            let Some((_, y)) = self.runtime.find(key) else {
                return;
            };
            if (20.0..height - 20.0).contains(&y) {
                return;
            }
            let step = if y < 20.0 { 60.0 } else { -60.0 };
            self.runtime.wheel(width / 2.0, height / 2.0, step);
            self.draw();
        }
    }

    /// Opens the chat with this person.
    pub fn choose(&mut self, name: &str) {
        let chats = &self.runtime.state.chats;
        let chat = chats.iter().find(|chat| chat.name == name);
        let with = chat.expect("they are in the list").with;
        self.runtime.update(|screen, _| screen.open = Some(with));
        self.draw();
    }

    /// Presses this person in the list.
    pub fn open_from_list(&mut self, name: &str) {
        let mut chats = self.runtime.state.chats.iter();
        let index = chats.position(|chat| chat.name == name);
        self.press(&format!("contact-{}", index.expect("they are in the list")));
    }

    pub fn fill(&mut self, field: &str, content: &str) {
        self.press(field);
        self.runtime
            .key(KeyEvent::from(Key::Text(content.to_owned())));
        self.draw();
    }

    /// Replaces what is in a field.
    pub fn replace(&mut self, field: &str, content: &str, edit: fn(&mut Screen) -> &mut TextEdit) {
        self.runtime
            .update(|screen, _| *edit(screen) = TextEdit::default());
        if !content.is_empty() {
            self.fill(field, content);
        }
    }

    pub fn wait(&mut self, what: &str, reached: impl Fn(&Screen) -> bool) {
        let deadline = Instant::now() + PATIENCE;
        while !reached(&self.runtime.state) {
            self.hear(what, deadline);
        }
        self.draw();
    }

    /// Waits until something is on the screen.
    pub fn wait_for(&mut self, key: &str) {
        self.wait_to_see(key, |screen| screen.find(key).is_some());
    }

    /// Waits until the screen shows what is wanted.
    pub fn wait_to_see(&mut self, what: &str, reached: impl Fn(&Runtime<Screen>) -> bool) {
        let deadline = Instant::now() + PATIENCE;
        self.draw();
        while !reached(&self.runtime) {
            self.hear(what, deadline);
            self.draw();
        }
    }

    /// Waits for the next news. There is always some, because the relay is asked again and again, so only the
    /// deadline ends a wait for something that never comes.
    fn hear(&mut self, what: &str, deadline: Instant) {
        let left = deadline.saturating_duration_since(Instant::now());
        let news = self.news.recv_timeout(left);
        let is_late = left.is_zero() || news.is_err();
        assert!(!is_late, "still waiting for: {what}, {}", self.seen());
        self.runtime.update(|screen, _| {
            screen.refresh();
        });
    }

    /// Chooses a file for the open chat, as after the dialog of the system.
    pub fn attach(&mut self, name: &str, content: &[u8]) {
        let file = self.folder.0.join(name);
        std::fs::write(&file, content).expect("the folder of this app exists");
        self.runtime.update(|screen, _| {
            let open = screen.open.expect("a chat is open");
            screen.prepare(open, &file);
        });
        self.draw();
    }

    /// Chooses a file as our picture, as after the dialog of the system.
    pub fn choose_face(&mut self, name: &str, content: &[u8]) {
        let file = self.folder.0.join(name);
        std::fs::write(&file, content).expect("the folder of this app exists");
        self.runtime
            .update(|screen, _| screen.choose_own_face(&file));
        self.draw();
    }

    /// What a failed test needs to tell.
    pub fn seen(&self) -> String {
        let screen = &self.runtime.state;
        let chats = screen
            .chats
            .iter()
            .map(|chat| (&chat.name, chat.messages.len()));
        format!(
            "{:?}, problem {:?}, open {}, chats {:?}, refused by relays {}",
            screen.panel,
            screen.problem,
            screen.open.is_some(),
            chats.collect::<Vec<_>>(),
            crate::relay::refused()
        )
    }

    pub fn texts(&self) -> Vec<String> {
        let chat = self.runtime.state.open_chat();
        let messages = chat.into_iter().flat_map(|chat| &chat.messages);
        messages.map(|message| message.text.clone()).collect()
    }
}
