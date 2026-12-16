use std::f64::consts::PI;

use drevezak_cabinets::spec::ElementSpec;
use drevezak_cabinets::{Build, Drive, DriveMode, Losses, Net, ShapeKind, Values, Vent, builtin_drivers};

use super::*;

const SEALED: &str = TEMPLATES[0].1;
const VENTED: &str = TEMPLATES[1].1;
const SLOT: &str = TEMPLATES[2].1;

fn errors(src: &str) -> Vec<(String, String)> {
    analyze(src)
        .diagnostics
        .into_iter()
        .filter(Diagnostic::is_error)
        .map(|d| (src[d.span.start..d.span.end].to_owned(), d.message))
        .collect()
}

fn volts(cabinets: u32) -> Drive {
    Drive { mode: DriveMode::Volts, level: 2.83, cabinets }
}

/// Asserts `got` and `want` serialise alike, numbers within a relative 1e-12, in any order.
fn same_network(got: &[ElementSpec], want: &[ElementSpec]) {
    fn close(a: &serde_json::Value, b: &serde_json::Value) -> bool {
        use serde_json::Value::{Array, Number, Object};
        match (a, b) {
            (Number(x), Number(y)) => {
                let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
                (x - y).abs() <= 1e-12 * x.abs().max(y.abs())
            }
            (Array(x), Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(a, b)| close(a, b)),
            (Object(x), Object(y)) => {
                x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| close(v, w)))
            }
            _ => a == b,
        }
    }
    // without positions, which the Rust types do not give: `openings_sit_where_the_section_draws_them` checks them
    let json = |e: &ElementSpec| {
        let mut v = serde_json::to_value(e).unwrap();
        v.as_object_mut().unwrap().remove("at");
        v
    };
    assert_eq!(got.len(), want.len(), "{got:#?}\n{want:#?}");
    for w in want {
        assert!(got.iter().any(|g| close(&json(g), &json(w))), "missing {w:#?}\nin {got:#?}");
    }
}

fn values(pairs: &[(&str, f64)]) -> Values {
    pairs.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect()
}

/// A minimal file around `body`: header, a box, a driver into `cavity`.
fn file(body: &str) -> String {
    format!(
        "enclosure t \"T\"\nparam d \"D\" = 400 mm in 100..900\nextrude 500 mm\nbox rect((0, 0), (d, 600 mm)) panels 18 mm\n\
         driver woofer front open rear cavity\nchamber cavity = rect((0, 0), (d, 600 mm))\n{body}\n"
    )
}

#[test]
fn templates_build_for_every_driver() {
    for (name, src) in TEMPLATES {
        let a = analyze(src);
        assert!(a.diagnostics.is_empty(), "{name}: {:?}", a.diagnostics);
        let schema = a.schema.expect("schema");
        assert_eq!(schema.presets[0].values.len(), schema.params.len());
        for d in builtin_drivers() {
            let b = build(src, &Values::new(), &d, &volts(1), &Losses::default()).expect(name);
            assert!(!b.section.shapes.is_empty());
            if d.name == builtin_drivers()[0].name {
                assert!(b.warnings.is_empty(), "{name}: {:?}", b.warnings);
            }
        }
    }
}

#[test]
fn sealed_network_matches_the_builder() {
    let d = &builtin_drivers()[0];
    for n in [1, 3] {
        let b = build(SEALED, &values(&[("drivers", 2.0)]), d, &volts(n), &Losses::NONE).unwrap();
        let volume = 0.5 * 0.65 * 0.56 - 2.0 * d.displacement * 1e-3;
        let mut net = Net::new(&Losses::NONE);
        net.part("woofer");
        net.driver("woofer cone", "cavity", d, 2 * n);
        net.radiator("woofer cone", d.sd * 1e-4 * 2.0 * f64::from(n), 2 * n, None, "woofer");
        net.part("cavity");
        net.chamber("cavity", volume * f64::from(n), "cavity");
        same_network(&b.network.elements, &net.finish().elements);
        assert_eq!(b.voltage, 2.83);
    }
}

#[test]
fn vented_network_matches_the_builder() {
    let d = &builtin_drivers()[0];
    let losses = Losses { ql: Some(7.0), qp: Some(20.0) };
    let b = build(VENTED, &Values::new(), d, &volts(2), &losses).unwrap();
    let (depth, height, width, t, pd, pl) = (0.6, 0.75, 0.6, 0.018, 0.125, 0.25);
    let tubes = 2.0 * PI / 4.0 * (pd + 0.006_f64).powi(2) * (pl - t);
    let volume = depth * height * width - d.displacement * 1e-3 - tubes;
    let one = Vent { area_one: PI * pd * pd / 4.0, count: 2, length: pl, group: 1, side: None };
    let air = drevezak_core::Air::default();
    let fb = one.tuning(&air, volume);
    let mut net = Net::new(&losses);
    net.part("woofer");
    net.driver("woofer cone", "cavity", d, 2);
    net.radiator("woofer cone", d.sd * 1e-4 * 2.0, 2, None, "woofer");
    // the leakage is the chamber's, though its vent defines it
    net.part("cavity");
    net.chamber("cavity", volume * 2.0, "cavity");
    net.leak("cavity", volume * 2.0, fb);
    net.part("port");
    net.vent("cavity", &Vent { count: 4, ..one }, fb, "port");
    same_network(&b.network.elements, &net.finish().elements);
    assert!(b.readouts[1].value.contains(&format!("{fb:.1} Hz")), "{:?}", b.readouts);
}

#[test]
fn a_slot_joins_across_cabinets() {
    let d = &builtin_drivers()[0];
    let b = build(SLOT, &Values::new(), d, &volts(4), &Losses::NONE).unwrap();
    let radiators: Vec<(f64, u32, Option<f64>)> = b
        .network
        .elements
        .iter()
        .filter_map(|e| match e {
            ElementSpec::Radiator { name, area, count, side, .. } if name == "port" => Some((*area, *count, *side)),
            _ => None,
        })
        .collect();
    assert_eq!(radiators.len(), 1);
    assert!((radiators[0].0 - 4.0 * 0.08 * 0.6).abs() < 1e-12);
    assert_eq!(radiators[0].1, 1);
    // one 80 mm × 2.4 m rectangle: the four slots end to end
    assert_eq!(radiators[0].2, Some(0.08));
}

#[test]
fn joined_open_ends_are_rectangles_and_separate_ones_circles() {
    let d = &builtin_drivers()[0];
    let sides = |src: &str| -> Vec<Option<f64>> {
        let b = build(src, &Values::new(), d, &volts(3), &Losses::NONE).unwrap();
        b.network
            .elements
            .iter()
            .filter_map(|e| if let ElementSpec::Radiator { side, .. } = e { Some(*side) } else { None })
            .collect()
    };
    let line = |clause: &str| {
        file(&format!(
            "line a = cavity -> duct(200 cm2, 300 mm) -> open \"mouth\"{clause}\nradiator r at cavity area 50 cm2{clause}"
        ))
    };
    // the driver's cone, the line's mouth, the radiator; 500 mm extrusion
    assert_eq!(sides(&line("")), [None, Some(0.04), None]);
    assert_eq!(sides(&line(" joined true")), [None, Some(0.04), Some(0.01)]);
    assert_eq!(sides(&line(" joined false")), [None, None, None]);
    assert_eq!(sides(VENTED).iter().filter(|s| s.is_some()).count(), 0, "round ports");

    let src = file("readout \"ends\" = \"{outer_end(200 cm2) / 1 mm:.9} {outer_end(200 cm2, side=40 mm) / 1 mm:.9}\"");
    let b = build(&src, &Values::new(), d, &volts(1), &Losses::NONE).unwrap();
    let ends = [None, Some(0.04)].map(|side| format!("{:.9}", drevezak_core::acoustics::flange_end(0.02, side) * 1e3));
    assert_eq!(readout(&b, "ends"), ends.join(" "));
}

#[test]
fn the_section_opens_the_panel_where_a_vent_passes() {
    let b = build(SLOT, &Values::new(), &builtin_drivers()[0], &volts(1), &Losses::NONE).unwrap();
    let s = &b.section;
    let front: Vec<&Vec<[f64; 2]>> = s
        .shapes
        .iter()
        .filter(|x| x.kind == ShapeKind::Panel && x.points.iter().all(|p| (p[0] - 0.609).abs() < 1e-9))
        .map(|x| &x.points)
        .collect();
    assert_eq!(front.len(), 2, "{front:?}");
    assert!((front[0][0][1] + 0.018).abs() < 1e-12 && front[0][1][1] == 0.0, "{front:?}");
    assert!((front[1][0][1] - 0.08).abs() < 1e-12, "{front:?}");
    assert!(s.shapes.iter().any(|x| x.kind == ShapeKind::Rear));
    assert!(s.shapes.iter().any(|x| x.kind == ShapeKind::Port));
    assert_eq!(s.mounts.len(), 1);
    assert_eq!(s.depth, 0.6);

    // round ports leave the panel between the tubes, behind
    let b = build(VENTED, &Values::new(), &builtin_drivers()[0], &volts(1), &Losses::NONE).unwrap();
    let between: Vec<_> = b.section.shapes.iter().filter(|x| x.behind).collect();
    assert_eq!(between.len(), 1);
    assert_eq!(between[0].z.len(), 3);
}

#[test]
fn drags_solve_the_handles() {
    let d = &builtin_drivers()[0];
    // affine, two axes: slot_x = depth + t - slot_l, y = slot_h + t / 2
    let v = drag(SLOT, "slot_corner", 0.4, 0.1, &Values::new(), d);
    assert!((v["slot_l"] - (0.6 + 0.018 - 0.4)).abs() < 1e-9, "{v:?}");
    assert!((v["slot_h"] - (0.1 - 0.009)).abs() < 1e-9, "{v:?}");
    // clamped to the bounds
    let v = drag(SLOT, "slot_corner", 0.61, 0.5, &Values::new(), d);
    assert!((v["slot_l"] - 0.02).abs() < 1e-12 && (v["slot_h"] - 0.25).abs() < 1e-12, "{v:?}");
    // one axis
    let v = drag(VENTED, "port_end", 0.3, 9.0, &Values::new(), d);
    assert!((v["port_l"] - (0.6 + 0.018 - 0.3)).abs() < 1e-9, "{v:?}");
    // unknown handle
    assert_eq!(drag(VENTED, "nope", 0.3, 0.0, &Values::new(), d), Values::new());
}

#[test]
fn a_drag_keeps_what_it_is_told_to() {
    let src = file(
        "param h \"H\" = 600 mm in 100..900\nlet area = d * h\n\
         ## Moves the corner along x, keeping the area: h follows.\n\
         handle corner at (d, h) along x moves d, h keeping area",
    );
    let v = drag(&src, "corner", 0.5, 0.0, &Values::new(), &builtin_drivers()[0]);
    assert!((v["d"] - 0.5).abs() < 1e-9, "{v:?}");
    assert!((v["d"] * v["h"] - 0.4 * 0.6).abs() < 1e-9, "{v:?}");
}

#[test]
fn errors_are_located() {
    let cases: [(&str, &str, &str); 12] = [
        ("let x = d + 1 L", "+", "Cannot add a length and a volume"),
        ("let x = dd * 2", "dd", "did you mean `d`?"),
        ("let a = b\nlet b = a", "a", "depends on itself"),
        ("fn f(x) = f(x)\nlet y = f(1)", "f(x)", "recursion"),
        ("duct p from cavity to nowhere area 1 cm2 length 1 cm", "nowhere", "Unknown node `nowhere`"),
        (
            "vent p from cavity = slot(rect((0, 0), (10 mm, 10 mm)))",
            "slot(rect((0, 0), (10 mm, 10 mm)))",
            "must reach the outside",
        ),
        ("readout \"x\" = \"{cavity.volume:Hz}\"", "cavity.volume", "cannot show a volume in Hz"),
        ("handle h at (d, 0) moves d", "h", "moves 1 parameter but fixes 2 values"),
        ("let x = \"open", "\"open", "Unclosed string"),
        ("let s = segment((0, 0), (1 m, 0)).foo", "foo", "has no field `foo`"),
        ("warn cavity.volume < 1 L on nothing: \"x\"", "nothing", "not a wall or an element"),
        ("chamber c2 = rect((0, 0), (1 m, 1 m))\n  volume 2 m", "2 m", "`volume` must be a volume"),
    ];
    for (body, at, msg) in cases {
        let src = file(body);
        let errs = errors(&src);
        assert!(errs.iter().any(|(s, m)| s == at && m.contains(msg)), "{body}\n{errs:?}");
    }
    // the handle count check is not fooled by matching counts
    let ok = file("handle h at (d, 0) along x moves d");
    assert!(errors(&ok).is_empty(), "{:?}", errors(&ok));
}

#[test]
fn a_broken_declaration_stays_local() {
    let src = file("let x = (1 +\nlet y = x * 2\nreadout \"r\" = \"{cavity.volume}\"");
    let errs = errors(&src);
    assert_eq!(errs.len(), 1, "{errs:?}");
    assert!(errs[0].1.contains("Expected a value"), "{errs:?}");
    // the rest still builds
    let mut diags = Vec::new();
    let (decls, broken) = parser::parse(&src, &mut diags);
    assert_eq!(broken, ["x"]);
    assert!(decls.iter().any(|d| matches!(&d.kind, ast::DeclKind::Readout { .. })));
}

#[test]
fn units_scale_and_show() {
    let src = file(
        "param n \"N\" = 2 in 1..4\nparam a \"Angle\" = 30 deg in 0..90\nparam f \"F\" = 0.5 in 0..1 step 0.1\n\
         readout \"r\" = \"{d:.1 cm}, {a:deg}, {a}, {n}, {f}, {2 * d * d / 1 cm2:.0}\"",
    );
    let a = analyze(&src);
    assert!(a.diagnostics.is_empty(), "{:?}", a.diagnostics);
    let s = a.schema.unwrap();
    let p = |k: &str| s.params.iter().find(|p| p.key == k).unwrap();
    assert_eq!((p("d").unit.as_str(), p("d").scale, p("d").step, p("d").min), ("mm", 1e3, 1.0, 0.1));
    assert_eq!((p("n").unit.as_str(), p("n").step), ("", 1.0));
    assert_eq!(p("a").unit, "°");
    assert!((p("a").default - PI / 6.0).abs() < 1e-12 && (p("a").max - PI / 2.0).abs() < 1e-12);
    assert_eq!(p("f").step, 0.1);
    let b = build(&src, &values(&[("n", 2.6)]), &builtin_drivers()[0], &volts(1), &Losses::NONE).unwrap();
    assert_eq!(b.readouts[0].value, "40.0 cm, 30.0°, 0.52, 3, 0.50, 3200");
}

#[test]
fn values_out_of_range_warn() {
    let b = build(SLOT, &values(&[("slot_l", 0.9)]), &builtin_drivers()[0], &volts(1), &Losses::NONE).unwrap();
    assert!(
        b.warnings.iter().any(|w| w.contains("Length (slot_l) is 900 mm, outside its range 20 mm to 600 mm")),
        "{:?}",
        b.warnings
    );
}

#[test]
fn the_ports_analyze_cleanly() {
    for (id, src) in ENCLOSURES {
        let a = analyze(src);
        assert!(a.diagnostics.is_empty(), "{id}: {:?}", a.diagnostics);
    }
}

/// Returns the readout labelled `label` of `b`.
fn readout<'a>(b: &'a Build, label: &str) -> &'a str {
    &b.readouts.iter().find(|r| r.label == label).unwrap_or_else(|| panic!("{label}: {:?}", b.readouts)).value
}

#[test]
fn a_line_runs_on_into_the_next() {
    use drevezak_cabinets::{INNER_END, line_tuning};
    use drevezak_core::acoustics::flange_end;
    let src = file(
        "node joint\n\
         line a = cavity -> duct(100 cm2, 300 mm) -> joint\n\
         line b = joint -> duct(200 cm2, 200 mm) -> open \"mouth\"\n\
         readout \"a\" = \"{a.acoustic_length / 1 mm:.9} {a.tuning:.9 Hz} {a.length / 1 mm:.9}\"\n\
         readout \"b\" = \"{b.quarter_wave:.9 Hz}\"",
    );
    let d = &builtin_drivers()[0];
    let air = drevezak_core::Air::default();
    for n in [1u32, 3] {
        let b = build(&src, &Values::new(), d, &volts(n), &Losses::default()).unwrap();
        let nf = f64::from(n);
        // the joined mouth: a slot across the 500 mm extrusion, 40 mm high, n times as long
        let (inner, outer) = (INNER_END * (0.01 / PI).sqrt(), flange_end(0.02 * nf, Some(0.04)));
        let length = 0.3 + inner + 0.2 + outer;
        let volume = (0.4 * 0.6 * 0.5 - d.displacement * 1e-3) * nf;
        let fb = line_tuning(&air, volume, &[(0.01 * nf, 0.3 + inner), (0.02 * nf, 0.2 + outer)]);
        assert_eq!(readout(&b, "a"), format!("{:.9} {fb:.9} Hz 300.000000000", length * 1e3));
        assert_eq!(readout(&b, "b"), format!("{:.9} Hz", air.c / (4.0 * (0.2 + outer))));
        // a loss and a leak on the chamber's line only; the mouth joined across the array
        let labels: Vec<&str> = b.network.elements.iter().filter_map(|e| e.label()).collect();
        assert!(labels.contains(&"a loss, Qp 100") && labels.contains(&"leakage, Ql 7"), "{labels:?}");
        assert!(!labels.iter().any(|l| l.starts_with("b loss")), "{labels:?}");
        let mouth = b.network.elements.iter().find_map(|e| match e {
            ElementSpec::Radiator { name, area, count, .. } if name == "mouth" => Some((*area, *count)),
            _ => None,
        });
        assert_eq!(mouth, Some((0.02 * nf, 1)));
    }
}

#[test]
fn a_line_from_a_node_takes_a_loss_only_when_tuned() {
    let d = &builtin_drivers()[0];
    let losses = |body: &str| -> Vec<String> {
        let src = file(&format!("node n\nbranch b from cavity to n resistance 1\n{body}"));
        let b = build(&src, &Values::new(), d, &volts(1), &Losses::default()).unwrap();
        b.network.elements.iter().filter_map(|e| e.label()).filter(|l| l.contains("Q")).map(str::to_owned).collect()
    };
    assert!(losses("line l = n -> duct(10 cm2, 1 m) -> open \"m\"").is_empty());
    assert_eq!(losses("line l = n -> duct(10 cm2, 1 m) -> open \"m\"\n  tuned l.quarter_wave"), ["l loss, Qp 100"]);
    let src = file("node n\nline l = n -> duct(10 cm2, 1 m) -> closed\nreadout \"f\" = \"{l.tuning}\"");
    assert!(errors(&src).iter().any(|(at, m)| at == "l" && m.contains("no tuning unless given one")));
}

#[test]
fn par_segments_scale_with_the_array() {
    let src = file(
        "node n\npar p from cavity to n area_from 10 cm2 area_to 20 cm2 length 30 cm\n\
         line w = n -> par(20 cm2, 40 cm2, 50 cm) -> duct(40 cm2, 10 cm, label=\"neck\") -> open \"mouth\"",
    );
    let b = build(&src, &Values::new(), &builtin_drivers()[0], &volts(2), &Losses::NONE).unwrap();
    let pars: Vec<(f64, f64, f64)> = b
        .network
        .elements
        .iter()
        .filter_map(|e| match e {
            ElementSpec::Par { area_a, area_b, length, .. } => Some((*area_a, *area_b, *length)),
            _ => None,
        })
        .collect();
    let close =
        |a: (f64, f64, f64), b: (f64, f64, f64)| (a.0 - b.0).abs() + (a.1 - b.1).abs() + (a.2 - b.2).abs() < 1e-12;
    assert!(close(pars[0], (0.002, 0.004, 0.3)) && close(pars[1], (0.004, 0.008, 0.5)), "{pars:?}");
    assert!(b.network.elements.iter().any(|e| e.label() == Some("neck")));
}

#[test]
fn a_channel_follows_its_centre_line() {
    let src = file(
        "line l = cavity -> channel([(50 mm, 400 mm), (50 mm, 50 mm), (300 mm, 50 mm)], heights=[100 mm, 100 mm])\n  \
         -> open \"m\"\n\
         readout \"l\" = \"{l.length}\"",
    );
    let b = build(&src, &Values::new(), &builtin_drivers()[0], &volts(1), &Losses::NONE).unwrap();
    assert_eq!(readout(&b, "l"), "600 mm");
    let port = b.section.shapes.iter().find(|s| s.kind == ShapeKind::Port).expect("the channel");
    let want = [[0.0, 0.4], [0.1, 0.4], [0.1, 0.1], [0.3, 0.1], [0.3, 0.0], [0.0, 0.0]];
    assert_eq!(port.points.len(), want.len(), "{:?}", port.points);
    for (p, w) in port.points.iter().zip(want) {
        assert!((p[0] - w[0]).abs() < 1e-12 && (p[1] - w[1]).abs() < 1e-12, "{:?}", port.points);
    }
}

#[test]
fn mirrored_parts_draw_and_count() {
    let src = "enclosure m \"M\"\nextrude 400 mm\npanels 12 mm\nview \"Top\" plan\n\
               let half = rect((10 mm, 0), (300 mm, 500 mm))\n\
               let c = (100 mm, 200 mm)\n\
               driver w front open rear back at [c, mirror(c)] along [(0, 1), mirror((0, 1))] normal [(1, 0), mirror((1, 0))]\n\
               chamber back = [half, mirror(half)]\n\
               readout \"r\" = \"{back.volume}, {mirror(c).x}, {mirror((1, 0)).x}, {translate(c, (1 mm, 0)).x}, {-5 deg:+.1 deg}\"\n";
    let b = build(src, &Values::new(), &builtin_drivers()[0], &volts(1), &Losses::NONE).unwrap();
    let d = &builtin_drivers()[0];
    let volume = 2.0 * 0.29 * 0.5 * 0.4 - 2.0 * d.displacement * 1e-3;
    assert_eq!(readout(&b, "r"), format!("{:.0} L, -100 mm, -1, 101 mm, -5.0°", volume * 1e3));
    assert_eq!(b.section.shapes.iter().filter(|s| s.kind == ShapeKind::Rear).count(), 2);
    assert_eq!(b.section.mounts.len(), 2);
    assert_eq!(b.section.mounts[1].normal, [-1.0, 0.0]);
    assert!(b.section.plan && b.section.thickness == 0.012);
    assert!(b.network.elements.iter().any(|e| matches!(e, ElementSpec::Driver { count: 2, .. })));
}

#[test]
fn slots_join_their_units_and_face_out() {
    let src = "enclosure s \"S\"\nextrude 1 m\n\
               driver w front open rear c at (0, 0) normal (1, 0)\n\
               chamber c = rect((0, 0), (500 mm, 500 mm))\n\
               vent v from c = slot([rect((0, 0), (100 mm, 50 mm)), rect((400 mm, 0), (500 mm, 50 mm))], per=250 mm, out=(0, -1))\n\
               readout \"v\" = \"{v.count} × {v.area_one}, {v.length}\"\n";
    let b = build(src, &Values::new(), &builtin_drivers()[0], &volts(2), &Losses::NONE).unwrap();
    // two ducts of four 250 mm units each, joined with the other cabinet's: 2 openings of 8 units
    assert_eq!(readout(&b, "v"), "8 × 250 cm², 50 mm");
    let r = b.network.elements.iter().find_map(|e| match e {
        ElementSpec::Radiator { name, area, count, .. } if name == "v" => Some((*area, *count)),
        _ => None,
    });
    let r = r.unwrap();
    assert!((r.0 - 16.0 * 0.025).abs() < 1e-12 && r.1 == 2, "{r:?}");
    // without a box, a vent needs its direction
    let src = src.replace(", out=(0, -1)", "");
    assert!(errors(&src).iter().any(|(_, m)| m.contains("needs the direction its mouth faces")));
}

#[test]
fn new_errors_are_located() {
    let cases: [(&str, &str, &str); 5] = [
        ("line l = cavity -> open \"m\"", "open", "A line needs segments"),
        ("line l = cavity -> duct(1 cm2, 1 m) -> 3", "3", "A line ends at"),
        ("node n\nvent v from n = slot(rect((0, 0), (d + 18 mm, 10 mm)))", "v", "give the volume it tunes"),
        ("panels 12 mm", "panels 12 mm", "The box gives the panel thickness already"),
        ("line l = cavity -> 5 -> open \"m\"", "5", "come from duct(…), par(…) or channel(…)"),
    ];
    for (body, at, msg) in cases {
        let src = file(body);
        let errs = errors(&src);
        assert!(errs.iter().any(|(s, m)| s == at && m.contains(msg)), "{body}\n{errs:?}");
    }
}

#[test]
fn parts_link_declarations_to_what_they_draw() {
    let a = analyze(VENTED);
    let names: Vec<&str> = a.parts.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["woofer", "cavity", "port"]);
    let cavity = &VENTED[a.parts[1].span.start..a.parts[1].span.end];
    assert!(cavity.starts_with("chamber cavity =") && cavity.ends_with("(port_l - t)"), "{cavity}");

    let b = build(VENTED, &Values::new(), &builtin_drivers()[0], &volts(1), &Losses::default()).unwrap();
    let of = |part: &str| -> Vec<ShapeKind> {
        b.section.shapes.iter().filter(|s| s.part.as_deref() == Some(part)).map(|s| s.kind).collect()
    };
    assert_eq!(of("cavity"), [ShapeKind::Rear]);
    assert_eq!(of("port"), [ShapeKind::Port]);
    assert_eq!(of("woofer"), [ShapeKind::Basket, ShapeKind::Magnet, ShapeKind::Cone]);
    // the box's panels are no part
    assert!(b.section.shapes.iter().all(|s| s.part.is_some() != (s.kind == ShapeKind::Panel)));
    assert_eq!(b.section.mounts[0].part.as_deref(), Some("woofer"));
}

/// Returns `src` without its `|`, and where the `|` was.
fn cursor(src: &str) -> (String, usize) {
    let at = src.find('|').expect("a | marks the cursor");
    (src.replacen('|', "", 1), at)
}

fn labels(src: &str) -> Vec<String> {
    let (src, at) = cursor(src);
    let c = assist::complete(&src, at, &Values::new(), &builtin_drivers()[0]);
    let mut items = c.items;
    items.sort_by_key(|i| -i.boost);
    items.into_iter().map(|i| i.label).collect()
}

fn hover_at(src: &str) -> assist::Hover {
    let (src, at) = cursor(src);
    assist::hover(&src, at, &Values::new(), &builtin_drivers()[0]).expect("something to show")
}

#[test]
fn every_name_has_docs() {
    assert_eq!(assist::undocumented(), Vec::<String>::new());
}

#[test]
fn documented_arguments_are_the_ones_taken() {
    for f in docs::FUNCTIONS.iter().filter(|f| !f.variadic) {
        let call = if f.args[0].name == "rect" { "rect((0, 0), (1 m, 1 m)), zz=1" } else { "zz=1" };
        let a = analyze(&file(&format!("let x = {}({call})", f.name)));
        let msg = a.diagnostics.iter().map(|d| d.message.as_str()).find(|m| m.contains("has no argument")).unwrap();
        let taken = msg.split("it takes ").nth(1).unwrap();
        let documented: Vec<&str> = f.args.iter().map(|a| a.name).collect();
        assert_eq!(taken, documented.join(", "), "{}", f.name);
    }
}

#[test]
fn completions_fit_where_the_cursor_is() {
    let src = |body: &str| file(body);
    assert!(labels("cha|").contains(&"chamber".to_owned()));
    let fields = labels(&src("let v = cavity.|"));
    assert_eq!(fields, ["volume", "shape", "area"]);
    assert!(labels(&src("let s = driver.|")).contains(&"cutout".to_owned()));
    assert_eq!(labels(&src("let l = 75 |"))[0], "mm");
    assert_eq!(labels(&src("vent port from |"))[0], "cavity");
    let args = labels(&src("vent port from cavity = slot(rect((0, 0), (d, 50 mm)), |"));
    assert_eq!(&args[..3], ["rect=", "per=", "out="]);
    let clauses = labels(&src("chamber more = rect((0, 0), (1 m, 1 m))\n  |"));
    assert_eq!(&clauses[..3], ["volume", "label", "fill"]);
    assert_eq!(labels(&src("handle h at (d, 0) moves |"))[0], "d");
    // nothing in comments and strings
    assert!(labels(&src("# a note |")).is_empty());
    assert!(labels(&src("readout \"Depth |\" = \"\"")).is_empty());
    // but inside a string's {…}
    assert!(labels(&src("readout \"Box\" = \"{cavity.|}\"")).contains(&"volume".to_owned()));
}

#[test]
fn completions_show_values() {
    let (src, at) = cursor(&file("let v = cavity.|"));
    let c = assist::complete(&src, at, &values(&[("d", 0.5)]), &builtin_drivers()[0]);
    let volume = c.items.iter().find(|i| i.label == "volume").unwrap();
    assert!(volume.detail.ends_with(" L"), "{}", volume.detail);
    assert_eq!(c.from, at);
}

#[test]
fn signatures_follow_the_arguments() {
    let sig = |s: &str| {
        let (src, at) = cursor(&file(s));
        assist::signature(&src, at)
    };
    let s = sig("vent port from cavity = slot(rect((0, 0), (d, 50 mm)), |)").unwrap();
    assert_eq!((s.name.as_str(), s.active), ("slot", Some(1)));
    assert_eq!(s.args, ["rect", "per=…", "out=…"]);
    let s = sig("vent port from cavity = round(rect((0, 0), (d, 50 mm)), out=(1, 0), count=|)").unwrap();
    assert_eq!((s.args[1].as_str(), s.active), ("count=…", Some(1)));
    assert_eq!(sig("let m = max(1 mm, 2 mm, |)").unwrap().active, Some(2));
    let s = sig("## Twice.\nfn twice(x) = 2 * x\nlet y = twice(|)").unwrap();
    assert_eq!((s.args, s.doc.as_str()), (vec!["x".to_owned()], "Twice."));
    assert!(sig("let y = (1 mm, |)").is_none());
    assert!(sig("let y = rect((0, 0), (1 m, 1 m))|").is_none());
}

#[test]
fn hover_shows_docs_and_values() {
    let h = hover_at(&file("let r = re|ct((0, 0), (d, 1 m))"));
    assert_eq!(h.title, "rect(a, b)");
    let h = hover_at(&file("let v = cav|ity.volume"));
    assert_eq!(h.title, "chamber cavity = rect((0, 0), (d, 600 mm))");
    assert!(h.value.unwrap().starts_with("volume "));
    let h = hover_at(&file("let v = cavity.vol|ume"));
    assert_eq!(h.title, "cavity.volume");
    assert!(h.value.unwrap().ends_with(" L"));
    assert_eq!(hover_at(&file("let v = 75 m|m")).title, "mm");
    assert_eq!(hover_at(&file("let v = |d")).value.as_deref(), Some("400 mm"));
    assert!(hover_at("cham|ber c = rect((0, 0), (1 m, 1 m))").title.starts_with("chamber NAME"));
    assert!(hover_at(&file("vent p from cavity = slot(rect((0, 0), (d, 50 mm))) tu|ned 30 Hz")).doc.contains("losses"));
    assert!(hover_at(&file("readout \"V\" = \"{cav|ity.volume}\"")).title.starts_with("chamber cavity"));
    assert_eq!(hover_at(&file("let s = driver.s|d")).doc, "Cone area.");
    assert_eq!(hover_at(&file("let v = 50 |%")).doc, "Percent: 50 % is 0.5.");
    let src = file("let b = segment((0, 0), (d, 0))\nlet p = b.a|t(50 %)");
    assert_eq!(hover_at(&src).title, "b.at");
    assert!(hover_at(&TEMPLATES[0].1.replacen("  at baffle", "  |at baffle", 1)).title.starts_with("at POINT"));
}

#[test]
fn openings_sit_where_the_section_draws_them() {
    use drevezak_cabinets::stack::Cabinet;
    for (id, src) in ENCLOSURES {
        let s = schema(src).unwrap();
        for driver in &builtin_drivers() {
            let b = build(src, &s.presets[0].values, driver, &volts(1), &Losses::default()).unwrap();
            for e in &b.network.elements {
                if let ElementSpec::Radiator { name, count, at, .. } = e {
                    assert_eq!(at.len(), *count as usize, "{id}: {name} has one position per opening");
                }
            }
            let c = Cabinet::of(&b);
            for o in &c.openings {
                let inside = (0..3).all(|k| {
                    let (lo, hi) = if k == 2 { (-c.size[2], 0.0) } else { (0.0, c.size[k]) };
                    (lo - 1e-9..=hi + 1e-9).contains(&o.at[k])
                });
                assert!(o.placed && inside, "{id}: {} at {:?} in {:?}", o.name, o.at, c.size);
                // on its face, within a panel's thickness, a rectangle of its area in that face
                let ElementSpec::Radiator { area, side, .. } = &b.network.elements[o.element] else { unreachable!() };
                let gap = [o.at[0], c.size[0] - o.at[0], o.at[1], c.size[1] - o.at[1], o.at[2] + c.size[2], -o.at[2]];
                assert!(gap[o.face].abs() < 0.025, "{id}: {} is {:.3} m from face {}", o.name, gap[o.face], o.face);
                let sides: Vec<f64> = o.extent.iter().copied().filter(|&e| e > 0.0).collect();
                assert_eq!(o.extent[o.face / 2], 0.0);
                assert!((sides[0] * sides[1] - area * o.share).abs() < 1e-12, "{id}: {} {:?}", o.name, o.extent);
                if let Some(side) = side {
                    assert!(sides.iter().any(|&e| (e - side).abs() < 1e-12), "{id}: {} {:?}", o.name, o.extent);
                }
            }
            let shape = |name: &str| c.openings.iter().find(|o| o.name == name).map(|o| (o.face, o.extent)).unwrap();
            match id {
                // slots across the front, a mouth up it, a mouth along the floor, front to back
                "x1" => assert!(matches!(shape("bottom slot"), (5, [l, h, _]) if l > 1.0 && h < 0.1)),
                "paraflex" => assert!(matches!(shape("mouth"), (5, [w, h, _]) if h > w)),
                "mirrored" => assert!(matches!(shape("mouth"), (2, [w, _, d]) if d > w)),
                _ => {}
            }
            let at = |name: &str| c.openings.iter().filter(|o| o.name == name).map(|o| o.at).collect::<Vec<_>>();
            match id {
                // on the front face, or the back
                "vented" => assert!(at("port").iter().chain(&at("cone")).all(|p| p[2] == 0.0)),
                "bandpass6" => assert!(at("rear port").iter().all(|p| (p[2] + c.size[2]).abs() < 1e-12)),
                // on the floor, under the cabinet
                "mirrored" => assert!(at("mouth").iter().chain(&at("rear ports")).all(|p| p[1] < 0.03)),
                _ => {}
            }
        }
    }
}

#[test]
fn a_view_says_where_the_front_is() {
    use drevezak_cabinets::Front;
    let front = |view: &str| {
        let src = file("").replace("enclosure t \"T\"\n", &format!("enclosure t \"T\"\nview \"V\" {view}\n"));
        build(&src, &Values::new(), &builtin_drivers()[0], &volts(1), &Losses::NONE).map(|b| b.section.front)
    };
    assert_eq!(front("").unwrap(), Front::Right);
    assert_eq!(front("plan front down").unwrap(), Front::Down);
    assert_eq!(front("front out").unwrap(), Front::Out);
    let src = file("").replace("enclosure t \"T\"\n", "enclosure t \"T\"\nview \"V\" front sideways\n");
    assert!(errors(&src).iter().any(|(s, m)| s == "sideways" && m.contains("where the front is")));
    assert_eq!(labels(&src.replace("front sideways", "front |"))[..2], ["right", "left"]);
}

#[test]
fn an_open_end_takes_its_position() {
    let at = |body: &str| {
        let b = build(&file(body), &Values::new(), &builtin_drivers()[0], &volts(1), &Losses::NONE).unwrap();
        b.network.elements.iter().find_map(|e| match e {
            ElementSpec::Radiator { name, at, .. } if name == "m" => Some(at.clone()),
            _ => None,
        })
    };
    let channel = "line l = cavity -> channel([(50 mm, 400 mm), (300 mm, 50 mm)], heights=[100 mm]) -> open \"m\"";
    // a channel's last point, at mid extrusion; an `at` wins
    assert_eq!(at(channel).unwrap(), [[0.3, 0.05, 0.25]]);
    assert_eq!(at(&format!("{channel}\n  at (0, 10 mm)")).unwrap(), [[0.0, 0.01, 0.25]]);
    // a duct has no geometry to take it from
    assert!(at("line l = cavity -> duct(10 cm2, 1 m) -> open \"m\"").unwrap().is_empty());
    let radiator = "node n\nduct neck from cavity to n = rect((0, 0), (10 mm, 10 mm))\nradiator m at n area 1 cm2 count 2\n  \
                    at [(0, 0), (0, 1 m)]";
    assert_eq!(at(radiator).unwrap(), [[0.0, 0.0, 0.25], [0.0, 1.0, 0.25]]);
}
