// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! S14: random allowed changes across random splits end in the state of the reference model.

use crate::Action;
use crate::candidate::Candidate;
use crate::exam::group;
use crate::model::Reference;
use crate::people::{ANA, BEN, CAI, DAN, EVE, FAY, GUS, HAL, Person, Role};
use crate::rules::allowed;
use crate::world::{Outcome, World, ensure};
use test_support::network::Conditions;
use test_support::random::Random;

const PEOPLE: [Person; 8] = [ANA, BEN, CAI, DAN, EVE, FAY, GUS, HAL];
const STEPS: u64 = 8;
/// People who act in each step, before anyone hears of the others.
const ACTORS: u64 = 3;

fn pick<T: Clone>(random: &mut Random, items: &[T]) -> Option<T> {
    let count = u64::try_from(items.len()).ok().filter(|count| *count > 0)?;
    let place = usize::try_from(random.below(count)).ok()?;
    items.get(place).cloned()
}

/// An action that `author` may take on their own, as their device sees the group.
fn choose(random: &mut Random, model: &World<Reference>, author: Person) -> Option<Action> {
    let roles = model.roles(author);
    let mut actions = Vec::new();
    for person in PEOPLE {
        actions.push(Action::Add(person));
        actions.push(Action::Remove(person));
        for role in [Role::Member, Role::Moderator, Role::Admin, Role::Owner] {
            actions.push(Action::Promote(person, role));
            actions.push(Action::Demote(person, role));
        }
    }
    let possible: Vec<Action> = actions
        .into_iter()
        .filter(|action| allowed(&roles, &[author], action))
        .collect();
    pick(random, &possible)
}

/// Cuts the people into two random sides, or heals.
fn sides(random: &mut Random) -> Option<Vec<Person>> {
    if random.chance(40) {
        return None;
    }
    Some(
        PEOPLE
            .iter()
            .copied()
            .filter(|_| random.chance(50))
            .collect(),
    )
}

/// S14. Random allowed changes by people on random sides of splits end, on every device, in the state of
/// the reference model.
///
/// # Errors
/// If the candidate breaks the rule.
pub fn s14<C: Candidate>(seed: u64, conditions: Conditions) -> Outcome {
    let roles = [
        (ANA, Role::Owner),
        (BEN, Role::Owner),
        (CAI, Role::Admin),
        (DAN, Role::Moderator),
        (EVE, Role::Member),
        (FAY, Role::Member),
    ];
    let mut world = group::<C>(seed, conditions, &roles, &[GUS, HAL])?;
    let mut model = group::<Reference>(seed, conditions, &roles, &[GUS, HAL])?;
    let mut random = Random::new(seed);
    for step in 0..STEPS {
        let side = sides(&mut random);
        for each in [&mut world as &mut dyn Split, &mut model] {
            each.cut(side.as_deref());
        }
        for _ in 0..ACTORS {
            let Some(author) = pick(&mut random, &PEOPLE) else {
                continue;
            };
            if let Some(action) = choose(&mut random, &model, author) {
                world.change(&[author], &action);
                model.change(&[author], &action);
            }
            world.write(author, &format!("step {step}"));
            model.write(author, &format!("step {step}"));
        }
        world.settle()?;
        model.settle()?;
    }
    world.heal();
    model.heal();
    world.settle()?;
    model.settle()?;
    let knowing: Vec<Person> = PEOPLE
        .into_iter()
        .filter(|person| !model.roles(*person).is_empty())
        .collect();
    let expected = model.agree(&knowing)?;
    let found = world.agree(&knowing)?;
    ensure(found == expected, || {
        format!("the devices end with {found:?}, the model with {expected:?}")
    })
}

/// Splits worlds of different candidates the same way.
trait Split {
    fn cut(&mut self, side: Option<&[Person]>);
}

impl<C: Candidate> Split for World<C> {
    fn cut(&mut self, side: Option<&[Person]>) {
        let Some(side) = side else {
            self.heal();
            return;
        };
        let rest: Vec<Person> = PEOPLE
            .iter()
            .copied()
            .filter(|person| !side.contains(person))
            .collect();
        self.split(&[side, &rest]);
    }
}
