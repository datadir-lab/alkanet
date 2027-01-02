// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Joining, leaving and being away: S1, S2, S9 and S10.

use crate::Action;
use crate::candidate::Candidate;
use crate::exam::{group, outside, reads};
use crate::people::{ANA, BEN, CAI, DAN, EVE, FAY, Role};
use crate::world::{Outcome, ensure};
use std::collections::BTreeSet;
use std::time::Duration;
use test_support::network::Conditions;

const DAY: Duration = Duration::from_hours(24);

/// S1. An added member reads texts sent after the add, and none from before.
///
/// # Errors
/// If the candidate breaks the rule.
pub fn s1<C: Candidate>(seed: u64, conditions: Conditions) -> Outcome {
    let mut world = group::<C>(
        seed,
        conditions,
        &[(ANA, Role::Owner), (BEN, Role::Member)],
        &[EVE],
    )?;
    world.watch(EVE);
    world.write(ANA, "before Eve");
    world.settle()?;
    world.change(&[ANA], &Action::Add(EVE));
    world.settle()?;
    world.write(BEN, "after Eve");
    world.settle()?;
    world.agree(&[ANA, BEN, EVE])?;
    reads(&world, EVE, &["after Eve"], &["before Eve"])?;
    reads(&world, BEN, &["before Eve", "after Eve"], &[])
}

/// S2. A removed member reads nothing sent after the removal, and others see who has not seen it yet.
///
/// # Errors
/// If the candidate breaks the rule.
pub fn s2<C: Candidate>(seed: u64, conditions: Conditions) -> Outcome {
    let roles = [(ANA, Role::Owner), (BEN, Role::Member), (CAI, Role::Member)];
    let mut world = group::<C>(seed, conditions, &roles, &[])?;
    world.watch(BEN);
    world.split(&[&[CAI], &[ANA, BEN]]);
    world.change(&[ANA], &Action::Remove(BEN));
    world.settle()?;
    let waiting = world.not_seen_removal(ANA);
    ensure(waiting == BTreeSet::from([CAI]), || {
        format!("Ana thinks {waiting:?} have not seen it")
    })?;
    world.write(ANA, "after Ben left");
    world.heal();
    world.settle()?;
    world.write(CAI, "later");
    world.settle()?;
    let waiting = world.not_seen_removal(ANA);
    ensure(waiting.is_empty(), || {
        format!("Ana still waits for {waiting:?}")
    })?;
    outside(&world, &[BEN], &[ANA, BEN, CAI])?;
    reads(&world, CAI, &["after Ben left"], &[])?;
    reads(&world, BEN, &[], &["after Ben left", "later"])
}

/// S9. A member is away for days while keys change several times, and reads what was sent meanwhile.
///
/// # Errors
/// If the candidate breaks the rule.
pub fn s9<C: Candidate>(seed: u64, conditions: Conditions) -> Outcome {
    let roles = [
        (ANA, Role::Owner),
        (BEN, Role::Member),
        (CAI, Role::Member),
        (DAN, Role::Member),
        (EVE, Role::Member),
    ];
    let mut world = group::<C>(seed, conditions, &roles, &[FAY])?;
    world.split(&[&[BEN], &[ANA, CAI, DAN, EVE, FAY]]);
    let changes = [Action::Remove(DAN), Action::Remove(EVE), Action::Add(FAY)];
    let texts = ["day one", "day two", "day three"];
    for (change, text) in changes.iter().zip(texts) {
        world.pass(DAY);
        world.change(&[ANA], change);
        world.settle()?;
        world.write(ANA, text);
        world.settle()?;
    }
    world.heal();
    world.settle()?;
    world.agree(&[ANA, BEN, CAI, FAY])?;
    reads(&world, BEN, &texts, &[])?;
    reads(&world, FAY, &["day three"], &["day one", "day two"])
}

/// S10. A member removed while away writes with what they knew. Nobody accepts it, and they learn it.
///
/// # Errors
/// If the candidate breaks the rule.
pub fn s10<C: Candidate>(seed: u64, conditions: Conditions) -> Outcome {
    let roles = [(ANA, Role::Owner), (BEN, Role::Member), (CAI, Role::Member)];
    let mut world = group::<C>(seed, conditions, &roles, &[])?;
    world.split(&[&[BEN], &[ANA, CAI]]);
    world.change(&[ANA], &Action::Remove(BEN));
    world.settle()?;
    world.write(BEN, "with old keys");
    world.heal();
    world.settle()?;
    outside(&world, &[BEN], &[ANA, BEN, CAI])?;
    reads(&world, ANA, &[], &["with old keys"])?;
    reads(&world, CAI, &[], &["with old keys"])
}
