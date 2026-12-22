//! What this fork adds for hand-laid builds: the wiring someone wrote is held to what can be plugged in.

use bbgen::circuit::Circuit;
use bbgen::val::Val;

fn build(yaml: &str) -> Circuit {
    Circuit::new(&Val::load(yaml).unwrap(), "fork.yaml").unwrap()
}

fn codes(c: &Circuit, code: &str) -> Vec<String> {
    bbgen::check::check(c).issues.iter().filter(|i| i.code == code).map(|i| i.message.clone()).collect()
}

#[test]
fn a_flat_wire_over_a_legs_hole_is_an_error() {
    let c = build("parts:\n  R1: {type: resistor, value: 10k, pins: [b5, b9]}\nwires:\n  - [b2, b7]\n");
    let found = codes(&c, "HOLE_COVERED");
    assert!(found.len() == 1 && found[0].contains("R1") && found[0].contains("b5"), "{found:?}");
}

#[test]
fn a_flat_wire_over_another_wires_end_is_an_error_whichever_went_in_first() {
    let c = build("parts: {}\nwires:\n  - [c5, a5]\n  - [c2, c7]\n");
    assert_eq!(codes(&c, "HOLE_COVERED").len(), 1);
}

#[test]
fn ends_flexible_jumpers_and_other_columns_are_fine() {
    let c = build("parts:\n  R1: {type: resistor, value: 10k, pins: [c5, c9]}\nwires:\n  \
                   - {from: c2, to: c7, flex: true}\n  - [a2, a7]\n  - [d5, d1]\n");
    assert_eq!(codes(&c, "HOLE_COVERED"), Vec::<String>::new());
}

#[test]
fn a_wire_nested_over_an_earlier_one_stays_a_warning() {
    let c = build("parts: {}\nwires:\n  - [j3, j5]\n  - [j2, j7]\n");
    assert_eq!(codes(&c, "HOLE_COVERED"), Vec::<String>::new());
    assert_eq!(codes(&c, "NESTED").len(), 1);
}
