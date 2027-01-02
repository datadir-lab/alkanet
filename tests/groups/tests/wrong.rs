// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The exam can fail: a model where the last change wins, and one owner makes another, fails it.

use group_tests::exam::Scenario;
use group_tests::model::Wrong;
use group_tests::scenarios::{s5, s6, s7, s8, s15};
use test_support::network::Conditions;

#[test]
fn the_exam_fails_a_model_where_the_last_change_wins() {
    let scenarios: [(&str, Scenario); 5] = [
        ("S5", s5::<Wrong>),
        ("S6", s6::<Wrong>),
        ("S7", s7::<Wrong>),
        ("S8", s8::<Wrong>),
        ("S15", s15::<Wrong>),
    ];
    for (name, scenario) in scenarios {
        for conditions in [Conditions::PERFECT, Conditions::POOR] {
            let outcome = scenario(0, conditions);
            let problem =
                outcome.expect_err(&format!("{name} passed a wrong model on {conditions:?}"));
            assert!(
                !problem.contains("started as"),
                "{name} failed before its point: {problem}"
            );
        }
    }
}
