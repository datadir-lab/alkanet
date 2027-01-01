// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Decodes pictures in the background, one after the other, and keeps the last ones. See ADR-0041.

use crate::opening::Source;
use crate::running::Running;
use crate::{Changed, decoding};
use alkanet_envelope_core::{EventId, Media};
use alkanet_messaging_core::{Attachment, MAX_ATTACHMENT, Message};
use alkanet_messaging_ui::{Account, Album, ChatId, FaceChoice, Look, Size, tr};
use alkanet_pictures_core::{Pixels, Trouble};
use alkanet_pictures_helper::Helper;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

/// Old computers need a while for a large photo.
const PATIENCE: Duration = Duration::from_secs(30);
/// The largest file that we open.
pub(crate) const LARGEST_FILE: u64 = 60_000_000;
/// Decoded pictures that stay in memory. More than a chat shows at once.
pub(crate) const KEPT: usize = 48;
/// Twice the size in a chat, for sharp screens.
const IN_CHAT: u32 = 600;
const LARGE: u32 = 1600;

/// This program, started again.
#[must_use]
pub fn helper() -> Option<Helper> {
    Helper::own(decoding::ARGUMENT, PATIENCE).ok()
}

pub(crate) type Key = (ChatId, [u8; 16], Size);

pub(crate) type Job = Box<dyn FnOnce(Option<&Helper>) -> Look + Send>;

pub(crate) enum Task {
    /// Read in this thread, so that the screen does not wait for the disk (ADR-0054).
    Show(Key, Source),
    Prepare(u64, PathBuf),
    /// Our own picture, from a file (ADR-0062). The answer is kept under the key, if it is on the shelf.
    Run(Key, Job),
}

#[derive(Default)]
pub(crate) struct Shelf {
    pub(crate) looks: VecDeque<(Key, Look)>,
    chosen: Option<Chosen>,
    /// Counts the pictures that were chosen, so that a slow one cannot replace a newer one.
    choices: u64,
    /// What became of the file chosen last as our picture. Not among the looks, so that it is never pushed out.
    pub(crate) face_choice: Option<(Account, FaceChoice)>,
    /// Counts the files chosen as our picture, like `choices`.
    pub(crate) face_choices: u64,
    pub(crate) changes: u64,
}

struct Chosen {
    number: u64,
    look: Look,
    /// What is sent.
    encoded: Vec<u8>,
}

pub struct Pictures {
    pub(crate) shelf: Arc<Mutex<Shelf>>,
    pub(crate) tasks: Sender<Task>,
    can_show: bool,
}

pub(crate) fn open(shelf: &Mutex<Shelf>) -> MutexGuard<'_, Shelf> {
    shelf.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Pictures {
    pub fn start(helper: Option<Helper>, changed: Changed) -> Self {
        let shelf = Arc::new(Mutex::new(Shelf::default()));
        let can_show = helper.is_some();
        let (tasks, todo) = channel();
        let used = Arc::clone(&shelf);
        thread::spawn(move || {
            for task in todo {
                work(helper.as_ref(), &used, task);
                changed();
            }
        });
        Self {
            shelf,
            tasks,
            can_show,
        }
    }

    #[must_use]
    pub const fn can_show(&self) -> bool {
        self.can_show
    }

    /// Nothing stays of a message that is gone, whoever deleted it. Pictures of people belong to no message, so
    /// they stay until their chat is forgotten or newer pictures push them out.
    pub fn keep(&self, is_there: impl Fn(ChatId, EventId) -> bool) {
        let looks = &mut open(&self.shelf).looks;
        looks.retain(|((chat, message, size), _)| {
            *size == Size::Face || is_there(*chat, EventId(*message))
        });
    }

    /// Nothing of a deleted chat stays.
    pub fn forget(&self, chat: ChatId) {
        open(&self.shelf)
            .looks
            .retain(|((of, _, _), _)| *of != chat);
    }
}

fn work(helper: Option<&Helper>, shelf: &Mutex<Shelf>, task: Task) {
    let show = |picture, longest| {
        let helper = helper.ok_or(Trouble::Missing)?;
        helper
            .show(picture, longest)
            .map(|pixels| for_screen(&pixels))
    };
    match task {
        Task::Show(key, source) => {
            let longest = match key.2 {
                Size::InChat => IN_CHAT,
                Size::Large => LARGE,
                Size::Face => alkanet_pictures_core::PORTRAIT_SIDE,
            };
            let picture = source().ok_or(Trouble::Missing);
            let look = picture.and_then(|picture| show(picture, longest));
            let look = look.map_or_else(Look::Never, Look::Ready);
            let mut shelf = open(shelf);
            if let Some(place) = shelf.looks.iter_mut().find(|(other, _)| *other == key) {
                place.1 = look;
            }
            shelf.changes += 1;
        }
        Task::Run(key, job) => {
            let look = job(helper);
            let mut shelf = open(shelf);
            if let Some(place) = shelf.looks.iter_mut().find(|(other, _)| *other == key) {
                place.1 = look;
            }
            shelf.changes += 1;
        }
        Task::Prepare(number, file) => {
            let prepared = prepare(helper, &file).and_then(|encoded| {
                let pixels = show(encoded.clone(), LARGE)?;
                Ok((encoded, pixels))
            });
            let (encoded, look) = match prepared {
                Ok((encoded, pixels)) => (encoded, Look::Ready(pixels)),
                Err(trouble) => (Vec::new(), Look::Never(trouble)),
            };
            let mut shelf = open(shelf);
            shelf.changes += 1;
            if let Some(chosen) = shelf
                .chosen
                .as_mut()
                .filter(|chosen| chosen.number == number)
            {
                (chosen.encoded, chosen.look) = (encoded, look);
            }
        }
    }
}

fn prepare(helper: Option<&Helper>, file: &Path) -> Result<Vec<u8>, Trouble> {
    let content = alkanet_messaging_disk::read_chosen(file, LARGEST_FILE);
    let content = content
        .map_err(|_| Trouble::Broken)?
        .ok_or(Trouble::TooLarge)?;
    let most = u32::try_from(MAX_ATTACHMENT).unwrap_or(u32::MAX);
    helper.ok_or(Trouble::Missing)?.clean(content, most)
}

pub(crate) fn for_screen(pixels: &Pixels) -> rune::Pixels {
    let colours = pixels.rgb().as_chunks::<3>().0.iter();
    let rgba = colours.flat_map(|[red, green, blue]| [*red, *green, *blue, 255]);
    rune::Pixels::from_rgba(pixels.width(), pixels.height(), rgba.collect())
}

impl Running {
    /// The chosen picture, once it is ready and without what it said about its origin.
    pub(crate) fn chosen_bytes(&self) -> Option<Vec<u8>> {
        let kept = open(&self.pictures.shelf);
        let chosen = kept
            .chosen
            .as_ref()
            .filter(|chosen| !chosen.encoded.is_empty());
        chosen.map(|chosen| chosen.encoded.clone())
    }
}

impl Album for Running {
    fn look(&self, chat: ChatId, message: &Message, size: Size) -> Look {
        let key = (chat, message.id.0, size);
        let mut kept = open(&self.pictures.shelf);
        if let Some((_, look)) = kept.looks.iter().find(|(other, _)| *other == key) {
            return look.clone();
        }
        let is_whole = message
            .attachment
            .as_ref()
            .is_some_and(Attachment::is_whole);
        let source = is_whole.then(|| self.source(chat, message)).flatten();
        let task = source.map(|source| Task::Show(key, source));
        let is_started = task.is_some_and(|task| self.pictures.tasks.send(task).is_ok());
        if !is_started {
            return Look::Never(Trouble::Missing);
        }
        if size == Size::Large {
            // One is on the screen, and the others would only take memory.
            kept.looks
                .retain(|((_, _, other), _)| *other != Size::Large);
        }
        kept.looks.push_back((key, Look::Soon));
        if kept.looks.len() > KEPT {
            kept.looks.pop_front();
        }
        Look::Soon
    }

    fn looks(&self) -> u64 {
        open(&self.pictures.shelf).changes
    }

    fn choose(&mut self, file: &Path) {
        let mut kept = open(&self.pictures.shelf);
        kept.choices += 1;
        let number = kept.choices;
        let task = Task::Prepare(number, file.to_owned());
        let look = match self.pictures.tasks.send(task) {
            Ok(()) => Look::Soon,
            Err(_) => Look::Never(Trouble::Missing),
        };
        kept.chosen = Some(Chosen {
            number,
            look,
            encoded: Vec::new(),
        });
    }

    fn chosen(&self) -> Option<Look> {
        let kept = open(&self.pictures.shelf);
        kept.chosen.as_ref().map(|chosen| chosen.look.clone())
    }

    fn put_back(&mut self) {
        open(&self.pictures.shelf).chosen = None;
    }

    fn face(&self, chat: ChatId, given_at: u64) -> Option<Look> {
        self.face_of(chat, given_at)
    }

    fn own_face(&self, account: Account) -> Option<Look> {
        self.own_face_in(account)
    }

    fn picture_version(&self, account: Account) -> u64 {
        self.version_in(account)
    }

    fn choose_face(&mut self, account: Account, file: &Path) {
        self.choose_face_in(account, file);
    }

    fn face_choice(&self, account: Account) -> Option<FaceChoice> {
        let kept = open(&self.pictures.shelf);
        let (of, choice) = kept.face_choice?;
        (of == account).then_some(choice)
    }

    fn bytes(&self, chat: ChatId, message: &Message) -> Option<Vec<u8>> {
        self.source(chat, message)?()
    }

    fn send_chosen(&mut self, to: ChatId, is_once: bool) -> Result<(), String> {
        let encoded = match &open(&self.pictures.shelf).chosen {
            Some(chosen) if !chosen.encoded.is_empty() => chosen.encoded.clone(),
            _ => return Err(tr!("picture.preparing").to_owned()),
        };
        self.send_attachment(to, (Media::Picture, &encoded), is_once)
    }
}
