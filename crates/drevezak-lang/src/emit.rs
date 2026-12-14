//! Turns an evaluated file into what the app takes: the schema (sliders and presets) and the
//! build (network, section, handles, read-outs, warnings), as the Rust enclosure types do.

use std::collections::{HashSet, VecDeque};

use drevezak_cabinets::geometry::{complement, driver_shapes, shape, spread};
use drevezak_cabinets::{
    Build, Drive, Handle, HandleAxis, Losses, Mount, Net, Param, Preset, Readout, Schema, Section, ShapeKind, Text,
    Values, drive_readout,
};

use crate::ast::{Axis, DeclKind, ElemKind, Element};
use crate::elements::Side;
use crate::eval::{Eval, Failed, R};
use crate::units::{self, Dim, Format};
use crate::value::{Geom, P, Value};
use crate::{Diagnostic, Span};

/// Floors for the solver: 0.1 L, 0.1 cm², 0.1 mm.
const MIN_VOLUME: f64 = 1e-4;
const MIN_AREA: f64 = 1e-5;
const MIN_LENGTH: f64 = 1e-4;

/// Where a vent opens a panel of the box: the side, the extent along it, and a round vent's
/// z ranges.
type Gap = (Side, [f64; 2], Option<Vec<[f64; 2]>>);

/// Keeps `r`'s value, or records that something failed.
fn take<T>(r: R<T>, ok: &mut bool) -> Option<T> {
    r.map_err(|Failed| *ok = false).ok()
}

/// Returns the schema: the type's names, one slider per parameter, and the presets, the
/// defaults first.
pub fn schema(ev: &Eval) -> R<Schema> {
    let prog = ev.prog;
    let Some(e) = prog.enclosure else { return Err(Failed) };
    let DeclKind::Enclosure { id, name } = &prog.decls[e].kind else { unreachable!() };
    let mut ok = true;
    let params: Vec<Param> = prog.params.iter().filter_map(|(i, group)| take(param(ev, *i, group), &mut ok)).collect();
    let defaults: Values = params.iter().map(|p| (p.key.clone(), p.default)).collect();
    let mut presets = Vec::new();
    for d in &prog.decls {
        let DeclKind::Preset { name, values } = &d.kind else { continue };
        let mut v = defaults.clone();
        for (n, x) in values {
            let Some(i) = prog.param_named(&n.text) else { continue };
            if let Some(x) = take(ev.in_param_unit(i, x, "value"), &mut ok) {
                v.insert(n.text.clone(), if prog.is_count(i) { crate::eval::count(x) } else { x });
            }
        }
        presets.push(Preset { name: name.clone(), values: v });
    }
    if presets.first().is_none_or(|p| p.values != defaults) {
        presets.insert(0, Preset { name: "Defaults".into(), values: defaults });
    }
    if !ok {
        return Err(Failed);
    }
    Ok(Schema {
        id: id.text.clone(),
        name: name.clone(),
        description: prog.decls[e].doc.replace('\n', " "),
        params,
        presets,
    })
}

fn param(ev: &Eval, i: usize, group: &str) -> R<Param> {
    let d = &ev.prog.decls[i];
    let DeclKind::Param { name, label, default: default_expr, lo: lo_expr, step, .. } = &d.kind else { unreachable!() };
    let Value::Num(default, _) = ev.param_default(i)? else { unreachable!() };
    let (lo, hi) = ev.bounds(i)?;
    let unit = ev.param_unit(i)?;
    let count = ev.prog.is_count(i);
    let (symbol, scale) = unit.map_or(("", 1.0), |u| (u.symbol, 1.0 / u.factor));
    let step = match step {
        Some(e) => ev.in_param_unit(i, e, "step")? * scale,
        None if count => 1.0,
        None => unit.map_or(0.01, |u| u.step),
    };
    if lo > hi {
        return ev.fail(lo_expr.span, "The range is empty: its low end is above its high end");
    }
    let eps = 1e-9 * (hi - lo).abs().max(1e-9);
    if default < lo - eps || default > hi + eps {
        ev.diags.borrow_mut().push(Diagnostic::warning(default_expr.span, "The default is outside the range"));
    }
    Ok(Param {
        key: name.text.clone(),
        label: label.clone(),
        group: group.to_owned(),
        unit: symbol.into(),
        scale,
        step,
        min: lo,
        max: hi,
        default,
        help: d.doc.replace('\n', " "),
    })
}

/// Returns the label of `el`: its `label` clause, else its name with spaces.
fn label(ev: &Eval, el: &Element) -> R<String> {
    match el.clause("label") {
        Some(e) => {
            let v = ev.expr(e, None)?;
            ev.show(&v, Format::default(), e.span)
        }
        None => Ok(el.name.text.replace('_', " ")),
    }
}

fn num(v: R<Value>) -> R<f64> {
    v.map(|v| match v {
        Value::Num(x, _) => x,
        _ => unreachable!("element fields are numbers"),
    })
}

/// Returns the nodes on the cone side of the drivers: their fronts and whatever ducts and
/// branches join to them.
fn front_nodes(ev: &Eval) -> HashSet<String> {
    let prog = ev.prog;
    let mut seen = HashSet::new();
    let mut todo: VecDeque<String> = prog.elements_of(ElemKind::Driver).map(|(_, d)| d.nodes[0].text.clone()).collect();
    while let Some(n) = todo.pop_front() {
        if n == "open" || n == "air" || !seen.insert(n.clone()) {
            continue;
        }
        for &i in &prog.elements {
            let e = prog.element(i);
            if matches!(e.kind, ElemKind::Duct | ElemKind::Branch) && e.nodes.iter().any(|x| x.text == n) {
                todo.extend(e.nodes.iter().map(|x| x.text.clone()));
            }
        }
    }
    seen
}

/// Builds the file for `drive.cabinets` cabinets with `losses`: every element of one cabinet
/// is put N times in parallel. Fails if any part fails; the errors are in `ev.diags`.
pub fn build(ev: &Eval, drive: &Drive, losses: &Losses) -> R<Build> {
    let prog = ev.prog;
    let n = drive.cabinets.max(1);
    let nf = f64::from(n);
    let mut ok = true;
    let mut net = Net::new(losses);
    let mut warnings = Vec::new();
    let mut marked: HashSet<String> = HashSet::new();
    let node = |name: &str| if name == "air" { "ground".to_owned() } else { name.to_owned() };
    let mut drivers = 0;

    // warnings first: they mark parts of the section
    for d in &prog.decls {
        let DeclKind::Warn(branches) = &d.kind else { continue };
        for b in branches {
            match ev.truth(&b.cond, None) {
                Ok(false) => continue,
                Ok(true) => {
                    let msg = ev.expr(&b.message, None).and_then(|v| ev.show(&v, Format::default(), b.message.span));
                    if let Some(m) = take(msg, &mut ok) {
                        warnings.push(m);
                    }
                    if let Some(on) = &b.on {
                        marked.insert(on.text.clone());
                    }
                }
                Err(Failed) => ok = false,
            }
            break;
        }
    }
    let given: Vec<String> = prog
        .params
        .iter()
        .filter_map(|(i, _)| {
            let DeclKind::Param { name, label, .. } = &prog.decls[*i].kind else { return None };
            let v = num(ev.param(*i)).ok()?;
            let (lo, hi) = ev.bounds(*i).ok()?;
            let eps = 1e-9 * (hi - lo).abs().max(1e-9);
            if (lo - eps..=hi + eps).contains(&v) {
                return None;
            }
            let unit = ev.param_unit(*i).ok()?;
            let show = |x: f64| units::format(x, unit.map_or(Dim::NONE, |u| u.dim), Format { unit, precision: None });
            let (v, lo, hi) = (show(v).ok()?, show(lo).ok()?, show(hi).ok()?);
            Some(format!("{label} ({}) is {v}, outside its range {lo} to {hi}", name.text))
        })
        .collect();
    warnings.extend(given);

    // network
    for &i in &prog.elements {
        let el = prog.element(i);
        let span = el.name.span;
        let Some(name) = take(label(ev, el), &mut ok) else { continue };
        let field = |f: &str| num(ev.elem_field(i, f, span));
        let r = (|| -> R<()> {
            match el.kind {
                ElemKind::Node => {}
                ElemKind::Chamber => {
                    let v = field("volume")?;
                    if v < MIN_VOLUME {
                        warnings.push(format!(
                            "{name}: volume {}; the solver uses 0.1 L",
                            units::format(v, Dim::VOLUME, Format::default()).unwrap_or_default()
                        ));
                    }
                    net.chamber(&el.name.text, v.max(MIN_VOLUME) * nf, &name);
                }
                ElemKind::Duct => {
                    let (area, length) = (field("area")?.max(MIN_AREA), field("length")?);
                    if length < MIN_LENGTH {
                        warnings.push(format!("{name}: length {:.1} mm; the solver uses 0.1 mm", length * 1e3));
                    }
                    let ends: Vec<String> = ["start", "mouth"]
                        .iter()
                        .zip(&el.nodes)
                        .map(
                            |(end, x)| if x.text == "open" { format!("{} {end}", el.name.text) } else { node(&x.text) },
                        )
                        .collect();
                    net.duct(&ends[0], &ends[1], area * nf, length.max(MIN_LENGTH), &name);
                    for (x, end) in el.nodes.iter().zip(&ends) {
                        if x.text == "open" {
                            net.radiator(end, area * nf, n, &name);
                        }
                    }
                }
                ElemKind::Branch => {
                    let c = el.clause("compliance").map(|_| field("compliance")).transpose()?;
                    let (a, b) = (node(&el.nodes[0].text), node(&el.nodes[1].text));
                    net.branch(&a, &b, field("resistance")? / nf, field("mass")? / nf, c.map(|c| c * nf), &name);
                }
                ElemKind::Radiator => {
                    let area = field("area")?.max(MIN_AREA);
                    let count = field("count")? as u32;
                    let joined = match el.clause("joined") {
                        Some(e) => ev.truth(e, None)?,
                        None => false,
                    };
                    net.radiator(&node(&el.nodes[0].text), area * nf, if joined { count } else { count * n }, &name);
                }
                ElemKind::Driver => {
                    let count = field("count")? as u32;
                    drivers += count;
                    let sd = ev.driver.sd * 1e-4 * f64::from(count) * nf;
                    let ends: Vec<String> = ["cone", "rear"]
                        .iter()
                        .zip(&el.nodes)
                        .map(
                            |(end, x)| if x.text == "open" { format!("{} {end}", el.name.text) } else { node(&x.text) },
                        )
                        .collect();
                    net.driver(&ends[0], &ends[1], ev.driver, count * n);
                    for (k, (x, end)) in el.nodes.iter().zip(&ends).enumerate() {
                        if x.text == "open" {
                            let r = if k == 0 { name.clone() } else { format!("{name} rear") };
                            net.radiator(end, sd, count * n, &r);
                        }
                    }
                }
                ElemKind::Vent => {
                    let v = ev.vent_info(i)?;
                    let chamber = ev.vent_chamber(i)?;
                    let volume = num(ev.elem_field(chamber, "volume", span))?.max(MIN_VOLUME);
                    let fb = match el.clause("tuned") {
                        Some(e) => {
                            let (f, d) = ev.num_of(e, None)?;
                            ev.expect_dim(d, Dim::FREQUENCY, e.span, "`tuned`")?;
                            f
                        }
                        None => field("tuning")?,
                    };
                    if v.length < ev.box_geom(span)?.1 {
                        warnings.push(format!("{name}: shorter than the panel it passes through"));
                    }
                    let c = &prog.element(chamber).name.text;
                    net.leak(c, volume * nf, fb);
                    net.vent(c, &v.vents(n), fb, &name);
                }
            }
            Ok(())
        })();
        if r.is_err() {
            ok = false;
        }
    }

    let readouts = readouts(ev, &mut ok);
    let handles = handles(ev, &mut ok);
    let section = take(section(ev, &marked), &mut ok);
    if !ok || ev.diags.borrow().iter().any(Diagnostic::is_error) {
        return Err(Failed);
    }
    let drivers = drivers.max(1);
    let voltage = drive.voltage(ev.driver, drivers);
    let mut readouts = readouts;
    readouts.push(drive_readout(voltage, ev.driver, drivers));
    Ok(Build { network: net.finish(), voltage, section: section.expect("ok"), handles, readouts, warnings })
}

fn readouts(ev: &Eval, ok: &mut bool) -> Vec<Readout> {
    let mut out = Vec::new();
    for d in &ev.prog.decls {
        let DeclKind::Readout { label, value } = &d.kind else { continue };
        let show = |e| ev.expr(e, None).and_then(|v| ev.show(&v, Format::default(), e.span));
        if let (Some(label), Some(value)) = (take(show(label), ok), take(show(value), ok)) {
            out.push(Readout { label, value });
        }
    }
    out
}

fn handles(ev: &Eval, ok: &mut bool) -> Vec<Handle> {
    let mut out = Vec::new();
    for d in &ev.prog.decls {
        let DeclKind::Handle { name, at, axis, .. } = &d.kind else { continue };
        let Some(p) = take(ev.expr(at, None).and_then(|v| ev.point(&v, at.span)), ok) else { continue };
        out.push(Handle {
            id: name.text.clone(),
            at: p,
            axis: match axis {
                None => HandleAxis::Free,
                Some(Axis::X) => HandleAxis::Horizontal,
                Some(Axis::Y) => HandleAxis::Vertical,
            },
            help: d.doc.replace('\n', " "),
        });
    }
    out
}

/// Returns the points of `g` as a polyline: closed shapes end where they start.
fn polyline(g: &Geom) -> Vec<P> {
    let mut pts = g.points();
    if g.area().is_some() && !pts.is_empty() {
        pts.push(pts[0]);
    }
    pts
}

fn section(ev: &Eval, marked: &HashSet<String>) -> R<Section> {
    let prog = ev.prog;
    let mut ok = true;
    let front = front_nodes(ev);
    let depth = if prog.extrude.is_some() { take(ev.extrusion(Span::at(0)), &mut ok).unwrap_or(0.0) } else { 0.0 };
    let boxed = if prog.boxed.is_some() { take(ev.box_geom(Span::at(0)), &mut ok) } else { None };
    let t = boxed.map_or(0.018, |(_, t)| t);
    let mut air = Vec::new();
    let mut ports = Vec::new();
    let mut solid = Vec::new();
    let mut drivers = Vec::new();
    let mut mounts = Vec::new();
    // gaps per side of the box: (from, to, round vent's z ranges)
    let mut gaps: Vec<Gap> = Vec::new();

    for &i in &prog.elements {
        let el = prog.element(i);
        let span = el.name.span;
        let warn = marked.contains(&el.name.text);
        match el.kind {
            ElemKind::Chamber | ElemKind::Duct if el.shape.is_some() => {
                let Some(v) = take(ev.elem_field(i, "shape", span), &mut ok) else { continue };
                let Value::Shape(g) = v else { continue };
                let kind = match el.kind {
                    ElemKind::Duct => ShapeKind::Port,
                    _ if front.contains(&el.name.text) => ShapeKind::Front,
                    _ => ShapeKind::Rear,
                };
                let mut s = shape(kind, g.points());
                s.warn = warn;
                if kind == ShapeKind::Port { ports.push(s) } else { air.push(s) }
            }
            ElemKind::Vent => {
                let Some(v) = take(ev.vent_info(i), &mut ok) else { continue };
                let r = v.rect;
                let mut s = shape(ShapeKind::Port, vec![[r[0], r[1]], [r[2], r[1]], [r[2], r[3]], [r[0], r[3]]]);
                s.warn = warn;
                let z = v.round.map(|c| spread(c, v.size(), depth));
                if let Some(z) = &z {
                    s.z.clone_from(z);
                }
                ports.push(s);
                gaps.push((v.side, v.cross, z));
            }
            ElemKind::Driver if el.clause("at").is_some() => {
                let f = |name: &str| match ev.elem_field(i, name, span) {
                    Ok(Value::Vec2(p, _)) => Ok(p),
                    Ok(_) => unreachable!(),
                    Err(e) => Err(e),
                };
                let (Some(c), Some(u), Some(nrm)) =
                    (take(f("centre"), &mut ok), take(f("along"), &mut ok), take(f("normal"), &mut ok))
                else {
                    continue;
                };
                let Some(count) = take(num(ev.elem_field(i, "count", span)), &mut ok) else { continue };
                let m = ev.driver.mounting();
                drivers.extend(driver_shapes(c, u, nrm, &m, true));
                let count = count as u32;
                mounts.push(Mount {
                    centre: c,
                    normal: nrm,
                    cutout: m.cutout,
                    depth: m.depth,
                    z: (0..count).map(|k| depth * (f64::from(k) + 0.5) / f64::from(count)).collect(),
                });
            }
            _ => {}
        }
    }

    if let Some((r, t)) = boxed {
        solid.extend(box_panels(r, t, depth, &gaps));
    }
    for d in &prog.decls {
        let (kind, e, name) = match &d.kind {
            DeclKind::Panel(e) => (ShapeKind::Panel, e, None),
            DeclKind::Wall { name, shape } => (ShapeKind::Wall, shape, name.as_ref()),
            _ => continue,
        };
        let Some(g) = take(ev.expr(e, None).and_then(|v| ev.shape(&v, e.span)), &mut ok) else { continue };
        let mut s = shape(kind, polyline(&g));
        s.warn = name.is_some_and(|n| marked.contains(&n.text));
        solid.push(s);
    }

    let mut texts = Vec::new();
    for d in &prog.decls {
        let DeclKind::Text { text, at, anchor } = &d.kind else { continue };
        let r = (|| -> R<Text> {
            let v = ev.expr(text, None)?;
            let s = ev.show(&v, Format::default(), text.span)?;
            let p = ev.point(&ev.expr(at, None)?, at.span)?;
            let a = match anchor {
                Some(e) => match ev.expr(e, None)? {
                    Value::Vec2(a, d) if d.concrete() == Dim::NONE || d.is_any() => a,
                    other => {
                        return ev.fail(
                            e.span,
                            format!("An anchor is a pair of fractions like (0.5, 0), not {}", other.type_name()),
                        );
                    }
                },
                None => [0.0, 0.0],
            };
            Ok(Text { text: s, at: p, anchor: a })
        })();
        if let Some(t) = take(r, &mut ok) {
            texts.push(t);
        }
    }

    let view = match prog.view.map(|i| &prog.decls[i].kind) {
        Some(DeclKind::View(v)) => v.clone(),
        _ => "Section".to_owned(),
    };
    let shapes: Vec<_> = air.into_iter().chain(ports).chain(solid).chain(drivers).collect();
    let bounds = match prog.bounds {
        Some(b) => {
            let DeclKind::Bounds(e) = &prog.decls[b].kind else { unreachable!() };
            match take(ev.expr(e, None).and_then(|v| ev.shape(&v, e.span)), &mut ok).as_deref() {
                Some(Geom::Rect(r)) => *r,
                Some(_) => return ev.fail(e.span, "Bounds are a rectangle"),
                None => [0.0; 4],
            }
        }
        None => {
            // a text takes about 30 mm above or below its point
            let text_room = texts.iter().flat_map(|t| [[t.at[0], t.at[1] - 0.03], [t.at[0], t.at[1] + 0.03]]);
            let pts = shapes.iter().flat_map(|s| s.points.iter().copied()).chain(text_room);
            let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
            for p in pts {
                b = [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])];
            }
            if b[0].is_finite() { [b[0] - 0.05, b[1] - 0.05, b[2] + 0.05, b[3] + 0.05] } else { [-0.1, -0.1, 0.1, 0.1] }
        }
    };
    if !ok {
        return Err(Failed);
    }
    Ok(Section { view, shapes, texts, mounts, thickness: t, depth, bounds, plan: false })
}

/// Returns the panels around inner rectangle `r`, of thickness `t`, as centre lines; where a
/// vent passes, a panel opens. Round tubes leave the panel between them, drawn behind.
fn box_panels(r: [f64; 4], t: f64, depth: f64, gaps: &[Gap]) -> Vec<drevezak_cabinets::Shape> {
    let h = t / 2.0;
    let sides = [
        (Side::Bottom, r[1] - h, [r[0] - t, r[2] + t], true),
        (Side::Top, r[3] + h, [r[0] - t, r[2] + t], true),
        (Side::Back, r[0] - h, [r[1] - t, r[3] + t], false),
        (Side::Front, r[2] + h, [r[1] - t, r[3] + t], false),
    ];
    let mut out = Vec::new();
    for (side, at, span, horizontal) in sides {
        let pt = |s: f64| if horizontal { [s, at] } else { [at, s] };
        let mut holes: Vec<&Gap> = gaps.iter().filter(|g| g.0 == side).collect();
        holes.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]));
        let mut from = span[0];
        for (_, [a, b], z) in holes {
            if *a > from {
                out.push(shape(ShapeKind::Panel, vec![pt(from), pt(*a)]));
            }
            if let Some(z) = z {
                let mut between = shape(ShapeKind::Panel, vec![pt(*a), pt(*b)]);
                between.behind = true;
                between.z = complement(z, depth);
                out.push(between);
            }
            from = from.max(*b);
        }
        if from < span[1] {
            out.push(shape(ShapeKind::Panel, vec![pt(from), pt(span[1])]));
        }
    }
    out
}
