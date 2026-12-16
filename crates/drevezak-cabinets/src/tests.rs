//! The enclosure types against the prototypes (`tests/fixture.json`, from `tests/make_fixture.py`),
//! and invariants every type must keep.

use std::collections::BTreeMap;
use std::f64::consts::PI;

use drevezak_core::{Air, Charts};
use serde::Deserialize;

use crate::build::{Drive, DriveMode, INNER_END, Losses, OUTER_END, Vent};
use crate::spec::{ElementSpec, NetworkSpec};
use crate::{DriverSpec, Values, builtin_drivers, enclosures, find, wedge, x1};

#[derive(Deserialize)]
struct Fixture {
    freqs: Vec<f64>,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    #[serde(rename = "type")]
    kind: String,
    name: String,
    values: Values,
    driver: DriverSpec,
    cabinets: u32,
    volumes: BTreeMap<String, f64>,
    warnings: Vec<String>,
    tuning: BTreeMap<String, f64>,
    charts: Curves,
}

#[derive(Deserialize)]
struct Curves {
    spl: BTreeMap<String, Vec<f64>>,
    air_velocity: BTreeMap<String, Vec<f64>>,
    impedance_re: Vec<f64>,
    impedance_im: Vec<f64>,
    excursion: Vec<f64>,
}

fn fixture() -> Fixture {
    serde_json::from_str(include_str!("../tests/fixture.json")).expect("fixture.json parses")
}

#[track_caller]
fn close(got: f64, want: f64, rtol: f64, what: &str) {
    assert!((got - want).abs() <= rtol * want.abs() + 1e-12, "{what}: got {got}, want {want}");
}

#[track_caller]
fn all_close(got: &[f64], want: &[f64], rtol: f64, what: &str) {
    assert_eq!(got.len(), want.len(), "{what}: length");
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        close(*g, *w, rtol, &format!("{what}[{i}]"));
    }
}

fn charts(spec: &NetworkSpec, freqs: &[f64], eg: f64) -> Charts {
    let (net, _) = spec.to_network().expect("valid network");
    Charts::new(&net.solve(freqs, eg).expect("solves"))
}

fn volts(cabinets: u32) -> Drive {
    Drive { mode: DriveMode::Volts, level: 2.83, cabinets }
}

/// The prototypes lengthen each duct by 1.46 × the radius of one slot, then load it with the
/// radiator, which counts the outer end a second time; we add only the inner end (`INNER_END`).
const PROTOTYPE_END: f64 = 1.46;

/// Returns the area of one slot of the vent labelled `label` in case `c`.
fn slot_area(c: &Case, label: &str) -> f64 {
    let v = |k: &str| c.values[k];
    match (c.kind.as_str(), label) {
        ("x1", "top slot") => v("top_slot_h") * v("width"),
        ("x1", "bottom slot") => v("bot_slot_h") * v("width"),
        ("mirrored", "rear ports") => v("rear_port_w") * v("depth"),
        ("mtb", "centre vent") => v("centre_slot_w") * v("depth"),
        ("mtb", "outer slots") => v("outer_slot_w") * v("depth"),
        ("f1", "front slot") => v("slot_w") * v("height"),
        other => panic!("unknown vent {other:?}"),
    }
}

/// Returns `spec` with every duct lengthened to the prototypes' end correction, and every
/// radiator a circle, as the prototypes' are.
fn prototype_ends(spec: &NetworkSpec, c: &Case) -> NetworkSpec {
    let mut out = spec.clone();
    for e in &mut out.elements {
        match e {
            ElementSpec::Duct { length, label: Some(label), .. } => {
                *length += (PROTOTYPE_END - INNER_END) * (slot_area(c, label) / PI).sqrt();
            }
            ElementSpec::Radiator { side, .. } => *side = None,
            _ => {}
        }
    }
    out
}

/// The prototypes' Helmholtz tuning of `volume` behind vents `v`.
fn prototype_tuning(v: &Vent, volume: f64) -> f64 {
    let air = Air::default();
    air.c / (2.0 * PI) * (v.area() / (volume * (v.length + PROTOTYPE_END * (v.area_one / PI).sqrt()))).sqrt()
}

#[test]
fn charts_match_the_prototypes() {
    let fx = fixture();
    for c in &fx.cases {
        let what = format!("{} {} {} ×{}", c.kind, c.name, c.driver.name, c.cabinets);
        let b = find(&c.kind).unwrap().build(&c.values, &c.driver, &volts(c.cabinets), &Losses::NONE);
        let got = charts(&prototype_ends(&b.network, c), &fx.freqs, b.voltage);
        for (key, want) in &c.charts.spl {
            all_close(
                &spl_of(&got, key).unwrap_or_else(|| panic!("{what}: no {key}")),
                want,
                1e-9,
                &format!("{what} spl {key}"),
            );
        }
        for (key, want) in &c.charts.air_velocity {
            let o = got.outlets.iter().find(|o| &o.name == key).unwrap_or_else(|| panic!("{what}: no {key}"));
            all_close(&o.air_velocity, want, 1e-9, &format!("{what} air velocity {key}"));
        }
        let n = f64::from(c.cabinets);
        let re: Vec<f64> = got.impedance.iter().map(|z| z.re * n).collect();
        let im: Vec<f64> = got.impedance.iter().map(|z| z.im * n).collect();
        all_close(&re, &c.charts.impedance_re, 1e-9, &format!("{what} Re Z"));
        all_close(&im, &c.charts.impedance_im, 1e-9, &format!("{what} Im Z"));
        all_close(&got.excursion[0], &c.charts.excursion, 1e-9, &format!("{what} excursion"));
    }
}

fn spl_of(c: &Charts, key: &str) -> Option<Vec<f64>> {
    if key == "combined" {
        return Some(c.spl.clone());
    }
    c.outlets.iter().find(|o| o.name == key).map(|o| o.spl.clone())
}

#[test]
fn volumes_warnings_and_tunings_match_the_prototypes() {
    let fx = fixture();
    for c in &fx.cases {
        let what = format!("{} {} {}", c.kind, c.name, c.driver.name);
        let m = c.driver.mounting();
        let v = |k: &str| c.volumes[k];
        let t = |k: &str| c.tuning[k];
        let (got, want): (Vec<f64>, Vec<f64>);
        let warnings;
        match c.kind.as_str() {
            "x1" => {
                let g = x1::Geometry::from_values(&c.values);
                let vol = x1::volumes(&g, g.drivers as u32, &m);
                let (top, bottom) = x1::vents(&g, g.drivers as u32);
                got = vec![
                    vol.upper,
                    vol.lower,
                    vol.slope_len,
                    vol.slope_angle,
                    prototype_tuning(&bottom, vol.lower),
                    prototype_tuning(&top, vol.upper),
                ];
                want = vec![
                    v("upper"),
                    v("lower"),
                    v("slope_len"),
                    v("slope_angle"),
                    t("lower (cone side)"),
                    t("upper (magnet side)"),
                ];
                warnings = vol.warnings;
            }
            "mirrored" => {
                let g = wedge::MirroredGeometry::from_values(&c.values);
                let vol = wedge::mirrored_volumes(&g, &m, 1);
                let f = vol.front;
                let rear = prototype_tuning(&wedge::rear_ports(&g, 1), 2.0 * vol.back_each);
                got = vec![
                    f.s_closed,
                    f.s_driver,
                    f.s_outlet,
                    f.l_stub,
                    f.l_taper,
                    f.volume,
                    vol.back_each,
                    vol.baffle_len,
                    rear,
                ];
                want = ["S_top", "S_driver", "S_mouth", "L_stub", "L_horn", "volume", "back_each", "baffle_len"]
                    .map(v)
                    .into_iter()
                    .chain([t("rear")])
                    .collect();
                warnings = vol.warnings;
            }
            "mtb" | "f1" => {
                let (vol, tunings) = if c.kind == "mtb" {
                    let g = wedge::MtbGeometry::from_values(&c.values);
                    let vol = wedge::mtb_volumes(&g, &m, 1);
                    let centre = wedge::slots(g.centre_slot_w, g.depth, 1, 1, g.centre_slot_l);
                    let outer = wedge::slots(g.outer_slot_w, g.depth, 2, 1, g.outer_slot_l);
                    let tunings = [
                        (prototype_tuning(&centre, vol.cone.volume), t("cone chamber")),
                        (prototype_tuning(&outer, 2.0 * vol.magnet_each), t("magnet chambers")),
                    ];
                    (vol, tunings.to_vec())
                } else {
                    let g = wedge::F1Geometry::from_values(&c.values);
                    let vol = wedge::f1_volumes(&g, &m, 1);
                    let slot = wedge::slots(g.slot_w, g.height, 1, 1, g.lip + g.t);
                    let (fc, qtc) = wedge::sealed_resonance(&c.driver, vol.magnet_each);
                    let tunings =
                        [(prototype_tuning(&slot, vol.cone.volume), t("slot")), (fc, t("fc")), (qtc, t("Qtc"))];
                    (vol, tunings.to_vec())
                };
                let k = vol.cone;
                got = [k.s_closed, k.s_driver, k.s_outlet, k.l_stub, k.l_taper, k.volume, vol.magnet_each]
                    .into_iter()
                    .chain([vol.baffle_len, vol.baffle_angle])
                    .chain(tunings.iter().map(|x| x.0))
                    .collect();
                want = [
                    "S_back",
                    "S_driver",
                    "S_inlet",
                    "L_stub",
                    "L_taper",
                    "volume",
                    "magnet_each",
                    "baffle_len",
                    "baffle_angle",
                ]
                .map(v)
                .into_iter()
                .chain(tunings.iter().map(|x| x.1))
                .collect();
                warnings = vol.warnings;
            }
            other => panic!("unknown type {other}"),
        }
        all_close(&got, &want, 1e-11, &what);
        assert_eq!(warnings, c.warnings, "{what}");
    }
    let warned = fx.cases.iter().filter(|c| !c.warnings.is_empty()).count();
    assert!(warned >= 8, "the fixture should exercise the warnings, {warned} cases do");
}

/// Every enclosure, preset and built-in driver, at 1 and 3 cabinets with losses: the build
/// solves and everything the frontend draws is finite.
#[test]
fn every_build_solves_and_draws() {
    let freqs = drevezak_core::acoustics::log_frequencies(10.0, 500.0, 50);
    for e in enclosures() {
        let s = e.schema();
        assert!(s.params.iter().all(|p| p.min < p.max && (p.min..=p.max).contains(&p.default)), "{}", s.id);
        for preset in &s.presets {
            for d in builtin_drivers() {
                for cabinets in [1, 3] {
                    let what = format!("{} {} {} ×{cabinets}", s.id, preset.name, d.name);
                    let b = e.build(&preset.values, &d, &volts(cabinets), &Losses::default());
                    let c = charts(&b.network, &freqs, b.voltage);
                    assert!(c.spl.iter().chain(&c.excursion[0]).all(|x| x.is_finite()), "{what}");
                    let points = b.section.shapes.iter().flat_map(|s| &s.points).chain(b.handles.iter().map(|h| &h.at));
                    assert!(points.flatten().all(|x| x.is_finite()), "{what}");
                    assert!(!b.readouts.is_empty(), "{what}");
                }
            }
        }
    }
}

/// Dragging a handle onto its own position changes nothing.
#[test]
fn drag_in_place_is_identity() {
    let d = &builtin_drivers()[0];
    for e in enclosures() {
        let s = e.schema();
        for preset in &s.presets {
            let b = e.build(&preset.values, d, &volts(1), &Losses::NONE);
            assert!(!b.handles.is_empty(), "{}", s.id);
            for h in &b.handles {
                let moved = e.drag(&h.id, h.at[0], h.at[1], &preset.values, d);
                for (k, v) in &preset.values {
                    close(moved[k], *v, 1e-9, &format!("{} {} {} {k}", s.id, preset.name, h.id));
                }
            }
        }
    }
}

/// A drag moves the handle where it was dropped.
#[test]
fn drag_lands_where_dropped() {
    let d = &builtin_drivers()[0];
    for e in enclosures() {
        let s = e.schema();
        let values = &s.presets[0].values;
        let b = e.build(values, d, &volts(1), &Losses::NONE);
        for h in &b.handles {
            let to = [h.at[0] + 0.01, h.at[1] - 0.01];
            let moved = e.build(&e.drag(&h.id, to[0], to[1], values, d), d, &volts(1), &Losses::NONE);
            let at = moved.handles.iter().find(|x| x.id == h.id).unwrap().at;
            let what = format!("{} {}", s.id, h.id);
            if h.axis != crate::HandleAxis::Vertical {
                close(at[0], to[0], 1e-6, &what);
            }
            if h.axis != crate::HandleAxis::Horizontal {
                close(at[1], to[1], 1e-6, &what);
            }
        }
    }
}

fn elements<'a>(
    spec: &'a NetworkSpec,
    pick: impl Fn(&ElementSpec) -> bool + 'a,
) -> impl Iterator<Item = &'a ElementSpec> {
    spec.elements.iter().filter(move |e| pick(e))
}

/// The vented box: its duct tunes the box to fB, and the losses follow Small's definitions.
#[test]
fn vented_tuning_and_losses() {
    let d = &builtin_drivers()[0];
    let air = Air::default();
    let e = find("vented").unwrap();
    let values = Values::from([("volume".into(), 0.12), ("fb".into(), 30.0), ("ports".into(), 3.0)]);
    let b = e.build(&values, d, &volts(2), &Losses { ql: Some(7.0), qp: Some(50.0) });
    let duct = elements(&b.network, |e| matches!(e, ElementSpec::Duct { .. })).next().unwrap();
    let ElementSpec::Duct { area, length, .. } = duct else { unreachable!() };
    let (volume, a) = (0.24, (area / 6.0 / PI).sqrt());
    let acoustic = length + OUTER_END * a;
    close(air.c / (2.0 * PI) * (area / (volume * acoustic)).sqrt(), 30.0, 1e-12, "fB");
    let compliance = volume / (air.rho * air.c * air.c);
    let r: Vec<f64> = elements(&b.network, |e| matches!(e, ElementSpec::Branch { .. }))
        .map(|e| if let ElementSpec::Branch { resistance, .. } = e { *resistance } else { 0.0 })
        .collect();
    let mass = air.rho * acoustic / area;
    all_close(&r, &[7.0 / (2.0 * PI * 30.0 * compliance), 2.0 * PI * 30.0 * mass / 50.0], 1e-12, "losses");
}

/// Lossless vented box with no voice-coil inductance: the impedance minimum between the two
/// peaks sits at fB. Lumped Helmholtz ignores the air in the duct (here 7.5 L for 150 L),
/// whose compliance moves it about 1 % lower.
#[test]
fn vented_impedance_minimum_is_fb() {
    let d = &DriverSpec { le: 1e-9, ..builtin_drivers()[0].clone() };
    let b = find("vented").unwrap().build(&Values::new(), d, &volts(1), &Losses::NONE);
    let freqs = drevezak_core::acoustics::log_frequencies(15.0, 60.0, 3000);
    let z: Vec<f64> = charts(&b.network, &freqs, b.voltage).impedance.iter().map(|z| z.norm()).collect();
    let i = (1..z.len() - 1)
        .filter(|&i| z[i] < z[i - 1] && z[i] < z[i + 1])
        .min_by(|&a, &b| z[a].total_cmp(&z[b]))
        .unwrap();
    close(freqs[i], 32.0, 0.015, "impedance minimum");
}

/// Classic types: chambers hold the net volumes; the box holds them plus the driver
/// displacement and the ports' outer volume.
#[test]
fn classic_volumes_add_up() {
    let d = &builtin_drivers()[0];
    let m = d.mounting();
    for id in ["sealed", "vented", "bandpass4", "bandpass6"] {
        let e = find(id).unwrap();
        let values = &e.schema().presets[0].values;
        let b = e.build(values, d, &volts(1), &Losses::NONE);
        let net: f64 = elements(&b.network, |e| matches!(e, ElementSpec::Chamber { .. }))
            .map(|e| if let ElementSpec::Chamber { volume, .. } = e { *volume } else { 0.0 })
            .sum();
        let want: f64 = values.iter().filter(|(k, _)| k.ends_with("volume")).map(|(_, v)| v).sum();
        close(net, want, 1e-12, id);
        let ports: f64 = elements(&b.network, |e| matches!(e, ElementSpec::Duct { .. }))
            .map(|e| {
                let ElementSpec::Duct { area, length, .. } = e else { unreachable!() };
                let count = values.iter().filter(|(k, _)| k.ends_with("ports")).map(|(_, v)| *v).fold(0.0, f64::max);
                let count = if id == "bandpass6" { if *area < 0.01 { 1.0 } else { 2.0 } } else { count };
                let d_one = (4.0 * area / count / PI).sqrt();
                let tube = length - INNER_END * d_one / 2.0;
                count * PI * (d_one + 0.01).powi(2) / 4.0 * tube
            })
            .sum();
        let air: f64 = b
            .section
            .shapes
            .iter()
            .filter(|s| matches!(s.kind, crate::ShapeKind::Rear | crate::ShapeKind::Front))
            .map(|s| crate::geometry::shoelace(&s.points))
            .sum();
        close(air * b.section.depth, net + m.displacement + ports, 1e-12, &format!("{id} gross"));
    }
}

#[test]
fn watts_mode_puts_that_power_into_re() {
    let d = &builtin_drivers()[0];
    let drive = Drive { mode: DriveMode::Watts, level: 100.0, cabinets: 1 };
    close(drive.voltage(d, 2), (100.0 * 4.8 / 2.0_f64).sqrt(), 1e-15, "voltage");
}

#[test]
fn drivers_round_trip_through_json() {
    let all = builtin_drivers();
    let text = serde_json::to_string(&all).unwrap();
    assert!(text.contains("\"Fs\":33.0") && text.contains("\"displacement\":7.0"));
    assert_eq!(serde_json::from_str::<Vec<DriverSpec>>(&text).unwrap(), all);
    assert!(all.iter().all(|d| d.problems().is_empty()));
    let bad = DriverSpec { name: " ".into(), vas: 0.0, ..all[0].clone() };
    assert_eq!(bad.problems(), ["Give the driver a name", "Vas must be greater than 0"]);
}

/// The folded rear-loaded horn: the chamber holds its outline's air minus the driver, and
/// with no losses or inductance the impedance minimum sits at the tuning read-out, which
/// treats the line as exact ducts too (it differs only in the mouth's radiation load).
#[test]
fn rlh_chamber_and_tuning() {
    let d = &DriverSpec { le: 1e-9, ..builtin_drivers()[0].clone() };
    let e = find("rlh").unwrap();
    for cabinets in [1, 4] {
        let b = e.build(&Values::new(), d, &volts(cabinets), &Losses::NONE);
        let chamber: f64 = elements(&b.network, |e| matches!(e, ElementSpec::Chamber { .. }))
            .map(|e| if let ElementSpec::Chamber { volume, .. } = e { *volume } else { 0.0 })
            .sum();
        let rear: f64 = b
            .section
            .shapes
            .iter()
            .filter(|s| s.kind == crate::ShapeKind::Rear)
            .map(|s| crate::geometry::shoelace(&s.points))
            .sum();
        let n = f64::from(cabinets);
        close(chamber, n * (rear * b.section.depth - d.mounting().displacement), 1e-12, "chamber");

        let value = &b.readouts.iter().find(|r| r.label == "Rear chamber").unwrap().value;
        let fb: f64 = value.split("tuned ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap();
        let freqs = drevezak_core::acoustics::log_frequencies(fb / 2.0, fb * 1.5, 3000);
        let z: Vec<f64> = charts(&b.network, &freqs, b.voltage).impedance.iter().map(|z| z.norm()).collect();
        let i = (1..z.len() - 1)
            .filter(|&i| z[i] < z[i - 1] && z[i] < z[i + 1])
            .min_by(|&a, &b| z[a].total_cmp(&z[b]))
            .unwrap();
        eprintln!("rlh ×{cabinets}: {value}; impedance minimum {:.2} Hz", freqs[i]);
        close(freqs[i], fb, 0.02, &format!("impedance minimum ×{cabinets}"));
    }
}

/// The split-path paraflex: the cone chamber holds its outline's air, both paths and the mouth
/// meet at one node, and the read-outs' path lengths are the ducts' (plus the mouth's end
/// correction, which no duct carries).
#[test]
fn paraflex_chamber_and_paths() {
    let d = &builtin_drivers()[0];
    let e = find("paraflex").unwrap();
    for cabinets in [1, 3] {
        let b = e.build(&Values::new(), d, &volts(cabinets), &Losses::NONE);
        let what = format!("paraflex ×{cabinets}");
        let chamber: f64 = elements(&b.network, |e| matches!(e, ElementSpec::Chamber { .. }))
            .map(|e| if let ElementSpec::Chamber { volume, .. } = e { *volume } else { 0.0 })
            .sum();
        let front: f64 = b
            .section
            .shapes
            .iter()
            .filter(|s| s.kind == crate::ShapeKind::Front)
            .map(|s| crate::geometry::shoelace(&s.points))
            .sum();
        close(chamber, f64::from(cabinets) * front * b.section.depth, 1e-12, &format!("{what} chamber"));

        let ducts: Vec<(&str, &str, f64, f64)> = elements(&b.network, |e| matches!(e, ElementSpec::Duct { .. }))
            .map(|e| match e {
                ElementSpec::Duct { a, b, area, length, .. } => (a.as_str(), b.as_str(), *area, *length),
                _ => unreachable!(),
            })
            .collect();
        let at_junction = ducts.iter().filter(|(a, b, ..)| *a == "mouth zone" || *b == "mouth zone").count();
        assert_eq!(at_junction, 3, "{what}: return, bay and mouth meet at the mouth zone");

        // no losses: no loss branches, so the bay duct leaves the driver's rear node, "bay"
        let length = |a: &str| ducts.iter().find(|d| d.0 == a).unwrap().3;
        let mouth_area = ducts.iter().find(|d| d.0 == "mouth zone").unwrap().2;
        let side = elements(&b.network, |e| matches!(e, ElementSpec::Radiator { .. }))
            .find_map(|e| if let ElementSpec::Radiator { side, .. } = e { *side } else { None });
        let end = drevezak_core::acoustics::flange_end(mouth_area, side);
        let long: f64 = ducts.iter().filter(|d| d.0 != "bay").map(|d| d.3).sum::<f64>() + end;
        let short = length("bay") + length("mouth zone") + end;
        let readout_cm = |label: &str| -> f64 {
            let value = &b.readouts.iter().find(|r| r.label == label).unwrap().value;
            value.split(' ').next().unwrap().parse().unwrap()
        };
        close(readout_cm("Long path (cone side)"), (long * 100.0).round(), 1e-12, &format!("{what} long path"));
        close(readout_cm("Short path (magnet side)"), (short * 100.0).round(), 1e-12, &format!("{what} short path"));
    }
}
