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

fn drawing(c: &Circuit) -> String {
    bbgen::render::draw(c, &bbgen::check::check(c), None).0
}

/// The fills of a part's colour bands, in the order they're written.
fn bands(svg: &str) -> Vec<&str> {
    svg.lines().filter(|l| l.contains("stroke=\"#00000040\"")).map(|l| l.split("fill=\"").nth(1).unwrap().split('"').next().unwrap())
        .collect()
}

#[test]
fn resistors_are_banded_with_as_many_bands_as_asked() {
    let file = |top: &str, part: &str| format!("{top}parts:\n  R1: {{type: resistor, value: 10k, pins: [b5, b9]{part}}}\n");
    let (brown, black, orange, red, gold) = ("#7a4a2a", "#1a1a1a", "#f07c12", "#d0281c", "#c9a227");
    let four = vec![brown, black, orange, gold];
    let five = vec![brown, black, black, red, brown];
    assert_eq!(bands(&drawing(&build(&file("", "")))), four);
    assert_eq!(bands(&drawing(&build(&file("resistor_bands: 5\n", "")))), five);
    assert_eq!(bands(&drawing(&build(&file("", ", bands: 5")))), five);
    assert_eq!(bands(&drawing(&build(&file("resistor_bands: 5\n", ", bands: 4")))), four);
}

#[test]
fn band_counts_other_than_four_and_five_are_errors() {
    for yaml in ["resistor_bands: 6\nparts: {}\n", "parts:\n  R1: {type: resistor, value: 10k, pins: [b5, b9], bands: 3}\n"] {
        let err = Circuit::new(&Val::load(yaml).unwrap(), "fork.yaml").err().unwrap();
        assert!(err.contains("4 or 5"), "{err}");
    }
}

#[test]
fn pins_joined_inside_a_part_are_not_an_open_net() {
    let file = |joined: &str| format!(
        "parts:\n  J1: {{type: sip, pins: 3, at: a5, labels: [R, G, G2]{joined}}}\n  R1: {{type: resistor, value: 10k, pins: [c5, c12]}}\n\
         wires:\n  - [b6, b14]\n  - [d12, d20]\nnets:\n  GND: [J1.2, J1.3]\n  SIG: [J1.1, R1.1]\n");
    assert_eq!(codes(&build(&file("")), "OPEN").len(), 1);
    for joined in [", joined: [[2, 3]]", ", joined: [[G, G2]]"] {
        assert_eq!(codes(&build(&file(joined)), "OPEN"), Vec::<String>::new());
    }
}

#[test]
fn joining_a_pin_the_part_doesnt_have_is_an_error() {
    for bad in ["[[1, 9]]", "[[1]]", "1"] {
        let yaml = format!("parts:\n  J1: {{type: sip, pins: 3, at: a5, joined: {bad}}}\n");
        let err = Circuit::new(&Val::load(&yaml).unwrap(), "fork.yaml").err().unwrap();
        assert!(err.contains("joined"), "{err}");
    }
}

fn wire_colors(c: &Circuit) -> Vec<Option<&str>> {
    c.wires.iter().map(|w| w.color.as_deref()).collect()
}

#[test]
fn flat_wires_take_the_colour_of_the_jumper_that_fits() {
    // skips 0, 2 (across the trench) and 1 (a rail, one hole further than drawn), and a colour that's written stays
    let c = build("jumpers: {colors: {0: '#c0c0c0', 1: red, 2: orange}, rail_extra: 1}\nparts: {}\nwires:\n  \
                   - [a1, a2]\n  - [e5, f5]\n  - [a8, a10]\n  - [j12, top+12]\n  - [j15, top-15]\n  - [c20, c22, blue]\n");
    assert_eq!(wire_colors(&c), [Some("#c0c0c0"), Some("orange"), Some("red"), Some("orange"), None, Some("blue")]);
    let found = codes(&c, "NO_JUMPER");
    assert!(found.len() == 1 && found[0].starts_with("W5") && found[0].contains("skips 3"), "{found:?}");
}

#[test]
fn jumper_lengths_leave_flexible_and_bent_wires_alone() {
    let c = build("jumpers: {colors: {0: red}}\nparts: {}\nwires:\n  - {from: a1, to: a9, flex: true}\n  \
                   - {from: b1, to: b9, via: [c1, c9]}\n");
    assert_eq!((wire_colors(&c), codes(&c, "NO_JUMPER").len()), (vec![None, None], 0));
}

#[test]
fn a_jumper_stock_that_cant_be_read_is_an_error() {
    for bad in ["[red]", "{colors: {x: red}}", "{colors: {1: nocolour}}", "{colors: {1: red}, rail_extra: x}"] {
        let err = Circuit::new(&Val::load(&format!("jumpers: {bad}\nparts: {{}}\n")).unwrap(), "fork.yaml").err().unwrap();
        assert!(err.starts_with("jumpers"), "{err}");
    }
}
