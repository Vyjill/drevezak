use std::f64::consts::PI;

use drevezak_cabinets::spec::ElementSpec;
use drevezak_cabinets::{Drive, DriveMode, Losses, Net, ShapeKind, Values, Vent, builtin_drivers};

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
    let json = |e: &ElementSpec| serde_json::to_value(e).unwrap();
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
        net.driver("woofer cone", "cavity", d, 2 * n);
        net.radiator("woofer cone", d.sd * 1e-4 * 2.0 * f64::from(n), 2 * n, "woofer");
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
    let one = Vent { area_one: PI * pd * pd / 4.0, count: 2, length: pl, group: 1 };
    let air = drevezak_core::Air::default();
    let fb = one.tuning(&air, volume);
    let mut net = Net::new(&losses);
    net.driver("woofer cone", "cavity", d, 2);
    net.radiator("woofer cone", d.sd * 1e-4 * 2.0, 2, "woofer");
    net.chamber("cavity", volume * 2.0, "cavity");
    net.leak("cavity", volume * 2.0, fb);
    net.vent("cavity", &Vent { count: 4, ..one }, fb, "port");
    same_network(&b.network.elements, &net.finish().elements);
    assert!(b.readouts[1].value.contains(&format!("{fb:.1} Hz")), "{:?}", b.readouts);
}

#[test]
fn a_slot_joins_across_cabinets() {
    let d = &builtin_drivers()[0];
    let b = build(SLOT, &Values::new(), d, &volts(4), &Losses::NONE).unwrap();
    let radiators: Vec<(f64, u32)> = b
        .network
        .elements
        .iter()
        .filter_map(|e| match e {
            ElementSpec::Radiator { name, area, count, .. } if name == "port" => Some((*area, *count)),
            _ => None,
        })
        .collect();
    assert_eq!(radiators.len(), 1);
    assert!((radiators[0].0 - 4.0 * 0.08 * 0.6).abs() < 1e-12);
    assert_eq!(radiators[0].1, 1);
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
