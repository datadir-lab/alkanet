// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Changes that cross during a split: S5, S6, S7, S8, S11 and S12.

use crate::Action;
use crate::candidate::Candidate;
use crate::exam::{group, outside, reads};
use crate::people::{ANA, BEN, CAI, DAN, EVE, FAY, GUS, Role};
use crate::world::{Outcome, ensure};
use std::time::Duration;
use test_support::network::Conditions;

/// Time between changes that cross, so that the clocks of their authors differ.
const LATER: Duration = Duration::from_secs(60);

/// S5. One side removes Dan. On the other, Dan adds Eve and makes her a moderator, Eve removes Cai, and
/// both write. After healing, Dan and Eve are not members, Cai is, nothing they did during the split counts,
/// and neither reads what is sent then.
///
/// # Errors
/// If the candidate breaks the rule.
pub fn s5<C: Candidate>(seed: u64, conditions: Conditions) -> Outcome {
    let roles = [
        (ANA, Role::Owner),
        (BEN, Role::Admin),
        (CAI, Role::Member),
        (DAN, Role::Admin),
    ];
    let mut world = group::<C>(seed, conditions, &roles, &[EVE])?;
    world.watch(DAN);
    world.watch(EVE);
    world.split(&[&[ANA, BEN], &[CAI, DAN, EVE]]);
    world.change(&[DAN], &Action::Add(EVE));
    world.settle()?;
    world.change(&[DAN], &Action::Promote(EVE, Role::Moderator));
    world.settle()?;
    world.change(&[EVE], &Action::Remove(CAI));
    world.write(DAN, "Dan during the split");
    world.write(EVE, "Eve during the split");
    world.settle()?;
    world.pass(LATER);
    world.change(&[ANA], &Action::Remove(DAN));
    world.settle()?;
    world.heal();
    world.settle()?;
    world.write(ANA, "Ana after the split");
    world.write(CAI, "Cai after the split");
    world.settle()?;
    outside(&world, &[DAN, EVE], &[ANA, BEN, CAI, DAN, EVE])?;
    let members = world.agree(&[ANA, BEN, CAI])?;
    ensure(members.contains_key(&CAI), || {
        format!("a removal by someone Dan let in counted: {members:?}")
    })?;
    let after = ["Ana after the split", "Cai after the split"];
    let split = ["Dan during the split", "Eve during the split"];
    reads(&world, DAN, &[], &after)?;
    reads(&world, EVE, &[], &after)?;
    reads(&world, ANA, &["Cai after the split"], &split)?;
    reads(&world, BEN, &after, &split)?;
    reads(&world, CAI, &after, &split)
}

/// S6. Two pairs of owners remove one of each other at the same time. Both are removed, and their other
/// changes that the removals had not seen are void. Only owners can remove each other: the table lets
/// nobody else remove someone of their own role.
///
/// # Errors
/// If the candidate breaks the rule.
pub fn s6<C: Candidate>(seed: u64, conditions: Conditions) -> Outcome {
    let owners = [
        (ANA, Role::Owner),
        (BEN, Role::Owner),
        (CAI, Role::Owner),
        (DAN, Role::Owner),
        (EVE, Role::Member),
    ];
    let mut world = group::<C>(seed, conditions, &owners, &[FAY])?;
    let everyone = [ANA, BEN, CAI, DAN, EVE, FAY];
    world.split(&[&[ANA, CAI, EVE], &[BEN, DAN, FAY]]);
    world.change(&[ANA, CAI], &Action::Remove(BEN));
    world.change(&[BEN, DAN], &Action::Remove(ANA));
    world.change(&[BEN], &Action::Add(FAY));
    world.settle()?;
    world.heal();
    world.settle()?;
    outside(&world, &[ANA, BEN, FAY], &everyone)?;
    let roles = world.agree(&[CAI, DAN, EVE])?;
    ensure(
        roles.get(&CAI) == Some(&Role::Owner) && roles.get(&DAN) == Some(&Role::Owner),
        || format!("the owners who were not removed lost their role: {roles:?}"),
    )?;
    void_removals_cancel_nothing::<C>(seed, conditions)
}

/// Dan, removed during a split, lets Eve in as an admin, and Eve removes Fay. Fay removes Gus at the same
/// time. Eve's removal is void, so it cannot cancel Fay's: Gus is removed and Fay stays.
fn void_removals_cancel_nothing<C: Candidate>(seed: u64, conditions: Conditions) -> Outcome {
    let roles = [
        (ANA, Role::Owner),
        (BEN, Role::Owner),
        (CAI, Role::Owner),
        (DAN, Role::Owner),
        (FAY, Role::Moderator),
        (GUS, Role::Member),
    ];
    let mut world = group::<C>(seed, conditions, &roles, &[EVE])?;
    let everyone = [ANA, BEN, CAI, DAN, EVE, FAY, GUS];
    world.split(&[&[ANA, BEN, CAI, FAY, GUS], &[DAN, EVE]]);
    world.change(&[DAN], &Action::Add(EVE));
    world.settle()?;
    world.change(&[DAN], &Action::Promote(EVE, Role::Admin));
    world.settle()?;
    world.change(&[EVE], &Action::Remove(FAY));
    world.change(&[FAY], &Action::Remove(GUS));
    world.change(&[ANA, BEN], &Action::Remove(DAN));
    world.settle()?;
    world.heal();
    world.settle()?;
    outside(&world, &[DAN, EVE, GUS], &everyone)?;
    let roles = world.agree(&[ANA, BEN, CAI, FAY])?;
    ensure(roles.get(&FAY) == Some(&Role::Moderator), || {
        format!("a void removal counted: {roles:?}")
    })
}

/// S7. One person removes Ben while another promotes him. Ben is removed.
///
/// # Errors
/// If the candidate breaks the rule.
pub fn s7<C: Candidate>(seed: u64, conditions: Conditions) -> Outcome {
    let roles = [(ANA, Role::Owner), (BEN, Role::Member), (CAI, Role::Admin)];
    let mut world = group::<C>(seed, conditions, &roles, &[])?;
    world.split(&[&[ANA], &[BEN, CAI]]);
    world.change(&[ANA], &Action::Remove(BEN));
    world.settle()?;
    world.pass(LATER);
    world.change(&[CAI], &Action::Promote(BEN, Role::Moderator));
    world.settle()?;
    world.heal();
    world.settle()?;
    outside(&world, &[BEN], &[ANA, BEN, CAI])
}

/// S8. A removal and a re-add at the same time: Ben stays removed. A re-add after the removal brings him
/// back, and he reads nothing from the time away.
///
/// # Errors
/// If the candidate breaks the rule.
pub fn s8<C: Candidate>(seed: u64, conditions: Conditions) -> Outcome {
    let roles = [(ANA, Role::Owner), (BEN, Role::Member), (CAI, Role::Admin)];
    let mut world = group::<C>(seed, conditions, &roles, &[])?;
    world.watch(BEN);
    world.split(&[&[ANA], &[BEN, CAI]]);
    world.change(&[ANA], &Action::Remove(BEN));
    world.settle()?;
    world.pass(LATER);
    world.change(&[CAI], &Action::Remove(BEN));
    world.settle()?;
    world.pass(LATER);
    world.change(&[CAI], &Action::Add(BEN));
    world.settle()?;
    world.heal();
    world.settle()?;
    outside(&world, &[BEN], &[ANA, BEN, CAI])?;
    world.write(CAI, "while Ben was away");
    world.settle()?;
    world.change(&[ANA], &Action::Add(BEN));
    world.settle()?;
    world.write(ANA, "welcome back");
    world.settle()?;
    let roles = world.agree(&[ANA, BEN, CAI])?;
    ensure(roles.contains_key(&BEN), || {
        format!("a re-add after the removal did not count: {roles:?}")
    })?;
    reads(&world, BEN, &["welcome back"], &["while Ben was away"])
}

/// S11. A removed admin signs a change that refers to the state before the removal. It is void.
///
/// # Errors
/// If the candidate breaks the rule.
pub fn s11<C: Candidate>(seed: u64, conditions: Conditions) -> Outcome {
    let roles = [(ANA, Role::Owner), (BEN, Role::Admin), (CAI, Role::Member)];
    let mut world = group::<C>(seed, conditions, &roles, &[EVE])?;
    let backdated = world.draft(&[BEN], &Action::Add(EVE));
    world.change(&[ANA], &Action::Remove(BEN));
    world.settle()?;
    world.publish(BEN, &backdated);
    world.settle()?;
    outside(&world, &[BEN, EVE], &[ANA, BEN, CAI, EVE])
}

/// S12. All owners are removed by removals that cross. Everyone agrees, nobody can become owner, and texts
/// still work.
///
/// # Errors
/// If the candidate breaks the rule.
pub fn s12<C: Candidate>(seed: u64, conditions: Conditions) -> Outcome {
    let roles = [
        (ANA, Role::Owner),
        (BEN, Role::Owner),
        (CAI, Role::Owner),
        (DAN, Role::Owner),
        (EVE, Role::Admin),
        (FAY, Role::Member),
    ];
    let mut world = group::<C>(seed, conditions, &roles, &[])?;
    let everyone = [ANA, BEN, CAI, DAN, EVE, FAY];
    world.split(&[&[ANA, BEN, EVE], &[CAI, DAN, FAY]]);
    world.change(&[ANA, BEN], &Action::Remove(CAI));
    world.change(&[ANA, BEN], &Action::Remove(DAN));
    world.change(&[CAI, DAN], &Action::Remove(ANA));
    world.change(&[CAI, DAN], &Action::Remove(BEN));
    world.settle()?;
    world.heal();
    world.settle()?;
    outside(&world, &[ANA, BEN, CAI, DAN], &everyone)?;
    world.change(&[EVE], &Action::Promote(FAY, Role::Owner));
    world.change(&[EVE], &Action::Promote(EVE, Role::Owner));
    world.write(FAY, "still here");
    world.settle()?;
    let roles = world.agree(&everyone)?;
    ensure(!roles.values().any(|role| *role == Role::Owner), || {
        format!("someone became owner: {roles:?}")
    })?;
    reads(&world, EVE, &["still here"], &[])
}
