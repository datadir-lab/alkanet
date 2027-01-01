// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A new identity that starts from an invite or a public address, at its relay. See ADR-0062.

use crate::saved;
use alkanet_crypto_signal::{SignalSessions, SystemRandom};
use alkanet_identity_core::{Invite, PublicAddress};
use alkanet_messaging_core::{Client, Names, Profile};
use alkanet_messaging_driver::now;

/// What the author of the invite is called, because the command line has no field for it.
pub const INVITER: &str = "inviter";

/// Whether an argument is an invite or a public address, rather than a relay.
pub fn is_invite(argument: &str) -> bool {
    argument.starts_with("alkanet:") || argument.starts_with("alkanet-public:")
}

/// A new identity at the relay of the invite, which has asked its author already. Nothing is saved yet, so a bad
/// invite leaves nothing behind.
///
/// # Errors
/// If the invite is damaged or too old, as a line to print.
pub fn join(name: &str, invite: &str) -> Result<Client<SignalSessions>, String> {
    let names = Names {
        theirs: INVITER,
        ours: name,
    };
    let profile = |relay: &str| Profile {
        name: name.to_owned(),
        relay: relay.to_owned(),
    };
    if let Ok(public) = PublicAddress::from_text(invite) {
        let mut client = saved::new(profile(&public.relay));
        client
            .search(&public, names)
            .map_err(|error| format!("error {error:?}"))?;
        return Ok(client);
    }
    let invite = Invite::from_text(invite).map_err(|_| "error BadInvite".to_owned())?;
    let mut client = saved::new(profile(&invite.relay));
    let accepted = client.accept(&invite, names, now(&mut SystemRandom));
    accepted.map_err(|error| format!("error {error:?}"))?;
    Ok(client)
}
