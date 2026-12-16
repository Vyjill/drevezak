//! Turns an evaluated file into what the app takes: the schema (sliders and presets) and the
//! build (network, section, handles, read-outs, warnings), as the Rust enclosure types do.

use std::collections::{HashSet, VecDeque};

use drevezak_cabinets::geometry::{complement, driver_shapes, shape, spread};
use drevezak_cabinets::{
    Build, Drive, Front, Handle, HandleAxis, Losses, Mount, Net, Param, Preset, Readout, Schema, Section, ShapeKind,
    Text, Values, drive_readout,
};

use crate::ast::{Axis, DeclKind, ElemKind, Element, End};
use crate::elements::{Side, VentInfo};
use crate::eval::{Eval, Failed, R};
use crate::units::{self, Dim, Format};
use crate::value::{Geom, P, Value, corners};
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

/// Returns the nodes on the cone side of the drivers: their fronts and whatever ducts,
/// branches and lines join to them.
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
            let joins = matches!(e.kind, ElemKind::Duct | ElemKind::Par | ElemKind::Branch | ElemKind::Line);
            if joins && e.nodes.iter().any(|x| x.text == n) {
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
    // the extrusion, along which openings sit in the middle unless spread
    let depth = if prog.extrude.is_some() { ev.extrusion(Span::at(0)).unwrap_or(0.0) } else { 0.0 };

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
            let show =
                |x: f64| units::format(x, unit.map_or(Dim::NONE, |u| u.dim), Format { unit, ..Format::default() });
            let (v, lo, hi) = (show(v).ok()?, show(lo).ok()?, show(hi).ok()?);
            Some(format!("{label} ({}) is {v}, outside its range {lo} to {hi}", name.text))
        })
        .collect();
    warnings.extend(given);
    // floors the solver applies, worth a warning when the file's own warnings say nothing
    let declared = warnings.len();

    // network
    for &i in &prog.elements {
        let el = prog.element(i);
        let span = el.name.span;
        let Some(name) = take(label(ev, el), &mut ok) else { continue };
        let field = |f: &str| num(ev.elem_field(i, f, span));
        net.part(&el.name.text);
        let r = (|| -> R<()> {
            match el.kind {
                ElemKind::Node => {}
                ElemKind::Chamber => {
                    let v = field("volume")?;
                    if v < MIN_VOLUME && declared == 0 {
                        warnings.push(format!(
                            "{name}: volume {}; the solver uses 0.1 L",
                            units::format(v, Dim::VOLUME, Format::default()).unwrap_or_default()
                        ));
                    }
                    net.chamber(&el.name.text, v.max(MIN_VOLUME) * nf, &name);
                }
                ElemKind::Duct | ElemKind::Par => {
                    let (a0, a1) = if el.kind == ElemKind::Duct {
                        let a = field("area")?;
                        (a, a)
                    } else {
                        (field("area_from")?, field("area_to")?)
                    };
                    let (a0, a1, length) = (a0.max(MIN_AREA), a1.max(MIN_AREA), field("length")?);
                    if length < MIN_LENGTH && declared == 0 {
                        warnings.push(format!("{name}: length {:.1} mm; the solver uses 0.1 mm", length * 1e3));
                    }
                    let ends: Vec<String> = ["start", "mouth"]
                        .iter()
                        .zip(&el.nodes)
                        .map(
                            |(end, x)| if x.text == "open" { format!("{} {end}", el.name.text) } else { node(&x.text) },
                        )
                        .collect();
                    if el.kind == ElemKind::Duct {
                        net.duct(&ends[0], &ends[1], a0 * nf, length.max(MIN_LENGTH), &name);
                    } else {
                        net.par(&ends[0], &ends[1], a0 * nf, a1 * nf, length.max(MIN_LENGTH), &name);
                    }
                    for (x, (end, a)) in el.nodes.iter().zip(ends.iter().zip([a0, a1])) {
                        if x.text == "open" {
                            net.radiator(end, a * nf, n, None, &name);
                            net.place(at_clause(ev, el, depth)?.unwrap_or_default());
                        }
                    }
                }
                ElemKind::Line => line_net(ev, i, &name, n, depth, &mut net)?,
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
                    // joined openings span the extrusion: rectangles their area over it high
                    let side = (joined && depth > 0.0).then(|| area / f64::from(count.max(1)) / depth);
                    let count = if joined { count } else { count * n };
                    net.radiator(&node(&el.nodes[0].text), area * nf, count, side, &name);
                    net.place(at_clause(ev, el, depth)?.unwrap_or_default());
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
                            net.radiator(end, sd, count * n, None, &r);
                            if el.clause("at").is_some() {
                                // the cone at the mounting face, its rear a driver's depth behind
                                let behind = if k == 0 { 0.0 } else { ev.driver.mounting().depth };
                                let places = ev.placements(i)?;
                                let z = |j: u32| depth * (f64::from(j) + 0.5) / f64::from(count);
                                net.place(
                                    places
                                        .iter()
                                        .flat_map(|(c, _, nrm)| {
                                            (0..count)
                                                .map(move |j| [c[0] + behind * nrm[0], c[1] + behind * nrm[1], z(j)])
                                        })
                                        .collect(),
                                );
                            }
                        }
                    }
                }
                ElemKind::Vent => {
                    let v = ev.vent_info(i)?;
                    let fb = match ev.clause(el, "tuned", Dim::FREQUENCY)? {
                        Some(f) => f,
                        None => field("tuning")?,
                    };
                    if v.through && v.length < ev.box_geom(span)?.1 {
                        warnings.push(format!("{name}: shorter than the panel it passes through"));
                    }
                    let (start, chamber) = ev.vent_start(i);
                    if let Some(c) = chamber {
                        let volume = num(ev.elem_field(c, "volume", span))?.max(MIN_VOLUME);
                        leak(&mut net, &ev.prog.element(c).name.text, &start, volume * nf, fb);
                        net.part(&el.name.text);
                    }
                    net.vent(&start, &v.vents(n), fb, &name);
                    net.place(mouths(&v, depth));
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

/// Adds the leakage of chamber `chamber`, on node `node`, of volume `volume`, tuned to `fb`: it
/// models that chamber, whichever opening defines it.
fn leak(net: &mut Net, chamber: &str, node: &str, volume: f64, fb: f64) {
    net.part(chamber);
    net.leak(node, volume, fb);
}

/// Adds line `i`, labelled `name`, for `n` cabinets: if it has a tuning, its loss there and
/// its chamber's leakage; its segments; a radiator at an open end. Areas and lengths are
/// floored silently, as the Rust types do.
fn line_net(ev: &Eval, i: usize, name: &str, n: u32, depth: f64, net: &mut Net) -> R<()> {
    let el = ev.prog.element(i);
    let path = el.path.as_ref().expect("the parser gives every line a path");
    let nf = f64::from(n);
    let info = ev.line_info(i)?;
    let end = |e: &End, which: &str| match e {
        End::Node(x) => x.text.clone(),
        End::Closed => format!("{} {which}", el.name.text),
        End::Open(_) => format!("{} mouth", el.name.text),
    };
    let mut from = end(&path.start, "closed start");
    if let Some(fb) = ev.line_tuning(i)? {
        if let Some(c) = ev.line_chamber(i) {
            let volume = num(ev.elem_field(c, "volume", el.name.span))?.max(MIN_VOLUME);
            leak(net, &ev.prog.element(c).name.text, &from, volume * nf, fb);
            net.part(&el.name.text);
        }
        from = net.vent_loss(&from, ev.line_mass(i)?, fb, name);
    }
    let last = info.segs.len() - 1;
    for (k, s) in info.segs.iter().enumerate() {
        let to = if k == last { end(&path.end, "closed end") } else { format!("{} {}", el.name.text, k + 1) };
        let length = (s.length + if k == 0 { info.inner_end } else { 0.0 }).max(MIN_LENGTH);
        let [a0, a1] = s.areas.map(|a| a.max(MIN_AREA) * nf);
        let label = s.label.as_deref().unwrap_or(name);
        if s.par {
            net.par(&from, &to, a0, a1, length, label);
        } else {
            net.duct(&from, &to, a0, length, label);
        }
        from = to;
    }
    if let End::Open(mouth) = &path.end {
        let one = info.segs[last].areas[1].max(MIN_AREA);
        net.radiator(&from, one * nf, if ev.joined(el)? { 1 } else { n }, ev.open_side(el, one)?, mouth);
        let at = match at_clause(ev, el, depth)? {
            Some(at) => at,
            None => info.end.map(|p| vec![[p[0], p[1], depth / 2.0]]).unwrap_or_default(),
        };
        net.place(at);
    }
    Ok(())
}

/// Returns the points of element `el`'s `at` clause, a point or a list of them, at mid
/// extrusion of `depth`; None if it has no `at`.
fn at_clause(ev: &Eval, el: &Element, depth: f64) -> R<Option<Vec<[f64; 3]>>> {
    let Some(e) = el.clause("at") else { return Ok(None) };
    let points: Vec<P> = match ev.expr(e, None)? {
        Value::List(items) if !items.is_empty() => items.iter().map(|p| ev.point(p, e.span)).collect::<R<_>>()?,
        v => vec![ev.point(&v, e.span)?],
    };
    Ok(Some(points.into_iter().map(|p| [p[0], p[1], depth / 2.0]).collect()))
}

/// Returns the mouths of vent `v`, extruded by `depth`: the middle of each duct's outer face,
/// one per tube of a round vent, spread along z as the section draws them; one per slot,
/// at mid extrusion.
fn mouths(v: &VentInfo, depth: f64) -> Vec<[f64; 3]> {
    let zs: Vec<f64> = match v.shape.round {
        Some(c) => spread(c, v.size(), depth).iter().map(|z| (z[0] + z[1]) / 2.0).collect(),
        None => vec![depth / 2.0],
    };
    let mut out = Vec::new();
    for (r, side) in v.shape.rects.iter().zip(&v.sides) {
        let (mx, my) = ((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0);
        let [x, y] = match side {
            Side::Front => [r[2], my],
            Side::Back => [r[0], my],
            Side::Top => [mx, r[3]],
            Side::Bottom => [mx, r[1]],
        };
        out.extend(zs.iter().map(|&z| [x, y, z]));
    }
    out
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
    let t = match (boxed, prog.panels) {
        (Some((_, t)), _) => t,
        (None, Some(i)) => {
            let DeclKind::Panels(e) = &prog.decls[i].kind else { unreachable!() };
            let t =
                ev.num_of(e, None).and_then(|(t, d)| ev.expect_dim(d, Dim::LENGTH, e.span, "A thickness").map(|()| t));
            take(t, &mut ok).unwrap_or(0.018)
        }
        (None, None) => 0.018,
    };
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
        let fill = take(ev.fill(el), &mut ok).flatten();
        let mut put = |kind: ShapeKind, g: &Geom| {
            for part in g.parts() {
                let mut s = shape(kind, part.points()).of(&el.name.text);
                s.warn = warn;
                if kind == ShapeKind::Port { ports.push(s) } else { air.push(s) }
            }
        };
        match el.kind {
            ElemKind::Chamber | ElemKind::Duct if el.shape.is_some() => {
                let Some(v) = take(ev.elem_field(i, "shape", span), &mut ok) else { continue };
                let Value::Shape(g) = v else { continue };
                let kind = match el.kind {
                    _ if fill.is_some() => fill.expect("checked"),
                    ElemKind::Duct => ShapeKind::Port,
                    _ if front.contains(&el.name.text) => ShapeKind::Front,
                    _ => ShapeKind::Rear,
                };
                put(kind, &g);
            }
            ElemKind::Line => {
                let kind = fill.unwrap_or(ShapeKind::Port);
                if let Some(e) = el.clause("shape") {
                    let Some(g) = take(ev.expr(e, None).and_then(|v| ev.shape(&v, e.span)), &mut ok) else { continue };
                    put(kind, &g);
                }
                let Some(info) = take(ev.line_info(i), &mut ok) else { continue };
                for g in &info.outlines {
                    put(kind, g);
                }
            }
            ElemKind::Vent => {
                let Some(v) = take(ev.vent_info(i), &mut ok) else { continue };
                let z = v.shape.round.map(|c| spread(c, v.size(), depth));
                for ((r, side), cross) in v.shape.rects.iter().zip(&v.sides).zip(&v.cross) {
                    let mut s = shape(ShapeKind::Port, corners(r)).of(&el.name.text);
                    s.warn = warn;
                    if let Some(z) = &z {
                        s.z.clone_from(z);
                    }
                    ports.push(s);
                    gaps.push((*side, *cross, z.clone()));
                }
            }
            ElemKind::Driver if el.clause("at").is_some() => {
                let (Some(places), Some(count)) = (take(ev.placements(i), &mut ok), take(ev.count_clause(el), &mut ok))
                else {
                    continue;
                };
                let m = ev.driver.mounting();
                for (c, u, nrm) in places {
                    drivers.extend(driver_shapes(c, u, nrm, &m, true).into_iter().map(|s| s.of(&el.name.text)));
                    mounts.push(Mount {
                        part: Some(el.name.text.clone()),
                        centre: c,
                        normal: nrm,
                        cutout: m.cutout,
                        depth: m.depth,
                        z: (0..count).map(|k| depth * (f64::from(k) + 0.5) / f64::from(count)).collect(),
                    });
                }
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
        for part in g.parts() {
            let mut s = shape(kind, polyline(part));
            if let Some(n) = name {
                s.warn = marked.contains(&n.text);
                s.part = Some(n.text.clone());
            }
            solid.push(s);
        }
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

    let (view, plan, front) = match prog.view.map(|i| &prog.decls[i].kind) {
        Some(DeclKind::View { caption, plan, front }) => (caption.clone(), *plan, *front),
        _ => ("Section".to_owned(), false, Front::Right),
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
    Ok(Section { view, shapes, texts, mounts, thickness: t, depth, bounds, plan, front })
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
