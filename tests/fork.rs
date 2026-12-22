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
fn a_flat_wire_laid_over_an_earlier_wires_end_can_be_built() {
    let c = build("parts: {}\nwires:\n  - [c5, a5]\n  - [c2, c7]\n");
    assert_eq!(codes(&c, "HOLE_COVERED"), Vec::<String>::new());
    assert_eq!(codes(&c, "END_COVERED"), Vec::<String>::new());
    // the other way round, the end can't go in under what's already there
    let c = build("parts: {}\nwires:\n  - [c2, c7]\n  - [c5, a5]\n");
    assert_eq!(codes(&c, "END_COVERED").len(), 1);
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

fn pos(c: &Circuit, name: &str) -> (f64, f64) {
    c.xy(c.hole_of(name).unwrap())
}

#[test]
fn a_mini_board_has_17_columns_and_no_rails() {
    let c = build("boards: [mini]\nparts:\n  R1: {type: resistor, value: 10k, pins: [a1, a17]}\nwires:\n  - [b17, f17]\n\
                   nets:\n  GND: [R1.2]\n");
    assert!(c.hole_of("a17").is_ok() && c.hole_of("a18").is_err() && c.hole_of("top+3").is_err());
    assert_eq!(bbgen::check::check(&c).errors(), 0);
    assert!(!drawing(&c).contains("−</text>"));
    assert!(bbgen::checklist::checklist(&c, &bbgen::check::check(&c)).contains("mini-size. No rails"));
}

#[test]
fn a_board_can_be_put_anywhere_and_turned_half_round_with_everything_on_it() {
    let file = |spec: &str| format!(
        "boards: [full, {{type: mini, id: m{spec}}}]\nparts:\n  J1: {{type: sip, pins: 3, at: 'm:a5'}}\n  \
         R1: {{type: resistor, value: 10k, pins: ['m:c5', 'm:c9']}}\nwires:\n  - ['m:b9', 'm:b12']\n\
         nets:\n  A: [J1.1, R1.1]\n  B: [R1.2]\n");
    let (flat, turned) = (build(&file("")), build(&file(", at: [3, -20], rot: 180")));
    // the board's column 1 and top rail line start where `at` says, counted from the first board's
    let at = build(&file(", at: [3, -20]"));
    let (mine, first) = (pos(&at, "m:a1"), pos(&at, "1:a1"));
    assert_eq!((mine.0 - first.0, mine.1 - first.1), (3.0, -20.0));
    // turned: column 1 at the right, row a at the top
    assert!(pos(&turned, "m:a1").0 > pos(&turned, "m:a17").0 && pos(&turned, "m:a1").1 < pos(&turned, "m:j1").1);
    let holes = |c: &Circuit| c.parts.iter().flat_map(|p| p.pins.iter().map(|x| c.hole_name(x.hole.unwrap()))).collect::<Vec<_>>();
    assert_eq!(holes(&flat), holes(&turned));
    let said = |c: &Circuit| bbgen::check::check(c).issues.iter().map(|i| i.message.clone()).collect::<Vec<_>>();
    assert_eq!(said(&flat), said(&turned));
}

#[test]
fn boards_bbgen_cant_work_with_say_so() {
    let err = |yaml: &str| Circuit::new(&Val::load(yaml).unwrap(), "fork.yaml").err().unwrap();
    assert!(err("boards: [{type: full, rot: 90}]\n").contains("0 or 180"));
    assert!(err("boards: [{type: full, at: [1]}]\n").contains("[x, y]"));
    assert!(err("boards: [full, {type: mini, at: [0, 0]}]\n").contains("overlap"));
    for board in ["mini", "{type: full, rot: 180}", "{type: full, at: [0, 0]}"] {
        for rest in ["parts:\n  D1: {type: led}\n", "autowire: true\nparts: {}\n"] {
            let e = err(&format!("boards: [{board}]\n{rest}"));
            assert!(e.contains("placed and wired by you"), "{e}");
        }
    }
}

#[test]
fn an_off_board_part_goes_where_its_told_with_its_own_body() {
    let file = |spec: &str| format!("parts:\n  M: {{type: offboard, pins: 3, labels: [L, G, R]{spec}}}\nwires:\n  - [M.1, j5]\n");
    let c = build(&file(", at: [10, -6]"));
    let pins = |c: &Circuit| c.parts[0].pins.iter().map(|p| p.xy.unwrap()).collect::<Vec<_>>();
    assert_eq!(pins(&c)[0], (12.0, -6.0));
    let c = build(&file(", at: [10, -6], pins_at: {G: [14, -4], 3: [10, -2]}, size: [8, 6], center: [12, -4], color: '#b71c1c'"));
    assert_eq!(pins(&c), [(12.0, -6.0), (16.0, -4.0), (12.0, -2.0)]);
    assert_eq!(c.parts[0].r#box, Some((10.0, -7.0, 18.0, -1.0)));
    assert_eq!(bbgen::check::check(&c).errors(), 0);
    let svg = drawing(&c);
    assert!(svg.contains("fill=\"#b71c1c\""));
    // the drawing grows to hold it
    let height = |s: &str| s.split("height=\"").nth(1).unwrap().split('"').next().unwrap().parse::<f64>().unwrap();
    assert!(height(&svg) > height(&drawing(&build(&file("")))));
}

#[test]
fn off_board_places_that_cant_be_read_are_errors() {
    for (bad, key) in [("at: 5", "at"), ("pins_at: {X: [1, 1]}", "pins_at"), ("pins_at: {G: 1}", "pins_at"), ("size: [1]", "size")] {
        let yaml = format!("parts:\n  M: {{type: offboard, pins: 3, labels: [L, G, R], at: [0, 0], {bad}}}\n");
        let yaml = if bad.starts_with("at:") { yaml.replace("at: [0, 0], ", "") } else { yaml };
        let err = Circuit::new(&Val::load(&yaml).unwrap(), "fork.yaml").err().unwrap();
        assert!(err.contains(key), "{err}");
    }
}

/// Where the text of a pin's name is drawn (x, y).
fn name_at(svg: &str, name: &str) -> (f64, f64) {
    let line = svg.lines().rfind(|l| l.contains(&format!(">{name}</text>"))).unwrap();
    let attr = |k: &str| line.split(&format!(" {k}=\"")).nth(1).unwrap().split('"').next().unwrap().parse().unwrap();
    (attr("x"), attr("y"))
}

#[test]
fn a_placed_parts_pin_names_keep_clear_of_their_wires_and_lie_over_them() {
    let c = build(
        "parts:\n  U2: {type: offboard, labels: [TOP, LOW], pins_at: {1: [10, -8], 2: [10, -4]}, size: [3, 4], center: [10, -6]}\n\
         wires:\n  - [U2.1, j12]\n  - [U2.2, j12]\n",
    );
    let svg = drawing(&c);
    let pin_y = |k: usize| bbgen::render::draw(&c, &bbgen::check::check(&c), None).1.px(c.parts[0].pins[k].xy.unwrap())[1];
    // both wires leave downwards, so both names are above their pins, the bottom one too
    assert!(name_at(&svg, "TOP").1 < pin_y(0), "top");
    assert!(name_at(&svg, "LOW").1 < pin_y(1), "bottom");
    // drawn after the wires' numbers, so nothing covers them
    assert!(svg.rfind(">LOW</text>").unwrap() > svg.rfind(">W2</text>").unwrap());
}
