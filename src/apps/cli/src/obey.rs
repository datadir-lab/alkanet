// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Does what a person typed, and says in one line what happened.

use crate::command::Command;
use alkanet_crypto_core::Identity;
use alkanet_crypto_signal::SignalSessions;
use alkanet_identity_core::Invite;
use alkanet_messaging_core::{Check, CommandError, Compared, Names, Obstacle, OpenInvite, Way};
use alkanet_messaging_driver::Device;
use alkanet_routes_core::Mode;

pub fn obey(device: &Device<SignalSessions>, command: &Command) -> String {
    match command {
        Command::Invite { name } => {
            match device.act(|client, moment| client.invite(name, moment)) {
                Ok(invite) => format!("invite {}", invite.to_text()),
                Err(error) => format!("error {error:?}"),
            }
        }
        Command::Invites => {
            let open = device.act(|client, _| client.open_invites());
            let names: Vec<_> = open.into_iter().map(unused).collect();
            format!("unused invites: {}", names.join(", "))
        }
        Command::Withdraw { name } => withdraw(device, name),
        Command::Allow { name } => with_contact(device, name, |identity| {
            let allowed = device.act(|client, moment| client.allow(identity, moment));
            said(allowed, format!("allowed {name}"))
        }),
        Command::Accept { name, invite, ours } => {
            accept(device, invite, Names { theirs: name, ours })
        }
        Command::Send { name, text } => with_contact(device, name, |identity| {
            let written = device.act(|client, moment| client.write(identity, text, moment));
            said(written, "written".to_owned())
        }),
        Command::Mode { name, mode } => with_contact(device, name, |identity| {
            set_mode(device, name, identity, *mode)
        }),
        Command::Code => match device.act(|client, _| client.code()) {
            Ok(code) => format!("code {code}"),
            Err(error) => format!("error {error:?}"),
        },
        Command::Check { name, way, code } => with_contact(device, name, |identity| {
            check(device, name, identity, (*way, code))
        }),
        Command::Naming(naming) => naming.obey(device),
        Command::Introducing(introducing) => introducing.obey(device),
        Command::Public(public) => public.obey(device),
        Command::Receipts { name, allowed } => with_contact(device, name, |identity| {
            let changed = device.act(|client, _| client.set_receipts(identity, *allowed));
            let word = if *allowed { "on" } else { "off" };
            said(changed, format!("receipts {name} {word}"))
        }),
        Command::Delete { name } => with_contact(device, name, |identity| {
            let deleted = device.act(|client, _| client.forget(identity));
            said(deleted, format!("deleted {name}"))
        }),
        Command::Relay { relay } => {
            let moved = device.act(|client, moment| client.move_relay(relay, moment));
            said(moved, format!("relay {relay}"))
        }
        Command::Moves => moves(device),
        Command::Quit => String::new(),
    }
}

fn accept(device: &Device<SignalSessions>, invite: &str, names: Names<'_>) -> String {
    let Ok(invite) = Invite::from_text(invite) else {
        return "error this is not an invite".to_owned();
    };
    let done = format!("accepted {}", names.theirs);
    said(
        device.act(|client, moment| client.accept(&invite, names, moment)),
        done,
    )
}

/// Says which contacts still write to an old relay after a move.
fn moves(device: &Device<SignalSessions>) -> String {
    device.act(|client, _| {
        let Some(moves) = client.moves() else {
            return "moved all contacts".to_owned();
        };
        let name = |identity: &Identity| client.contacts()[identity].name.clone();
        let waiting: Vec<String> = moves.waiting.iter().map(name).collect();
        let all = moves.moved.len() + moves.waiting.len();
        let moved = moves.moved.len();
        format!(
            "moved {moved} of {all} contacts, waiting for: {}",
            waiting.join(", ")
        )
    })
}

pub fn said<T>(result: Result<T, CommandError>, done: String) -> String {
    result.map_or_else(|error| format!("error {error:?}"), |_| done)
}

/// An invite that nobody has used yet.
fn unused(invite: OpenInvite) -> String {
    if invite.spoiled {
        format!("{} (damaged, make a new one)", invite.name)
    } else {
        invite.name
    }
}

fn check(
    device: &Device<SignalSessions>,
    name: &str,
    with: Identity,
    (way, code): (Way, &str),
) -> String {
    let compared = device.act(|client, moment| {
        let at = moment.now;
        client.compare(with, code, Check { way, at })
    });
    match compared {
        Ok(Compared::Same) => format!("checked {name}"),
        Ok(Compared::Different) => {
            format!(
                "different: this may not be {name}. Check every digit, and write nothing private"
            )
        }
        Ok(Compared::Incomplete) => "error a code has 30 digits".to_owned(),
        Ok(Compared::Own) => "error this is your own code".to_owned(),
        Ok(Compared::FromChat) => "error a code from a chat proves nothing".to_owned(),
        Ok(Compared::NotACode) => "error this is not a code".to_owned(),
        Err(CommandError::Unconfirmed) => {
            format!("error {name} has not answered yet, so there is nothing to compare")
        }
        Err(error) => format!("error {error:?}"),
    }
}

fn withdraw(device: &Device<SignalSessions>, name: &str) -> String {
    let withdrawn = device.act(|client, _| {
        let open = client.open_invites();
        let mut named = open.iter().filter(|invite| invite.name == name);
        let OpenInvite { address, .. } = named.next().ok_or(CommandError::UnknownInvite)?;
        client.withdraw(*address)
    });
    said(withdrawn, format!("withdrawn {name}"))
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

/// Runs `action` if exactly one contact has this name. People choose their names, so two can be equal.
pub fn with_contact(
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
