// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! People whom we look for at their public addresses. See ADR-0038.

use crate::parts::{note, quiet_button, warning};
use crate::screen::Screen;
use crate::tr;
use alkanet_envelope_core::Address;
use alkanet_messaging_core::Trouble;
use rune::tok::Theme;
use rune::{El, col, row};

/// Someone whom we have not reached yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wanted {
    pub address: Address,
    /// What we call them.
    pub name: String,
    pub trouble: Option<Trouble>,
}

impl Screen {
    fn stop_asking(&mut self, address: Address) {
        if let Some(backend) = &mut self.backend {
            backend.stop_asking(address);
        }
        self.refresh();
    }
}

pub fn list(screen: &Screen, theme: &Theme) -> El {
    let mut list = col().key("wanted").w_full().gap(6.0);
    for (index, wanted) in screen.wanted.iter().enumerate() {
        let address = wanted.address;
        let stop = quiet_button("stop", tr!("search.stop"), theme)
            .key(format!("stop-{index}"))
            .on_press(move |screen: &mut Screen| screen.stop_asking(address));
        let state = match wanted.trouble {
            // Someone else may be behind this one.
            Some(Trouble::False) => warning(state(wanted)),
            _ => note(state(wanted), theme),
        };
        let line = row().w_full().gap(8.0).center_y();
        list = list.child(line.child(state.grow(1.0).min_w(0.0)).child(stop));
    }
    list
}

fn state(wanted: &Wanted) -> String {
    let name = &wanted.name;
    match wanted.trouble {
        None => tr!("search.running", name = name),
        Some(Trouble::Missing) => tr!("search.missing", name = name),
        Some(Trouble::False) => tr!("search.false", name = name),
        Some(Trouble::Outdated) => tr!("search.outdated", name = name),
        Some(Trouble::Unreachable) => tr!("search.unreachable", name = name),
    }
}
