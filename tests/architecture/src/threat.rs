// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Reads the threat tables, and what they say about each attack.

/// What is done about an attack.
#[derive(Debug, PartialEq, Eq)]
pub enum State {
    /// Names of the tests that carry it out, against the app or only against rules that it will use.
    Tested(Vec<String>),
    /// Issues in which the defence is built.
    Planned(Vec<u32>),
    /// The reason why there is no defence.
    NotSolved(String),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Threat {
    pub id: String,
    pub state: State,
}

/// Reads all rows that start with an ID such as `T01`.
///
/// # Errors
/// If a row has the wrong number of cells, an empty one, or no valid state.
pub fn parse(document: &str) -> Result<Vec<Threat>, String> {
    let rows = document.lines().filter(|line| line.starts_with("| T"));
    rows.map(row).collect()
}

fn row(line: &str) -> Result<Threat, String> {
    let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
    let [id, attack, defence, state] = cells[..] else {
        return Err(format!("`{line}` needs four cells"));
    };
    if attack.is_empty() || defence.is_empty() {
        return Err(format!("{id} has an empty cell"));
    }
    let state = read_state(state).ok_or_else(|| {
        format!("{id} needs `Tested:` with tests, `Planned:` with issues, or `Not solved:` with a reason")
    })?;
    Ok(Threat {
        id: id.to_owned(),
        state,
    })
}

fn read_state(cell: &str) -> Option<State> {
    let (kind, rest) = cell.split_once(": ")?;
    let parts = rest.split(", ");
    match kind {
        "Tested" | "Rules tested" => {
            let name = |part: &str| part.strip_prefix('`')?.strip_suffix('`').map(str::to_owned);
            parts.map(name).collect::<Option<_>>().map(State::Tested)
        }
        "Planned" => {
            let number = |part: &str| part.strip_prefix('#')?.parse().ok();
            parts.map(number).collect::<Option<_>>().map(State::Planned)
        }
        "Not solved" if rest.len() > 20 => Some(State::NotSolved(rest.to_owned())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{State, parse};

    #[test]
    fn reads_every_state() {
        let document = "| ID | Attack |\n|---|---|\n\
            | T01 | Read | Seal | Tested: `one`, `two` |\n\
            | T02 | Copy | Notice | Planned: #1, #22 |\n\
            | T04 | Forge | Sign | Rules tested: `three` |\n\
            | T03 | Force | None | Not solved: nobody knows a way that works |\n";
        let states: Vec<_> = parse(document)
            .unwrap()
            .into_iter()
            .map(|threat| threat.state)
            .collect();
        let reason = "nobody knows a way that works".to_owned();
        assert_eq!(
            states,
            [
                State::Tested(vec!["one".to_owned(), "two".to_owned()]),
                State::Planned(vec![1, 22]),
                State::Tested(vec!["three".to_owned()]),
                State::NotSolved(reason)
            ]
        );
    }

    #[test]
    fn rejects_rows_that_promise_nothing() {
        for state in [
            "",
            "Tested",
            "Tested: ",
            "Tested: one",
            "Planned: soon",
            "Not solved: hard",
            "Safe: `one`",
        ] {
            let row = format!("| T01 | Read | Seal | {state} |");
            assert!(parse(&row).is_err(), "{state}");
        }
        assert!(parse("| T01 | Read | Tested: `one` |").is_err());
        assert!(parse("| T01 | | Seal | Tested: `one` |").is_err());
    }
}
