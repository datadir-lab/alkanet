// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Voice messages: recording one, listening to it before it is sent, and playing what arrived. See ADR-0042.

use crate::chats::Chat;
use crate::fields::wrong;
use crate::opening::{self, Once};
use crate::parts::{accent, note, round_button};
use crate::screen::Screen;
use crate::signs::{MICROPHONE, PAUSE, PLAY, SEND, STOP, TRASH, sign};
use crate::sound::{Draft, Playing, Sound, Speed};
use crate::tr;
use alkanet_envelope_core::EventId;
use alkanet_messaging_core::{Attachment, Message, Phase, State};
use rune::tok::{Theme, type_};
use rune::{Color, El, col, row, text};

impl Screen {
    fn record(&mut self) {
        let Some(to) = self.open else {
            return;
        };
        self.problem = None;
        self.attempt(|backend| backend.record(to));
        self.refresh();
    }

    fn act(&mut self, action: impl FnOnce(&mut dyn crate::Backend)) {
        if let Some(backend) = &mut self.backend {
            action(backend.as_mut());
        }
        self.refresh();
    }

    fn send_recording(&mut self) {
        self.problem = None;
        let is_once = self.once.voice;
        let sent = self.attempt(|backend| backend.send_recording(is_once));
        self.once.voice &= sent.is_none();
        self.refresh();
    }

    fn play(&mut self, message: Option<EventId>) {
        let found = message.and_then(|id| self.playable(id));
        if found.is_some() == message.is_some() {
            self.problem = None;
            let found = found.as_ref().map(|(chat, message)| (*chat, message));
            self.attempt(|backend| backend.play(found));
            self.refresh();
        }
    }

    /// The microphone is never on for a chat that nobody sees.
    pub(crate) fn hush(&mut self) {
        let is_elsewhere = |draft: &Draft| draft.is_recording && Some(draft.to) != self.open;
        if self.recording.as_ref().is_some_and(is_elsewhere) {
            self.act(|backend| backend.stop_recording());
        }
        // The same for a call: leaving its chat ends it.
        let talking =
            |chat: &&Chat| chat.call == Some(Phase::Running) && Some(chat.with) != self.open;
        let elsewhere: Vec<_> = self
            .chats
            .iter()
            .filter(talking)
            .map(|chat| chat.with)
            .collect();
        for with in elsewhere {
            self.act(|backend| backend.hang_up(with));
        }
    }
}

/// Instead of the button to send, while nothing is written.
pub fn microphone() -> El {
    sending_button("record", &MICROPHONE, tr!("voice.record")).on_press(Screen::record)
}

pub fn sending_button(key: &'static str, which: &'static rune::Icon, label: &'static str) -> El {
    row()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .w(40.0)
        .h(40.0)
        .center()
        .radius(20.0)
        .fill(accent())
        .press_scale(0.95)
        .child(sign(which, 20.0, Color::WHITE))
}

/// Takes the place of the text field.
pub fn recorder(screen: &Screen, draft: &Draft, theme: &Theme) -> El {
    let trash = round_button("discard", &TRASH, tr!("voice.discard"), theme)
        .w(40.0)
        .h(40.0)
        .radius(20.0)
        .on_press(|screen: &mut Screen| {
            screen.once.voice = false;
            screen.act(|backend| backend.discard());
        });
    let playing = screen.playing.filter(|now| now.sound == Sound::Draft);
    let control = if draft.is_recording {
        round_button("stop", &STOP, tr!("voice.stop"), theme)
            .on_press(|screen: &mut Screen| screen.act(|backend| backend.stop_recording()))
    } else {
        play_button("listen", playing, theme).on_press(|screen: &mut Screen| screen.play(None))
    };
    let inside = said(draft, playing, theme);
    let send =
        sending_button("send-recording", &SEND, tr!("chat.send")).on_press(Screen::send_recording);
    let toggle = |once: &mut Once| once.voice = !once.voice;
    let once = opening::choice("once-voice", screen.once.voice, toggle, theme);
    let line = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(trash)
        .child(inside)
        .child(control)
        .child(send);
    let above = col().w_full().gap(8.0).child(row().child(once));
    let above = if screen.once.voice {
        above.child(opening::limits(theme))
    } else {
        above
    };
    let all = col().w_full().px(16.0).py(12.0).gap(8.0);
    all.child(above).child(line)
}

/// The time and the loudness, and a red dot while the microphone is on.
fn said(draft: &Draft, playing: Option<Playing>, theme: &Theme) -> El {
    let inside = row()
        .key(if draft.is_recording {
            "recording"
        } else {
            "recorded"
        })
        .grow(1.0)
        .min_w(0.0)
        .h(40.0)
        .px(12.0)
        .gap(10.0)
        .center_y()
        .radius(20.0)
        .fill(theme.card)
        .border(
            1.0,
            if draft.is_recording {
                wrong()
            } else {
                theme.card_border
            },
        );
    let inside = if draft.is_recording {
        let dot = row()
            .role("image")
            .label(tr!("voice.recording"))
            .w(10.0)
            .h(10.0)
            .radius(5.0)
            .fill(wrong());
        inside.child(dot)
    } else {
        inside
    };
    let heard = playing.map_or(100, |now| now.percent);
    inside
        .child(clock(draft.seconds, theme.text))
        .child(bars(&draft.levels, heard, theme.text).grow(1.0))
}

/// What a bubble holds in the place of text.
pub fn in_chat(screen: &Screen, message: &Message, attachment: &Attachment, theme: &Theme) -> El {
    let (arrived, parts) = (attachment.arrived(), usize::from(attachment.parts()));
    let quiet = |why: String| row().px(8.0).py(4.0).w(240.0).child(note(why, theme));
    if arrived < parts {
        return quiet(tr!("voice.arriving", arrived = arrived, parts = parts));
    }
    let backend = screen.backend.as_ref();
    let line = backend.zip(screen.open);
    let line = line.and_then(|(backend, chat)| Some((chat, backend.line(chat, message)?)));
    let Some((chat, line)) = line else {
        return quiet(tr!("voice.never").to_owned());
    };
    let id = message.id;
    let playing = screen
        .playing
        .filter(|now| now.sound == Sound::Sent(chat, id));
    let colour = if message.state == State::Received {
        theme.text
    } else {
        Color::WHITE
    };
    let button = play_button("play", playing, theme)
        .on_press(move |screen: &mut Screen| screen.play(Some(id)));
    let heard = playing.map_or(100, |now| now.percent);
    let shown = row()
        .key("voice")
        .px(4.0)
        .py(4.0)
        .gap(10.0)
        .center_y()
        .child(button)
        .child(bars(&line.levels, heard, colour).w(128.0))
        .child(clock(line.seconds, colour));
    match playing {
        Some(now) => shown.child(speed_button(now.speed, colour)),
        None => shown,
    }
}

fn play_button(key: &'static str, playing: Option<Playing>, theme: &Theme) -> El {
    if playing.is_some_and(|now| now.is_running) {
        round_button(key, &PAUSE, tr!("voice.pause"), theme)
    } else {
        round_button(key, &PLAY, tr!("voice.play"), theme)
    }
}

fn speed_button(speed: Speed, colour: Color) -> El {
    row()
        .key("speed")
        .role("button")
        .label(tr!("voice.speed", speed = speed.label()))
        .focusable(true)
        .w(40.0)
        .h(28.0)
        .center()
        .radius(14.0)
        .border(1.0, colour)
        .on_press(move |screen: &mut Screen| {
            screen.act(|backend| backend.set_speed(speed.next()));
        })
        .child(text(speed.label()).font(type_::LABEL).color(colour))
}

/// Minutes and seconds.
fn clock(seconds: usize, colour: Color) -> El {
    text(format!("{}:{:02}", seconds / 60, seconds % 60))
        .font(type_::LABEL.lh(16.0))
        .color(colour)
}

/// The loudness of each part. What was not heard yet is paler.
fn bars(levels: &[u8], heard: u8, colour: Color) -> El {
    let count = levels.len().max(1);
    let bar = |(at, level): (usize, &u8)| {
        let is_heard = at * 100 < usize::from(heard) * count;
        row()
            .w(2.0)
            .h(3.0 + f32::from(*level) * 0.21)
            .radius(1.0)
            .fill(if is_heard { colour } else { colour.alpha(0.35) })
    };
    let bars = row().h(26.0).min_w(0.0).gap(2.0).center_y();
    levels.iter().enumerate().map(bar).fold(bars, El::child)
}
