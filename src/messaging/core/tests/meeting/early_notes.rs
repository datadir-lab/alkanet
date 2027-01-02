// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What our own devices said about a message that did not arrive yet waits for it, but not without limit: at most
//! [`MAX_EARLY_NOTES`] per chat, for [`EARLY_NOTES_FOR`].

use crate::own_copies::shown;
use crate::own_notes::react;
use crate::people::*;
use crate::syncing::World;
use alkanet_envelope_core::{Envelope, EventId};
use alkanet_messaging_core::{EARLY_NOTES_FOR, MAX_EARLY_NOTES};

/// Ana writes these texts and reacts to each. The laptop gets the reactions first, then the texts.
fn reacted_before_written(
    world: &mut World,
    count: usize,
) -> (Vec<EventId>, Vec<Envelope>, Vec<Envelope>) {
    let ids: Vec<EventId> = (0..count)
        .map(|index| {
            world
                .ana
                .write(BEN, &format!("text {index}"))
                .expect("Ben is known")
        })
        .collect();
    let written = everything_sent(&mut world.ana);
    for id in &ids {
        react(&mut world.ana, *id, "❤️");
    }
    (ids, written, everything_sent(&mut world.ana))
}

/// Only so much leaves in one look.
fn everything_sent(someone: &mut Someone) -> Vec<Envelope> {
    let mut sent = Vec::new();
    loop {
        let more = someone.exchange(Vec::new());
        if more.is_empty() {
            return sent;
        }
        sent.extend(more);
    }
}

fn reacted(world: &World, ids: &[EventId]) -> usize {
    let on_laptop = ids.iter().map(|id| shown(&world.laptop, *id));
    on_laptop
        .filter(|message| message.notes.ours == "❤️")
        .count()
}

#[test]
fn at_most_a_hundred_early_notes_wait_in_a_chat() {
    let mut world = World::new();
    let (ids, written, notes) = reacted_before_written(&mut world, MAX_EARLY_NOTES + 1);
    world.laptop.exchange(notes);
    world.laptop.exchange(written);
    assert_eq!(
        reacted(&world, &ids),
        MAX_EARLY_NOTES,
        "the one too many is dropped"
    );
}

#[test]
fn an_early_note_is_dropped_after_thirty_days() {
    let mut world = World::new();
    let (old, old_written, old_notes) = reacted_before_written(&mut world, 1);
    world.laptop.exchange(old_notes);
    world.laptop.now += EARLY_NOTES_FOR;
    let (new, new_written, new_notes) = reacted_before_written(&mut world, 1);
    world.laptop.exchange(new_notes);
    world.laptop.exchange([old_written, new_written].concat());
    assert_eq!(reacted(&world, &old), 0, "it waited too long");
    assert_eq!(reacted(&world, &new), 1);
}
