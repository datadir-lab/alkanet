// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Places in texts. See ADR-0048.

use alkanet_envelope_core::{Place, Position};

fn read(text: &str) -> Option<String> {
    Position::read(text).map(|position| position.to_string())
}

#[test]
fn positions_from_other_maps_are_understood() {
    for text in [
        "48.2082,16.3738",
        " 48.20820, 16.37380 ",
        "geo:48.2082,16.3738",
        "48.2082° N, 16.3738° E",
    ] {
        assert_eq!(read(text).as_deref(), Some("48.20820, 16.37380"), "{text}");
    }
    let south = Some("-33.85680, -70.00000".to_owned());
    assert_eq!(read("33.8568° S, 70° W"), south);
    assert_eq!(read("-33.8568, -70"), south);
    assert_eq!(read("90, -180").as_deref(), Some("90.00000, -180.00000"));
    assert_eq!(read("-0.000001, 0").as_deref(), Some("0.00000, 0.00000"));
}

/// Nobody notices how much a dozen digits say.
#[test]
fn a_position_is_not_more_exact_than_a_metre() {
    let exact = read("48.208174123456, 16.373819999999");
    assert_eq!(exact.as_deref(), Some("48.20817, 16.37382"));
}

#[test]
fn what_is_no_position_is_refused() {
    for text in [
        "",
        "48.2082",
        "48,2082, 16,3738",
        "91, 0",
        "90.00001, 0",
        "0, 180.1",
        "99999999999, 0",
        "48., 16.3",
        "+48.2, 16.3",
        "-48.2 S, 16.3",
        "48.2, 16.3, 100",
        "geo:0,0?q=48.2,16.3",
        "geo:48.2,16.3;crs=moon",
        "https://map.example/48.2,16.3",
        "٤٨.٢, ١٦.٣",
    ] {
        assert_eq!(read(text), None, "{text}");
    }
}

#[test]
fn a_place_survives_the_way() {
    for name in ["", "The old gate 🌿"] {
        let place = Place {
            name: name.to_owned(),
            position: Position::read("48.2, -16.3").unwrap(),
        };
        assert_eq!(Place::read(&place.text()), Some(place));
    }
}

/// A card must not leave out a part of what someone wrote.
#[test]
fn a_card_hides_nothing() {
    for text in [
        "Come here\nor there\ngeo:48.20820,16.37380",
        "\ngeo:48.20820,16.37380",
        "Gate\ngeo:48.208200001,16.37380",
        "Gate\ngeo:48.20820,16.37380;note=secret",
        "Gate\ngeo:48.20820, 16.37380",
        "geo:48.20820,16.37380\n",
        "geo:48.20820,16.37380 at noon",
        "48.20820,16.37380",
    ] {
        assert_eq!(Place::read(text), None, "{text}");
    }
}
