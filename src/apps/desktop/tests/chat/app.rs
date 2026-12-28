// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! An app without a window, and a relay for it.

pub use crate::relay::{nowhere, start_relay};
use alkanet_messaging_core::Standing;
use alkanet_messaging_ui::{Input, Panel, Screen, view};
use alkanet_pictures_helper::Helper;
use rune::{Env, Key, KeyEvent, Runtime, TextEdit};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

/// The smallest window that the app allows.
const WINDOW: (f32, f32) = (640.0, 420.0);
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
    folder: Arc<Folder>,
    window: (f32, f32),
}

/// A folder that is deleted after the test.
pub struct Folder(PathBuf);

impl Folder {
    pub fn new() -> Arc<Self> {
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
        let (sender, news) = channel();
        let changed = Arc::new(move || {
            let _ = sender.send(());
        });
        let env = Env {
            system_dark: true,
            scale: 1.0,
        };
        let screen = alkanet_desktop::screen(changed, folder.0.clone(), Some(helper()));
        let runtime = Box::new(Runtime::new(screen, view, window, env));
        Self {
            runtime,
            news,
            folder,
            window,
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
        while !reached(&self.runtime.state) {
            let news = self.news.recv_timeout(Duration::from_secs(30));
            assert!(news.is_ok(), "still waiting for: {what}, {}", self.seen());
            self.runtime.update(|screen, _| {
                screen.refresh();
            });
        }
        self.draw();
    }

    /// Waits until something is on the screen.
    pub fn wait_for(&mut self, key: &str) {
        self.draw();
        while self.runtime.find(key).is_none() {
            let news = self.news.recv_timeout(Duration::from_secs(60));
            assert!(news.is_ok(), "`{key}` does not appear, {}", self.seen());
            self.runtime.update(|screen, _| {
                screen.refresh();
            });
            self.draw();
        }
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

    /// What a failed test needs to tell.
    pub fn seen(&self) -> String {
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

    pub fn texts(&self) -> Vec<String> {
        let chat = self.runtime.state.open_chat();
        let messages = chat.into_iter().flat_map(|chat| &chat.messages);
        messages.map(|message| message.text.clone()).collect()
    }
}

/// Ana and Ben, after Ben used Ana's invite.
pub fn ana_and_ben() -> (App, App) {
    let relay = start_relay();
    let (mut ana, mut ben) = (App::start("Ana", &relay), App::start("Ben", &relay));
    become_contacts((&mut ana, "Ana"), (&mut ben, "Ben"));
    (ana, ben)
}

/// The second one uses an invite of the first one.
pub fn become_contacts((ana, ana_name): (&mut App, &str), (ben, ben_name): (&mut App, &str)) {
    let before = ana.runtime.state.chats.len();
    ana.press("new-chat");
    ana.press("invite");
    ana.fill("guest-name", ben_name);
    ana.press("make-invite");
    let Panel::NewInvite(invite) = ana.runtime.state.panel.clone() else {
        panic!("the invite is shown");
    };
    ana.press("done");
    ben.press("new-chat");
    ben.press("use-invite");
    ben.fill("contact-name", ana_name);
    ben.fill("invite-field", &invite);
    ben.press("add");
    ana.wait("someone used the invite", |screen| {
        screen.chats.len() > before
    });
    ana.choose(ben_name);
    ana.press("allow");
    ben.choose(ana_name);
    ben.wait("they know each other", |screen| {
        screen
            .open_chat()
            .is_some_and(|chat| chat.standing == Standing::Confirmed)
    });
}
