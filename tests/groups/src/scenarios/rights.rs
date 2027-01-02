// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Who may do what, and forged changes: S3, S4, S13 and S15.

use crate::Action;
use crate::candidate::Candidate;
use crate::exam::group;
use crate::people::{ANA, BEN, CAI, DAN, EVE, FAY, GUS, HAL, IVY, Person, Role, STRANGER};
use crate::rules::Roles;
use crate::world::{Outcome, World, ensure};
use test_support::network::Conditions;
use test_support::random::Random;

const EVERYONE: [Person; 9] = [ANA, BEN, CAI, DAN, EVE, FAY, GUS, HAL, IVY];

/// Checks that every device of `people` sees `expected`.
fn unchanged<C: Candidate>(
    world: &World<C>,
    people: &[Person],
    expected: &Roles,
    after: &str,
) -> Outcome {
    let found = world.agree(people)?;
    ensure(found == *expected, || {
        format!("after {after}, the roles are {found:?}")
    })
}

/// S3. Each action the table forbids is refused by every device and changes nothing.
///
/// # Errors
/// If the candidate breaks the rule.
pub fn s3<C: Candidate>(seed: u64, conditions: Conditions) -> Outcome {
    let roles = [
        (ANA, Role::Owner),
        (BEN, Role::Owner),
        (CAI, Role::Admin),
        (DAN, Role::Admin),
        (EVE, Role::Moderator),
        (FAY, Role::Moderator),
        (GUS, Role::Member),
        (HAL, Role::Member),
    ];
    let mut world = group::<C>(seed, conditions, &roles, &[IVY])?;
    let before = world.agree(&EVERYONE[..8])?;
    let forbidden = [
        (EVE, Action::Add(IVY)),
        (GUS, Action::Remove(HAL)),
        (EVE, Action::Remove(FAY)),
        (EVE, Action::Promote(GUS, Role::Moderator)),
        (CAI, Action::Promote(GUS, Role::Admin)),
        (CAI, Action::Remove(DAN)),
        (CAI, Action::Demote(DAN, Role::Member)),
        (CAI, Action::Remove(ANA)),
        (CAI, Action::Promote(GUS, Role::Owner)),
        (ANA, Action::Remove(BEN)),
        (GUS, Action::Promote(GUS, Role::Admin)),
        (IVY, Action::Add(IVY)),
    ];
    for (author, action) in &forbidden {
        world.change(&[*author], action);
    }
    world.settle()?;
    unchanged(&world, &EVERYONE[..8], &before, "forbidden actions")
}

/// S4. One owner cannot remove an owner. Two other owners can. With two owners nobody can.
///
/// # Errors
/// If the candidate breaks the rule.
pub fn s4<C: Candidate>(seed: u64, conditions: Conditions) -> Outcome {
    let three = [(ANA, Role::Owner), (BEN, Role::Owner), (CAI, Role::Owner)];
    let mut world = group::<C>(seed, conditions, &three, &[])?;
    let before = world.agree(&[ANA, BEN, CAI])?;
    world.change(&[ANA], &Action::Remove(CAI));
    world.settle()?;
    unchanged(
        &world,
        &[ANA, BEN, CAI],
        &before,
        "one owner removed another",
    )?;
    world.change(&[ANA, BEN], &Action::Remove(CAI));
    world.settle()?;
    let after: Roles = three[..2].iter().copied().collect();
    unchanged(
        &world,
        &[ANA, BEN, CAI],
        &after,
        "two owners removed a third",
    )?;
    world.change(&[ANA], &Action::Remove(BEN));
    world.change(&[ANA, BEN], &Action::Remove(BEN));
    world.settle()?;
    unchanged(
        &world,
        &[ANA, BEN],
        &after,
        "one of two owners removed the other",
    )
}

/// S13. Changes by an unknown signer, with changed bytes, or sent again, are refused.
///
/// # Errors
/// If the candidate breaks the rule.
pub fn s13<C: Candidate>(seed: u64, conditions: Conditions) -> Outcome {
    let roles = [(ANA, Role::Owner), (BEN, Role::Admin), (CAI, Role::Member)];
    let mut world = group::<C>(seed, conditions, &roles, &[EVE])?;
    world.watch(STRANGER);
    world.write(ANA, "so that the stranger learns the group");
    world.settle()?;
    let before = world.agree(&[ANA, BEN, CAI])?;
    let strangers = world.draft(&[STRANGER], &Action::Add(STRANGER));
    world.inject(STRANGER, &strangers);
    let mut changed = world.draft(&[BEN], &Action::Add(EVE));
    let place = usize::try_from(Random::new(seed).below(changed.len() as u64)).unwrap_or(0);
    changed[place] ^= 0x01;
    world.inject(STRANGER, &changed);
    world.settle()?;
    unchanged(&world, &[ANA, BEN, CAI], &before, "forged changes")?;
    let removal = world.draft(&[BEN], &Action::Remove(CAI));
    world.publish(BEN, &removal);
    world.settle()?;
    world.change(&[ANA], &Action::Add(CAI));
    world.settle()?;
    world.inject(STRANGER, &removal);
    world.settle()?;
    unchanged(
        &world,
        &[ANA, BEN, CAI],
        &before,
        "a removal was sent again",
    )
}

/// S15. With two owners or more, one owner alone cannot make an owner, so one stolen owner device cannot
/// make puppet owners and remove the others.
///
/// # Errors
/// If the candidate breaks the rule.
pub fn s15<C: Candidate>(seed: u64, conditions: Conditions) -> Outcome {
    let two = [(ANA, Role::Owner), (BEN, Role::Owner), (CAI, Role::Member)];
    let mut world = group::<C>(seed, conditions, &two, &[])?;
    let before = world.agree(&[ANA, BEN, CAI])?;
    world.change(&[ANA], &Action::Promote(CAI, Role::Owner));
    world.settle()?;
    unchanged(
        &world,
        &[ANA, BEN, CAI],
        &before,
        "one of two owners made an owner",
    )?;
    world.change(&[ANA, BEN], &Action::Promote(CAI, Role::Owner));
    world.settle()?;
    let three: Roles = [(ANA, Role::Owner), (BEN, Role::Owner), (CAI, Role::Owner)]
        .into_iter()
        .collect();
    unchanged(&world, &[ANA, BEN, CAI], &three, "two owners made an owner")?;
    let mut alone = group::<C>(
        seed,
        conditions,
        &[(ANA, Role::Owner), (BEN, Role::Member)],
        &[],
    )?;
    alone.change(&[ANA], &Action::Promote(BEN, Role::Owner));
    alone.settle()?;
    let both: Roles = [(ANA, Role::Owner), (BEN, Role::Owner)]
        .into_iter()
        .collect();
    unchanged(&alone, &[ANA, BEN], &both, "a lone owner made an owner")?;
    takeover::<C>(seed, conditions)
}

/// Ana's device is stolen. Its thief makes Dan and Eve owners, and has them remove Ben and Cai.
fn takeover<C: Candidate>(seed: u64, conditions: Conditions) -> Outcome {
    let roles = [
        (ANA, Role::Owner),
        (BEN, Role::Owner),
        (CAI, Role::Owner),
        (DAN, Role::Member),
        (EVE, Role::Member),
    ];
    let mut world = group::<C>(seed, conditions, &roles, &[])?;
    let before = world.agree(&[ANA, BEN, CAI, DAN, EVE])?;
    world.change(&[ANA], &Action::Promote(DAN, Role::Owner));
    world.change(&[ANA], &Action::Promote(EVE, Role::Owner));
    world.settle()?;
    world.change(&[DAN, EVE], &Action::Remove(BEN));
    world.change(&[DAN, EVE], &Action::Remove(CAI));
    world.change(&[ANA, DAN], &Action::Remove(BEN));
    world.settle()?;
    unchanged(&world, &[ANA, BEN, CAI, DAN, EVE], &before, "a takeover")
}
