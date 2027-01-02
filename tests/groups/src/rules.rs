// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Who can do what: the table of `docs/specs/2026-12-31-group-membership-rules.md`.

use crate::change::{Action, Body};
use crate::people::{Person, Role};
use std::collections::BTreeMap;

/// The members and their roles.
pub type Roles = BTreeMap<Person, Role>;

/// How many owners must sign to make another owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnerPromotion {
    /// Two, when the group has two or more owners. The rule.
    TwoWhenThereAreTwo,
    /// One is enough, though two may sign. Wrong: one stolen owner device can make puppet owners.
    One,
}

/// The role that every signer needs for `body`, or `None` if the change is not allowed in `roles`.
/// True if `signers` may do `action` in a group with `roles`.
#[must_use]
pub fn allowed(roles: &Roles, signers: &[Person], action: &Action) -> bool {
    needed(
        roles,
        signers,
        &Body::Act(action.clone()),
        OwnerPromotion::TwoWhenThereAreTwo,
    )
    .is_some()
}

#[must_use]
pub(crate) fn needed(
    roles: &Roles,
    signers: &[Person],
    body: &Body,
    promotion: OwnerPromotion,
) -> Option<Role> {
    let action = match body {
        Body::Create => return (roles.is_empty() && signers.len() == 1).then_some(Role::Owner),
        Body::Text(_) | Body::Act(Action::Leave) => {
            return signed_by(roles, signers, Role::Member, 1);
        }
        Body::Act(action) => action,
    };
    let target = |person: &Person| {
        let current = roles.get(person).copied()?;
        (!signers.contains(person)).then_some(current)
    };
    match action {
        Action::Add(person) if !roles.contains_key(person) => {
            signed_by(roles, signers, Role::Admin, 1)
        }
        Action::Remove(person) => lower(roles, signers, target(person)?),
        Action::Demote(person, role) => {
            let current = target(person)?;
            if *role >= current {
                return None;
            }
            lower(roles, signers, current)
        }
        Action::Promote(person, role) => {
            if *role <= target(person)? {
                return None;
            }
            raise(roles, signers, *role, promotion)
        }
        Action::Add(_) | Action::Leave => None,
    }
}

/// Removing or demoting someone who has `current`.
fn lower(roles: &Roles, signers: &[Person], current: Role) -> Option<Role> {
    match current {
        Role::Member => signed_by(roles, signers, Role::Moderator, 1),
        Role::Moderator => signed_by(roles, signers, Role::Admin, 1),
        Role::Admin => signed_by(roles, signers, Role::Owner, 1),
        Role::Owner => signed_by(roles, signers, Role::Owner, 2),
    }
}

/// Promoting someone to `role`.
fn raise(roles: &Roles, signers: &[Person], role: Role, promotion: OwnerPromotion) -> Option<Role> {
    match role {
        Role::Member => None,
        Role::Moderator => signed_by(roles, signers, Role::Admin, 1),
        Role::Admin => signed_by(roles, signers, Role::Owner, 1),
        Role::Owner => {
            let owners = roles.values().filter(|role| **role == Role::Owner).count();
            let count = match promotion {
                OwnerPromotion::TwoWhenThereAreTwo if owners >= 2 => 2,
                OwnerPromotion::TwoWhenThereAreTwo => 1,
                OwnerPromotion::One => signers.len().clamp(1, 2),
            };
            signed_by(roles, signers, Role::Owner, count)
        }
    }
}

fn signed_by(roles: &Roles, signers: &[Person], role: Role, count: usize) -> Option<Role> {
    let holds = |person: &Person| roles.get(person).is_some_and(|held| *held >= role);
    (signers.len() == count && signers.iter().all(holds)).then_some(role)
}

#[cfg(test)]
mod tests {
    use super::{OwnerPromotion, Roles, needed};
    use crate::change::{Action, Body};
    use crate::people::{ANA, BEN, CAI, DAN, EVE, Role};

    fn roles() -> Roles {
        [
            (ANA, Role::Owner),
            (BEN, Role::Owner),
            (CAI, Role::Admin),
            (DAN, Role::Moderator),
            (EVE, Role::Member),
        ]
        .into_iter()
        .collect()
    }

    fn allowed(signers: &[crate::people::Person], action: Action) -> bool {
        needed(
            &roles(),
            signers,
            &Body::Act(action),
            OwnerPromotion::TwoWhenThereAreTwo,
        )
        .is_some()
    }

    #[test]
    fn the_table_allows_what_it_says() {
        assert!(allowed(&[CAI], Action::Remove(DAN)));
        assert!(allowed(&[DAN], Action::Remove(EVE)));
        assert!(allowed(&[ANA, BEN], Action::Promote(EVE, Role::Owner)));
        assert!(allowed(&[ANA], Action::Demote(CAI, Role::Member)));
    }

    #[test]
    fn the_table_refuses_the_rest() {
        assert!(!allowed(&[DAN], Action::Remove(CAI)));
        assert!(!allowed(&[ANA], Action::Promote(EVE, Role::Owner)));
        assert!(!allowed(&[ANA, CAI], Action::Remove(BEN)));
        assert!(!allowed(&[ANA, BEN], Action::Remove(BEN)));
        assert!(!allowed(&[EVE], Action::Promote(EVE, Role::Admin)));
    }
}
