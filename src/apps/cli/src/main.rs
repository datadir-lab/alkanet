// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A command-line client. It reads commands from standard input, and prints one line for each event.

mod command;
mod news;
mod route;
mod saved;

use crate::command::Command;
use crate::news::News;
use alkanet_crypto_core::Identity;
use alkanet_crypto_signal::{SignalSessions, SystemRandom};
use alkanet_identity_core::Invite;
use alkanet_messaging_core::{Client, CommandError, NotSaved, Obstacle, Profile, Store};
use alkanet_messaging_driver::{Device, Surroundings};
use alkanet_routes_core::Mode;
use alkanet_routes_tor::Tor;
use std::env;
use std::io::{self, BufRead};
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::thread;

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
            eprintln!("usage: alkanet-cli <name> <relay> [folder for saved chats]");
            return ExitCode::FAILURE;
        }
    };
    if alkanet_routes_core::key(relay).is_none() {
        eprintln!("the relay needs its key: host:port#key. A relay prints this when it starts.");
        return ExitCode::FAILURE;
    }
    println!("{NOTICE}\n{}", command::HELP);
    let profile = Profile {
        name: name.clone(),
        relay: relay.clone(),
    };
    match saved::open(folder, profile) {
        Ok((store, client)) => {
            println!("opened {}", client.profile().name);
            println!("note: {}", about(Mode::for_relay(&client.profile().relay)));
            run(store, client, folder);
            ExitCode::SUCCESS
        }
        Err(error) => {
            println!("error {error:?}");
            ExitCode::FAILURE
        }
    }
}

fn run(store: Box<dyn Store + Send>, client: Client<SignalSessions>, folder: Option<&Path>) {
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
    for line in device.act(|client, _| news.since_last(client.contacts())) {
        println!("{line}");
    }
    for input in inputs {
        match input {
            Input::Line(line) => match Command::parse(&line) {
                Some(Command::Quit) => return,
                Some(command) => println!("{}", obey(&device, &command)),
                None => println!("{}", command::HELP),
            },
            Input::Changed => {}
            Input::End => return,
        }
        for line in device.act(|client, _| news.since_last(client.contacts())) {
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

fn set_mode(device: &Device<SignalSessions>, name: &str, with: Identity, mode: Mode) -> String {
    let result = device.act(|client, _| {
        client.set_mode(with, mode)?;
        Ok::<_, CommandError>(client.obstacle(with))
    });
    match result {
        Ok(None) => format!("mode {name} {mode:?}"),
        Ok(Some(Obstacle::TheirRelay)) => {
            format!("mode {name} {mode:?}, but messages wait: their relay has no onion address")
        }
        Ok(Some(Obstacle::OurRelay)) => {
            format!("mode {name} {mode:?}, but nothing arrives: your relay has no onion address")
        }
        Err(error) => format!("error {error:?}"),
    }
}

fn read_lines(sender: &Sender<Input>) {
    for line in io::stdin().lock().lines().map_while(Result::ok) {
        if sender.send(Input::Line(line)).is_err() {
            return;
        }
    }
    let _ = sender.send(Input::End);
}

fn obey(device: &Device<SignalSessions>, command: &Command) -> String {
    match command {
        Command::Invite => match device.act(Client::invite) {
            Ok(invite) => format!("invite {}", invite.to_text()),
            Err(error) => format!("error {error:?}"),
        },
        Command::Accept { name, invite } => {
            let Ok(invite) = Invite::from_text(invite) else {
                return "error this is not an invite".to_owned();
            };
            match device.act(|client, moment| client.accept(&invite, name, moment)) {
                Ok(_) => format!("accepted {name}"),
                Err(error) => format!("error {error:?}"),
            }
        }
        Command::Send { name, text } => with_contact(device, name, |identity| {
            let written = device.act(|client, moment| client.write(identity, text, moment));
            written.map_or_else(|error| format!("error {error:?}"), |_| "written".to_owned())
        }),
        Command::Mode { name, mode } => with_contact(device, name, |identity| {
            set_mode(device, name, identity, *mode)
        }),
        Command::Safety { name } => with_contact(device, name, |identity| {
            let number = device.act(|client, _| client.safety_number(identity));
            number.map_or_else(
                |error| match error {
                    CommandError::Unconfirmed => {
                        format!("error {name} has not answered yet, so there is nothing to compare")
                    }
                    error => format!("error {error:?}"),
                },
                |number| format!("safety {number}"),
            )
        }),
        Command::Delete { name } => with_contact(device, name, |identity| {
            let deleted = device.act(|client, _| client.forget(identity));
            deleted.map_or_else(
                |error| format!("error {error:?}"),
                |()| format!("deleted {name}"),
            )
        }),
        Command::Quit => String::new(),
    }
}

/// Runs `action` if exactly one contact has this name. People choose their names, so two can be equal.
fn with_contact(
    device: &Device<SignalSessions>,
    name: &str,
    action: impl FnOnce(Identity) -> String,
) -> String {
    let found = device.act(|client, _| {
        let contacts = client.contacts().iter();
        let named = contacts.filter(|(_, contact)| contact.name == name);
        named.map(|(identity, _)| *identity).collect::<Vec<_>>()
    });
    match found.as_slice() {
        [identity] => action(*identity),
        [] => format!("error no contact is called {name}"),
        _ => format!("error several contacts are called {name}"),
    }
}
