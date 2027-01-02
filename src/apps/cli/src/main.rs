// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A command-line client. It reads commands from standard input, and prints one line for each event.

mod command;
mod introducing;
mod joining;
mod naming;
mod news;
mod obey;
mod phrase;
mod public;
mod route;
mod saved;

use crate::command::Command;
use crate::news::News;
use crate::obey::obey;
use crate::phrase::Guard;
use crate::saved::Opened;
use alkanet_crypto_signal::{SignalSessions, SystemRandom};
use alkanet_messaging_core::{Client, NotSaved, Profile, Store};
use alkanet_messaging_driver::{Device, Surroundings};
use alkanet_routes_core::Mode;
use alkanet_routes_tor::Tor;
use std::env;
use std::io::{self, BufRead};
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use zeroize::Zeroizing;

const NOTICE: &str = "\
note: this is a test version that nobody outside has reviewed. Do not rely on it.
note: without a folder, nothing is saved. Your identity and messages are then gone when you quit.";

enum Input {
    Line(String),
    Changed,
    End,
}

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let (name, relay, folder) = match arguments.as_slice() {
        [name, relay] => (name, relay, None),
        [name, relay, folder] => (name, relay, Some(Path::new(folder))),
        _ => {
            eprintln!("usage: alkanet-cli <name> <relay or invite> [folder for saved chats]");
            return ExitCode::FAILURE;
        }
    };
    let fresh = match fresh(name, relay) {
        Ok(fresh) => fresh,
        Err(problem) => {
            eprintln!("{problem}");
            return ExitCode::FAILURE;
        }
    };
    println!("{NOTICE}\n{}\n{}", command::HELP, public::HELP);
    match saved::open(folder, fresh) {
        Ok(Opened {
            store,
            mut client,
            guard,
            is_new,
        }) => {
            println!("opened {}", client.profile().name);
            println!("note: {}", about(Mode::for_relay(&client.profile().relay)));
            // Without a folder the account is gone at the end, so it needs no phrase on paper.
            if guard.is_some() && is_new {
                let mut lines = io::stdin().lock().lines().map_while(Result::ok);
                let mut next = || lines.next().map(Zeroizing::new);
                let _ = phrase::show(&mut client, &mut next, &mut io::stdout());
            }
            if guard.is_some() && client.phrase_pending() {
                println!("{}", phrase::REMINDER);
            }
            run(store, client, folder, guard.as_ref());
            ExitCode::SUCCESS
        }
        Err(error) => {
            println!("error {error:?}");
            ExitCode::FAILURE
        }
    }
}

/// A new identity at a relay, or at the relay of an invite, which then asks its author at once.
fn fresh(name: &str, relay: &str) -> Result<Client<SignalSessions>, String> {
    if joining::is_invite(relay) {
        let client = joining::join(name, relay)?;
        println!(
            "note: you use the relay of whoever invited you, and call them {}. It cannot read your messages.",
            joining::INVITER
        );
        return Ok(client);
    }
    if alkanet_routes_core::key(relay).is_none() {
        return Err(
            "the relay needs its key: host:port#key. A relay prints this when it starts."
                .to_owned(),
        );
    }
    let (name, relay) = (name.to_owned(), relay.to_owned());
    Ok(saved::new(Profile { name, relay }))
}

fn run(
    store: Box<dyn Store + Send>,
    client: Client<SignalSessions>,
    folder: Option<&Path>,
    guard: Option<&Guard>,
) {
    let (sender, inputs) = channel();
    let changed = sender.clone();
    let tor = Arc::new(route::tor(folder));
    let used = Arc::clone(&tor);
    let surroundings = Surroundings {
        random: Box::new(SystemRandom),
        store,
        routes: vec![Mode::Fast, Mode::Private],
        connection: Box::new(move |request| route::send(request, &used)),
        changed: Box::new(move || drop(changed.send(Input::Changed))),
    };
    let device = Device::start(client, surroundings);
    thread::spawn(move || read_lines(&sender));
    let mut news = News::default();
    let mut tor_was_running = true;
    for line in device.act(|client, _| news.since_last(client)) {
        println!("{line}");
    }
    for input in &inputs {
        match input {
            Input::Line(line) => match Command::parse(&line) {
                Some(Command::Quit) => return,
                Some(Command::Phrase) => {
                    if !again(&device, guard, &inputs) {
                        return;
                    }
                }
                Some(command) => println!("{}", obey(&device, &command)),
                None => println!("{}\n{}", command::HELP, public::HELP),
            },
            Input::Changed => {}
            Input::End => return,
        }
        for line in device.act(|client, _| news.since_last(client)) {
            println!("{line}");
        }
        if tor.is_running() != tor_was_running {
            tor_was_running = !tor_was_running;
            println!("{}", about_tor(&tor));
        }
        if let Some(NotSaved(reason)) = device.problem() {
            println!("error nothing is sent, because it cannot be saved: {reason}");
        }
    }
}

const fn about(mode: Mode) -> &'static str {
    match mode {
        Mode::Fast => "new contacts are reached directly, so relays see your IP address.",
        Mode::Private => {
            "new contacts are reached through Tor, so relays do not see your IP address."
        }
    }
}

fn about_tor(tor: &Tor) -> &'static str {
    if tor.is_running() {
        "tor answers"
    } else {
        "error Tor does not run on this computer, so private messages wait"
    }
}

/// Shows the phrase again after the passphrase. Returns `false` if the input ended meanwhile.
fn again(device: &Device<SignalSessions>, guard: Option<&Guard>, inputs: &Receiver<Input>) -> bool {
    let mut ended = false;
    let mut next = || loop {
        match inputs.recv() {
            Ok(Input::Line(line)) => return Some(Zeroizing::new(line)),
            Ok(Input::Changed) => {}
            Ok(Input::End) | Err(_) => {
                ended = true;
                return None;
            }
        }
    };
    let Some(guard) = guard else {
        println!("error without a folder, nothing is saved, so there is no phrase to write down");
        return true;
    };
    let mut out = io::stdout();
    if device.act(|client, _| client.phrase_pending()) {
        if guard.admits(&mut next, &mut out).unwrap_or(false) {
            let _ = phrase::show(&mut &*device, &mut next, &mut out);
        }
    } else {
        let _ = phrase::show(&mut &*device, &mut next, &mut out);
    }
    !ended
}

fn read_lines(sender: &Sender<Input>) {
    for line in io::stdin().lock().lines().map_while(Result::ok) {
        if sender.send(Input::Line(line)).is_err() {
            return;
        }
    }
    let _ = sender.send(Input::End);
}
