//! The built-in types written in the language (`enclosures/*.dvz`) against the Rust types
//! they port: the same schema and, for every preset, built-in driver, array size and loss
//! setting, the same charts, read-outs, warnings, handles and section. Drags are compared
//! for small moves, where neither side clamps.

use std::f64::consts::PI;

use drevezak_cabinets::{
    Build, Drive, DriveMode, DriverSpec, HandleAxis, Losses, Schema, ShapeKind, Values, builtin_drivers, find,
};
use drevezak_core::Charts;
use drevezak_core::acoustics::log_frequencies;

use crate::{ENCLOSURES, build, drag, schema};

/// The parameters whose Rust unit is degrees: the language keeps angles in radians.
fn degrees(s: &Schema) -> Vec<String> {
    s.params.iter().filter(|p| p.unit == "°").map(|p| p.key.clone()).collect()
}

/// Returns Rust values `v` as the language takes them, angles in radians.
fn to_lang(deg: &[String], v: &Values) -> Values {
    v.iter().map(|(k, x)| (k.clone(), if deg.contains(k) { x * PI / 180.0 } else { *x })).collect()
}

#[test]
fn port_converts_angles() {
    let v: Values = [("baffle_angle".to_owned(), -10.0), ("width".to_owned(), 1.2)].into();
    let (src, got) = crate::port("mirrored", &v).expect("a port");
    assert!(src.contains("enclosure mirrored"));
    assert!((got["baffle_angle"] + 10f64.to_radians()).abs() < 1e-15 && got["width"] == 1.2);
    assert!(crate::port("nope", &v).is_none());
}

fn close(a: f64, b: f64, rtol: f64) -> bool {
    (a - b).abs() <= rtol * a.abs().max(b.abs()) + 1e-9 || (a.is_nan() && b.is_nan())
}

/// Collects differences, so one run shows them all.
#[derive(Default)]
struct Diffs(Vec<String>);

impl Diffs {
    fn eq<T: PartialEq + std::fmt::Debug>(&mut self, what: &str, rust: T, lang: T) {
        if rust != lang {
            self.0.push(format!("{what}: rust {rust:?}, lang {lang:?}"));
        }
    }

    fn num(&mut self, what: &str, rust: f64, lang: f64, rtol: f64) {
        if !close(rust, lang, rtol) {
            self.0.push(format!("{what}: rust {rust}, lang {lang}"));
        }
    }

    fn nums(&mut self, what: &str, rust: &[f64], lang: &[f64], rtol: f64) {
        if rust.len() != lang.len() {
            self.0.push(format!("{what}: rust {} values, lang {}", rust.len(), lang.len()));
            return;
        }
        if let Some(i) = (0..rust.len()).find(|&i| !close(rust[i], lang[i], rtol)) {
            self.0.push(format!("{what}[{i}]: rust {}, lang {}", rust[i], lang[i]));
        }
    }

    fn check(self, case: &str) {
        let n = self.0.len();
        let shown: Vec<_> = self.0.into_iter().take(40).collect();
        assert!(n == 0, "{case}: {n} differences\n{}", shown.join("\n"));
    }
}

fn same_schema(d: &mut Diffs, r: &Schema, l: &Schema) {
    let deg = degrees(r);
    d.eq("id", &r.id, &l.id);
    d.eq("name", &r.name, &l.name);
    d.eq("description", &r.description, &l.description);
    d.eq("params", r.params.iter().map(|p| &p.key).collect::<Vec<_>>(), l.params.iter().map(|p| &p.key).collect());
    for (a, b) in r.params.iter().zip(&l.params) {
        let k = &a.key;
        d.eq(&format!("{k}.label"), &a.label, &b.label);
        d.eq(&format!("{k}.group"), &a.group, &b.group);
        d.eq(&format!("{k}.unit"), &a.unit, &b.unit);
        d.eq(&format!("{k}.help"), &a.help, &b.help);
        // shown: SI × scale, whichever SI unit each keeps
        let shown = |p: &drevezak_cabinets::Param, x: f64| x * p.scale;
        d.num(&format!("{k}.step"), a.step, b.step, 1e-12);
        d.num(&format!("{k}.min"), shown(a, a.min), shown(b, b.min), 1e-12);
        d.num(&format!("{k}.max"), shown(a, a.max), shown(b, b.max), 1e-12);
        d.num(&format!("{k}.default"), shown(a, a.default), shown(b, b.default), 1e-12);
    }
    d.eq("presets", r.presets.iter().map(|p| &p.name).collect::<Vec<_>>(), l.presets.iter().map(|p| &p.name).collect());
    for (a, b) in r.presets.iter().zip(&l.presets) {
        let want = to_lang(&deg, &a.values);
        d.eq(&format!("preset {:?} keys", a.name), want.keys().collect::<Vec<_>>(), b.values.keys().collect());
        for (k, x) in &want {
            d.num(&format!("preset {:?} {k}", a.name), *x, b.values.get(k).copied().unwrap_or(f64::NAN), 1e-12);
        }
    }
}

fn charts(b: &Build, freqs: &[f64]) -> Charts {
    let (net, _) = b.network.to_network().expect("valid network");
    Charts::new(&net.solve(freqs, b.voltage).expect("solves"))
}

fn same_build(d: &mut Diffs, r: &Build, l: &Build, freqs: &[f64]) {
    d.num("voltage", r.voltage, l.voltage, 1e-12);
    d.eq("readouts", &r.readouts, &l.readouts);
    d.eq("warnings", &r.warnings, &l.warnings);
    d.eq("handles", r.handles.len(), l.handles.len());
    for (a, b) in r.handles.iter().zip(&l.handles) {
        d.eq("handle id", a.id.replace(' ', "_"), b.id.clone());
        d.nums(&format!("handle {} at", a.id), &a.at, &b.at, 1e-12);
        d.eq(&format!("handle {} axis", a.id), a.axis, b.axis);
        d.eq(&format!("handle {} help", a.id), &a.help, &b.help);
    }

    let (rs, ls) = (&r.section, &l.section);
    d.eq("view", &rs.view, &ls.view);
    d.eq("plan", rs.plan, ls.plan);
    d.eq("front", rs.front, ls.front);
    d.num("thickness", rs.thickness, ls.thickness, 1e-12);
    d.num("depth", rs.depth, ls.depth, 1e-12);
    d.nums("bounds", &rs.bounds, &ls.bounds, 1e-12);
    d.eq("texts", rs.texts.len(), ls.texts.len());
    for (a, b) in rs.texts.iter().zip(&ls.texts) {
        d.eq("text", &a.text, &b.text);
        d.nums(&format!("text {:?} at", a.text), &a.at, &b.at, 1e-12);
        d.nums(&format!("text {:?} anchor", a.text), &a.anchor, &b.anchor, 1e-12);
    }
    d.eq("mounts", rs.mounts.len(), ls.mounts.len());
    for (k, (a, b)) in rs.mounts.iter().zip(&ls.mounts).enumerate() {
        d.nums(&format!("mount {k} centre"), &a.centre, &b.centre, 1e-12);
        d.nums(&format!("mount {k} normal"), &a.normal, &b.normal, 1e-12);
        d.nums(&format!("mount {k} z"), &a.z, &b.z, 1e-12);
        d.num(&format!("mount {k} cutout"), a.cutout, b.cutout, 1e-12);
        d.eq(&format!("mount {k} part"), &a.part, &b.part);
    }
    // which part each element models, as a multiset: the order may differ
    let parts = |b: &Build| {
        let mut p: Vec<String> = b
            .network
            .elements
            .iter()
            .map(|e| {
                let kind = serde_json::to_value(e).ok().and_then(|v| v["type"].as_str().map(str::to_owned));
                format!("{} {:?}", kind.unwrap_or_default(), e.part())
            })
            .collect();
        p.sort();
        p
    };
    d.eq("element parts", parts(r), parts(l));
    // shapes as a multiset, points to the nanometre: draw order within a kind may differ.
    // Degenerate geometry, which always warns, may draw differently: then only the kinds.
    let exact = r.warnings.is_empty();
    let key = |s: &drevezak_cabinets::Shape| {
        let nm = |x: f64| (x * 1e9).round() as i64;
        let pts: Vec<[i64; 2]> = s.points.iter().map(|p| [nm(p[0]), nm(p[1])]).collect();
        // a polyline read either way, a polygon from any corner either way round, is the same
        let back: Vec<[i64; 2]> = pts.iter().rev().copied().collect();
        let pts = if matches!(s.kind, ShapeKind::Panel | ShapeKind::Wall) {
            pts.min(back)
        } else {
            (0..pts.len().max(1))
                .flat_map(|k| {
                    [&pts, &back].map(|p| p.iter().cycle().skip(k).take(p.len()).copied().collect::<Vec<_>>())
                })
                .min()
                .unwrap_or_default()
        };
        let z: Vec<[i64; 2]> = s.z.iter().map(|p| [nm(p[0]), nm(p[1])]).collect();
        let kind = format!("{:?} warn={} behind={} part={:?}", s.kind, s.warn, s.behind, s.part);
        if exact { format!("{kind} {pts:?} z={z:?}") } else { kind }
    };
    let mut want: Vec<String> = rs.shapes.iter().map(key).collect();
    let mut got: Vec<String> = ls.shapes.iter().map(key).collect();
    want.sort();
    got.sort();
    if want != got {
        let only = |a: &[String], b: &[String]| a.iter().filter(|x| !b.contains(x)).cloned().collect::<Vec<_>>();
        d.0.push(format!(
            "shapes only in rust: {:#?}\nshapes only in lang: {:#?}",
            only(&want, &got),
            only(&got, &want)
        ));
    }

    let (cr, cl) = (charts(r, freqs), charts(l, freqs));
    let rtol = 1e-9;
    d.nums("spl", &cr.spl, &cl.spl, rtol);
    d.nums("power", &cr.power, &cl.power, rtol);
    d.nums("phase", &cr.phase, &cl.phase, rtol);
    d.nums("group delay", &cr.group_delay, &cl.group_delay, 1e-7);
    let re = |c: &Charts| c.impedance.iter().map(|z| z.re).collect::<Vec<_>>();
    let im = |c: &Charts| c.impedance.iter().map(|z| z.im).collect::<Vec<_>>();
    d.nums("impedance re", &re(&cr), &re(&cl), rtol);
    d.nums("impedance im", &im(&cr), &im(&cl), rtol);
    d.eq("excursions", cr.excursion.len(), cl.excursion.len());
    for (a, b) in cr.excursion.iter().zip(&cl.excursion) {
        d.nums("excursion", a, b, rtol);
    }
    let names = |c: &Charts| {
        let mut n: Vec<String> = c.outlets.iter().map(|o| o.name.clone()).collect();
        n.sort();
        n
    };
    d.eq("outlets", names(&cr), names(&cl));
    for a in &cr.outlets {
        let Some(b) = cl.outlets.iter().find(|o| o.name == a.name) else { continue };
        d.nums(&format!("{} spl", a.name), &a.spl, &b.spl, rtol);
        d.nums(&format!("{} power", a.name), &a.power, &b.power, rtol);
        d.nums(&format!("{} air velocity", a.name), &a.air_velocity, &b.air_velocity, rtol);
    }
}

/// Moves every handle a little from where the build puts it, in both, and compares.
fn same_drags(
    d: &mut Diffs,
    rust: &dyn drevezak_cabinets::Enclosure,
    src: &str,
    deg: &[String],
    v: &Values,
    b: &Build,
    driver: &DriverSpec,
) {
    for h in &b.handles {
        let (dx, dy) = match h.axis {
            HandleAxis::Free => (0.003, -0.002),
            HandleAxis::Horizontal => (0.003, 0.0),
            HandleAxis::Vertical => (0.0, -0.002),
        };
        let (x, y) = (h.at[0] + dx, h.at[1] + dy);
        let mut want = v.clone();
        want.extend(rust.drag(&h.id, x, y, v, driver));
        let want = to_lang(deg, &want);
        let got = drag(src, &h.id.replace(' ', "_"), x, y, &to_lang(deg, v), driver);
        for (k, w) in &want {
            d.num(&format!("drag {} {k}", h.id), *w, got.get(k).copied().unwrap_or(f64::NAN), 1e-6);
        }
    }
}

/// Checks the port of Rust type `id` in `ENCLOSURES`.
fn check(id: &str) {
    let freqs = log_frequencies(10.0, 500.0, 40);
    let drivers = builtin_drivers();
    let (_, src) = ENCLOSURES.iter().find(|(i, _)| *i == id).expect("a port");
    let rust = find(id).expect("a Rust type");
    let rs = rust.schema();
    let deg = degrees(&rs);
    let ls = schema(src).unwrap_or_else(|e| panic!("{id}: {e:#?}"));
    let mut d = Diffs::default();
    same_schema(&mut d, &rs, &ls);
    d.check(&format!("{id} schema"));
    for preset in &rs.presets {
        for driver in &drivers {
            // each parameter at its ends, where the warnings are. One cabinet: the Rust types
            // floor degenerate areas per cabinet or per array, the language per cabinet.
            for p in &rs.params {
                for x in [p.min, p.max] {
                    let mut v = preset.values.clone();
                    v.insert(p.key.clone(), x);
                    let drive = Drive { mode: DriveMode::Volts, level: 2.83, cabinets: 1 };
                    let r = rust.build(&v, driver, &drive, &Losses::default());
                    let l = build(src, &to_lang(&deg, &v), driver, &drive, &Losses::default())
                        .unwrap_or_else(|e| panic!("{id}: {e:#?}"));
                    let mut d = Diffs::default();
                    same_build(&mut d, &r, &l, &freqs);
                    d.check(&format!("{id}, {:?} with {} = {x}, {}", preset.name, p.key, driver.name));
                }
            }
            for cabinets in [1, 2, 3] {
                for losses in [Losses::NONE, Losses::default()] {
                    let drive = Drive { mode: DriveMode::Watts, level: 10.0, cabinets };
                    let r = rust.build(&preset.values, driver, &drive, &losses);
                    let l = build(src, &to_lang(&deg, &preset.values), driver, &drive, &losses)
                        .unwrap_or_else(|e| panic!("{id}: {e:#?}"));
                    let mut d = Diffs::default();
                    same_build(&mut d, &r, &l, &freqs);
                    if cabinets == 1 && losses == Losses::NONE {
                        same_drags(&mut d, rust, src, &deg, &preset.values, &r, driver);
                    }
                    d.check(&format!("{id}, {:?}, {}, {cabinets} cabinets, {losses:?}", preset.name, driver.name));
                }
            }
        }
    }
}

macro_rules! ports {
    ($($id:ident),*) => {
        $(#[test]
        fn $id() {
            check(stringify!($id));
        })*

        #[test]
        fn every_rust_type_is_ported() {
            let ported: Vec<&str> = ENCLOSURES.iter().map(|(id, _)| *id).collect();
            let rust: Vec<String> = drevezak_cabinets::enclosures().iter().map(|e| e.schema().id).collect();
            assert_eq!(ported, rust, "ENCLOSURES follows the Rust types' menu order");
            assert_eq!(ported, [$(stringify!($id)),*], "every port has its test");
        }
    };
}

ports!(sealed, vented, bandpass4, bandpass6, rlh, th, paraflex, x1, mirrored, mtb, f1);
