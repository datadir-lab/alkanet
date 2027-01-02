// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What went wrong, for people.

use alkanet_messaging_core::CommandError;
use alkanet_messaging_ui::tr;

pub fn explain(error: CommandError) -> String {
    let sentence = match error {
        CommandError::UnknownContact => tr!("error.unknown-contact"),
        CommandError::AlreadyKnown => tr!("error.already-known"),
        CommandError::Expired => tr!("error.expired"),
        CommandError::UnknownInvite => tr!("error.unknown-invite"),
        CommandError::NotAllowed => tr!("error.not-allowed"),
        CommandError::NotAccepted => tr!("error.not-accepted"),
        CommandError::NotSeparate => tr!("error.not-separate"),
        CommandError::BadInvite => tr!("error.bad-invite"),
        CommandError::Unconfirmed => {
            tr!("check.too-early")
        }
        // Only the test bed removes devices so far. Its own sentence comes with the screens for it.
        CommandError::NotPossible | CommandError::Removed => tr!("error.not-possible"),
        CommandError::Blocked => tr!("error.blocked"),
        CommandError::TooLong => tr!("error.too-long"),
        CommandError::Encryption(_) => tr!("error.encryption"),
    };
    sentence.to_owned()
}
