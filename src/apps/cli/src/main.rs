// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A command-line client. It reads commands from standard input, and prints one line for each event.

mod command;
mod news;
mod saved;

use crate::command::Command;
use crate::news::News;
use alkanet_crypto_core::Identity;
use alkanet_crypto_signal::{SignalSessions, SystemRandom};
use alkanet_identity_core::Invite;
use alkanet_messaging_core::{Client, CommandError, NotSaved, Profile, Store};
use alkanet_messaging_driver::{Device, Surroundings};
use alkanet_relays_core::MAX_MESSAGE;
use alkanet_routes_core::Mode;
use std::env;
use std::io::{self, BufRead};
use std::path::Path;
use std::process::ExitCode;
use std::sync::mpsc::{Sender, channel};
use std::thread;

const NOTICE: &str = "\
note: this is a test version that nobody outside has reviewed. Do not rely on it.
note: the route is direct, so relays see your IP address.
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
            eprintln!("usage: alkanet-cli <name> <relay host:port> [folder for saved chats]");
            return ExitCode::FAILURE;
        }
    };
    println!("{NOTICE}\n{}", command::HELP);
    let profile = Profile {
        name: name.clone(),
        relay: relay.clone(),
    };
    match saved::open(folder, profile) {
        Ok((store, client)) => {
            println!("opened {}", client.profile().name);
            run(store, client);
            ExitCode::SUCCESS
        }
        Err(error) => {
            println!("error {error:?}");
            ExitCode::FAILURE
        }
    }
}

fn run(store: Box<dyn Store + Send>, client: Client<SignalSessions>) {
    let (sender, inputs) = channel();
    let changed = sender.clone();
    let surroundings = Surroundings {
        random: Box::new(SystemRandom),
        store,
        routes: vec![Mode::Fast],
        connection: Box::new(|request| {
            alkanet_routes_direct::ask(&request.relay, &request.bytes, MAX_MESSAGE).ok()
        }),
        changed: Box::new(move || drop(changed.send(Input::Changed))),
    };
    let device = Device::start(client, surroundings);
    thread::spawn(move || read_lines(&sender));
    let mut news = News::default();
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
        if let Some(NotSaved(reason)) = device.problem() {
            println!("error nothing is sent, because it cannot be saved: {reason}");
        }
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
