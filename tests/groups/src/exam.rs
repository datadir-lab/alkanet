// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Runs a scenario for many seeds and both kinds of network, and starts groups for scenarios.

use crate::Action;
use crate::candidate::Candidate;
use crate::people::{Person, Role};
use crate::world::{Outcome, World, ensure};
use std::collections::BTreeSet;
use test_support::network::Conditions;
use test_support::seeds::for_each_seed;

/// Seeds for each scenario in the gate. Longer runs belong to the nightly job.
pub const SEEDS: u64 = 6;

/// A scenario for one candidate.
pub type Scenario = fn(u64, Conditions) -> Outcome;

/// Runs `scenario` for every seed, on a perfect and on a poor network.
///
/// # Panics
/// If it fails, with the seed that repeats it.
pub fn exam(scenario: Scenario) {
    for_each_seed(SEEDS, |seed| {
        for conditions in [Conditions::PERFECT, Conditions::POOR] {
            if let Err(problem) = scenario(seed, conditions) {
                panic!("{problem}, with seed {seed} on {conditions:?}");
            }
        }
    });
}

/// A group whose first person is its first owner, with the roles given, and `others` outside it.
///
/// # Errors
/// If the devices do not agree on the roles given.
pub fn group<C: Candidate>(
    seed: u64,
    conditions: Conditions,
    roles: &[(Person, Role)],
    others: &[Person],
) -> Result<World<C>, String> {
    let people: Vec<Person> = roles
        .iter()
        .map(|(person, _)| *person)
        .chain(others.iter().copied())
        .collect();
    let mut world = World::new(seed, conditions, &people);
    let first = roles[0].0;
    world.create(first);
    for (person, _) in &roles[1..] {
        world.change(&[first], &Action::Add(*person));
    }
    let mut owners = vec![first];
    for (person, role) in &roles[1..] {
        if *role == Role::Owner {
            let signers = &owners[..owners.len().min(2)];
            world.change(signers, &Action::Promote(*person, Role::Owner));
            owners.push(*person);
        }
    }
    for (person, role) in &roles[1..] {
        if *role != Role::Owner && *role != Role::Member {
            world.change(&[first], &Action::Promote(*person, *role));
        }
    }
    world.settle()?;
    let expected = roles.iter().copied().collect();
    let members: Vec<Person> = roles.iter().map(|(person, _)| *person).collect();
    let found = world.agree(&members)?;
    ensure(found == expected, || {
        format!("the group started as {found:?}")
    })?;
    Ok(world)
}

/// Checks that `person` reads `allowed` and nothing in `forbidden`.
///
/// # Errors
/// If not.
pub fn reads<C: Candidate>(
    world: &World<C>,
    person: Person,
    allowed: &[&str],
    forbidden: &[&str],
) -> Outcome {
    let read = world.read(person);
    let missing: Vec<&&str> = allowed
        .iter()
        .filter(|text| !read.contains(**text))
        .collect();
    let leaked: Vec<&&str> = forbidden
        .iter()
        .filter(|text| read.contains(**text))
        .collect();
    ensure(missing.is_empty(), || {
        format!("{person:?} cannot read {missing:?}")
    })?;
    ensure(leaked.is_empty(), || format!("{person:?} reads {leaked:?}"))
}

/// Checks that none of `people` is a member on any of the devices of `everyone`.
///
/// # Errors
/// If one is.
pub fn outside<C: Candidate>(world: &World<C>, people: &[Person], everyone: &[Person]) -> Outcome {
    let roles = world.agree(everyone)?;
    let inside: BTreeSet<&Person> = people
        .iter()
        .filter(|person| roles.contains_key(person))
        .collect();
    ensure(inside.is_empty(), || {
        format!("{inside:?} are still members: {roles:?}")
    })
}
