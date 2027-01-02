// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A narrow window, such as a phone, shows one screen at a time. See ADR-0039.

use crate::pretended::{Pretended, chat_id};
use crate::scene_start::chat;
use alkanet_messaging_ui::{Backend, Panel, Refusal, Screen, Start, on_key, view};
use rune::{Env, Key, KeyEvent, Runtime};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

const PHONES: [f32; 2] = [320.0, 411.0];
const HEIGHT: f32 = 780.0;

fn window(screen: Screen, size: (f32, f32)) -> Runtime<Screen> {
    let env = Env {
        system_dark: true,
        scale: 1.0,
    };
    let mut runtime = Runtime::new(screen, view, size, env);
    runtime.on_key = Some(on_key);
    settle(&mut runtime);
    runtime
}

fn settle(runtime: &mut Runtime<Screen>) {
    for _ in 0..3 {
        runtime.frame(1.0);
    }
}

/// The place of this pretended person in the list.
fn contact(runtime: &Runtime<Screen>, number: u8) -> String {
    let mut chats = runtime.state.chats.iter();
    let index = chats.position(|chat| chat.with == chat_id(number));
    format!("contact-{}", index.expect("they are listed"))
}

fn phone(width: f32) -> Runtime<Screen> {
    let mut screen = Screen::new(Box::new(|_| Ok(Box::new(Pretended::default()))), false, 12);
    chat(&mut screen);
    window(screen, (width, HEIGHT))
}

fn rect(runtime: &Runtime<Screen>, key: &str) -> Option<[f32; 4]> {
    let elements = runtime.elements().into_iter();
    let mut found = elements.filter(|element| element.key.as_deref() == Some(key));
    found
        .find(|element| !element.exiting)
        .map(|element| element.rect)
}

fn press(runtime: &mut Runtime<Screen>, key: &str) {
    runtime.click(key);
    settle(runtime);
}

/// Presses Escape, as Android's Back does, and returns whether it was taken.
fn escape(runtime: &mut Runtime<Screen>) -> bool {
    let mut taken = false;
    runtime.update(|screen, tx| taken = on_key(screen, &KeyEvent::from(Key::Escape), tx));
    settle(runtime);
    taken
}

fn is_inside(rect: [f32; 4], (top, bottom): (f32, f32), width: f32) -> bool {
    let [x, y, w, h] = rect;
    x >= 0.0 && x + w <= width + 0.5 && y >= top - 0.5 && y + h <= bottom + 0.5
}

#[test]
fn a_phone_first_shows_only_the_list_at_full_width() {
    for width in PHONES {
        let runtime = phone(width);
        let list = rect(&runtime, "contacts").expect("the list is shown");
        assert!(
            list[2] > width - 30.0,
            "the list is narrow at {width}: {list:?}"
        );
        for key in ["about", "draft", "open-name"] {
            assert!(rect(&runtime, key).is_none(), "`{key}` is drawn at {width}");
        }
    }
}

#[test]
fn a_pressed_chat_fills_the_phone_and_takes_text() {
    for width in PHONES {
        let mut runtime = phone(width);
        let first = contact(&runtime, 1);
        press(&mut runtime, &first);
        assert!(
            rect(&runtime, "contacts").is_none(),
            "the list is still drawn"
        );
        let draft = rect(&runtime, "draft").expect("the message field is shown");
        assert!(
            is_inside(draft, (0.0, HEIGHT), width),
            "{draft:?} at {width}"
        );
        press(&mut runtime, "draft");
        runtime.key(KeyEvent::from(Key::Text("hello".to_owned())));
        settle(&mut runtime);
        assert_eq!(runtime.state.draft.text, "hello", "at {width}");
    }
}

#[test]
fn the_arrow_and_escape_lead_from_the_chat_to_the_list() {
    let mut runtime = phone(411.0);
    let first = contact(&runtime, 1);
    press(&mut runtime, &first);
    press(&mut runtime, "back");
    assert!(rect(&runtime, "contacts").is_some(), "the list is back");
    assert!(!escape(&mut runtime), "Back on the list leaves the app");

    let first = contact(&runtime, 1);
    press(&mut runtime, &first);
    assert!(escape(&mut runtime), "Back on the chat is taken");
    assert!(rect(&runtime, "contacts").is_some(), "the list is back");
    assert!(rect(&runtime, "draft").is_none());
}

#[test]
fn escape_on_a_page_goes_where_its_arrow_goes() {
    let mut runtime = phone(411.0);
    let first = contact(&runtime, 1);
    press(&mut runtime, &first);
    press(&mut runtime, "about");
    runtime.update(|screen, _| screen.panel = Panel::Delete);
    settle(&mut runtime);
    assert_eq!(runtime.state.panel, Panel::Delete);
    assert!(escape(&mut runtime));
    assert_eq!(runtime.state.panel, Panel::About, "as the arrow does");
    press(&mut runtime, "back");
    assert_eq!(runtime.state.panel, Panel::Chat);
    assert!(
        rect(&runtime, "draft").is_some(),
        "back in the chat, not the list"
    );
}

/// ADR-0039: a message is read when its chat is open and the window has the focus.
#[test]
fn a_chat_is_not_read_while_only_the_list_is_seen() {
    let read = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&read);
    let connect = Box::new(move |_: &Start<'_>| -> Result<Box<dyn Backend>, Refusal> {
        let read = Arc::clone(&counted);
        Ok(Box::new(Pretended {
            read,
            ..Pretended::default()
        }))
    });
    let mut screen = Screen::new(connect, true, 12);
    let _ = screen.enter();
    // The chat with a new message, as `refresh` would open it at the start.
    screen.open = Some(chat_id(5));
    screen.refresh();
    let mut runtime = window(screen, (411.0, HEIGHT));
    runtime.state.refresh();
    runtime.update(|screen, _| screen.set_focused(true));
    settle(&mut runtime);
    assert_eq!(read.load(Ordering::Relaxed), 0, "nobody saw the chat");
    let news = contact(&runtime, 5);
    press(&mut runtime, &news);
    assert_eq!(read.load(Ordering::Relaxed), 1, "now it was seen");
}

#[test]
fn an_open_chat_stays_open_when_the_window_narrows_and_widens() {
    let mut screen = Screen::new(Box::new(|_| Ok(Box::new(Pretended::default()))), false, 12);
    chat(&mut screen);
    let mut runtime = window(screen, (920.0, 620.0));
    assert!(rect(&runtime, "contacts").is_some() && rect(&runtime, "draft").is_some());
    runtime.set_viewport((360.0, 620.0), 1.0);
    settle(&mut runtime);
    assert!(
        rect(&runtime, "contacts").is_none(),
        "the chat, not the list"
    );
    assert!(rect(&runtime, "draft").is_some());
    runtime.set_viewport((920.0, 620.0), 1.0);
    settle(&mut runtime);
    assert!(rect(&runtime, "contacts").is_some() && rect(&runtime, "draft").is_some());
    assert_eq!(runtime.state.open, Some(chat_id(1)));
}

#[test]
fn nothing_to_press_is_under_the_system_bars_or_the_keyboard() {
    let mut runtime = phone(411.0);
    runtime.set_safe_area([24.0, 0.0, 48.0, 0.0]);
    settle(&mut runtime);
    let bars = (24.0, HEIGHT - 48.0);
    for key in ["me", "find", "lock", "new-chat", "contact-0"] {
        let place = rect(&runtime, key).expect("it is on the list");
        assert!(
            is_inside(place, bars, 411.0),
            "`{key}` is under a bar: {place:?}"
        );
    }
    let first = contact(&runtime, 1);
    press(&mut runtime, &first);
    runtime.update(|screen, _| screen.draft = rune::TextEdit::new("hi"));
    settle(&mut runtime);
    for key in ["back", "about", "draft", "send"] {
        let place = rect(&runtime, key).expect("it is in the chat");
        assert!(
            is_inside(place, bars, 411.0),
            "`{key}` is under a bar: {place:?}"
        );
    }
    runtime.set_keyboard_inset(300.0);
    settle(&mut runtime);
    let draft = rect(&runtime, "draft").expect("the field is shown");
    assert!(is_inside(draft, (24.0, HEIGHT - 300.0), 411.0), "{draft:?}");
}

/// Otherwise the phone shows a page that points to a list that is not there.
#[test]
fn marking_a_chat_unread_on_a_phone_shows_the_list() {
    let mut screen = Screen::new(Box::new(|_| Ok(Box::new(Pretended::default()))), false, 12);
    chat(&mut screen);
    let mut runtime = window(screen, (411.0, 2400.0));
    let first = contact(&runtime, 1);
    press(&mut runtime, &first);
    press(&mut runtime, "about");
    press(&mut runtime, "mark-unread");
    assert!(rect(&runtime, "contacts").is_some(), "the list is shown");
    assert!(rect(&runtime, "away").is_none());
    assert!(!escape(&mut runtime), "Back on the list leaves the app");
}

#[test]
fn the_list_keeps_its_place_after_a_chat() {
    let size = (320.0, 300.0);
    let mut screen = Screen::new(Box::new(|_| Ok(Box::new(Pretended::default()))), false, 12);
    chat(&mut screen);
    let mut runtime = window(screen, size);
    let [x, y, w, h] = rect(&runtime, "contacts").expect("the list is shown");
    runtime.wheel(x + w / 2.0, y + h / 2.0, -120.0);
    settle(&mut runtime);
    let place = runtime.scroll_offset_f64("contacts").expect("it scrolls");
    assert!(place.1 > 10.0, "the list scrolled: {place:?}");
    let last = if rect(&runtime, "contact-5").is_some() {
        "contact-5"
    } else {
        "contact-4"
    };
    press(&mut runtime, last);
    assert!(rect(&runtime, "contacts").is_none(), "the chat is shown");
    press(&mut runtime, "back");
    assert_eq!(runtime.scroll_offset_f64("contacts"), Some(place));
}
