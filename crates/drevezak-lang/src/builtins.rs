//! Built-in functions, methods and fields of values. The acoustic ones wrap the cabinets
//! crate, so the physics keeps one implementation.

use std::f64::consts::PI;
use std::rc::Rc;

use drevezak_cabinets::{INNER_END, sealed_resonance, vent_length};
use drevezak_core::acoustics::flange_end;

use crate::Span;
use crate::eval::{Args, Eval, R};
use crate::units::Dim;
use crate::value::{Geom, P, Seg, Segs, Value, VentShape};

impl Args {
    /// Returns argument `i`, or the one named `name`.
    fn get(&self, i: usize, name: &str) -> Option<(&Value, Span)> {
        self.pos
            .get(i)
            .map(|(v, s)| (v, *s))
            .or_else(|| self.named.iter().find(|(n, ..)| n == name).map(|(_, v, s)| (v, *s)))
    }

    /// Returns argument `i` (or `name`), reporting it missing from function `f`.
    fn need(&self, ev: &Eval, f: &str, i: usize, name: &str) -> R<(&Value, Span)> {
        self.get(i, name).ok_or_else(|| ev.report(self.span, format!("`{f}` needs its argument `{name}`")))
    }

    /// Fails if `f` got more than `names` arguments, or a named one it does not take.
    fn only(&self, ev: &Eval, f: &str, names: &[&str]) -> R<()> {
        if self.pos.len() > names.len() {
            let (_, span) = self.pos[names.len()];
            return ev.fail(span, format!("`{f}` takes {} argument(s): {}", names.len(), names.join(", ")));
        }
        for (n, _, span) in &self.named {
            if !names.contains(&n.as_str()) {
                return ev.fail(*span, format!("`{f}` has no argument `{n}`; it takes {}", names.join(", ")));
            }
        }
        Ok(())
    }

    fn num(&self, ev: &Eval, f: &str, i: usize, name: &str) -> R<(f64, Dim, Span)> {
        let (v, s) = self.need(ev, f, i, name)?;
        let (x, d) = ev.num(v, s)?;
        Ok((x, d, s))
    }

    /// Returns argument `i` (or `name`), a number of dimension `dim`.
    fn of(&self, ev: &Eval, f: &str, i: usize, name: &str, dim: Dim) -> R<f64> {
        let (x, d, s) = self.num(ev, f, i, name)?;
        ev.expect_dim(d, dim, s, &format!("`{name}`"))?;
        Ok(x)
    }

    /// Returns the items of a variadic call: one list, or the positional arguments.
    fn items(&self) -> Vec<(Value, Span)> {
        match self.pos.as_slice() {
            [(Value::List(l), s)] => l.iter().map(|v| (v.clone(), *s)).collect(),
            _ => self.pos.clone(),
        }
    }
}

/// Calls built-in `f` with `a`.
pub fn call(ev: &Eval, f: &str, a: Args) -> R<Value> {
    let plain = |x: f64| Value::Num(x, Dim::NONE);
    match f {
        "sqrt" | "cbrt" => {
            a.only(ev, f, &["x"])?;
            let (x, d, s) = a.num(ev, f, 0, "x")?;
            let p = if f == "sqrt" { 0.5 } else { 1.0 / 3.0 };
            if f == "sqrt" && x < 0.0 {
                return ev.fail(s, "Square root of a negative number");
            }
            let Some(dim) = d.pow(p) else {
                return ev.fail(s, format!("`{f}` of {}: its unit would not be whole", d.name()));
            };
            Ok(Value::Num(if f == "sqrt" { x.sqrt() } else { x.cbrt() }, dim))
        }
        "sin" | "cos" | "tan" | "exp" | "log" => {
            a.only(ev, f, &["x"])?;
            let x = a.of(ev, f, 0, "x", Dim::NONE)?;
            let v = match f {
                "sin" => x.sin(),
                "cos" => x.cos(),
                "tan" => x.tan(),
                "exp" => x.exp(),
                _ => x.ln(),
            };
            if !v.is_finite() {
                return ev.fail(a.span, format!("`{f}` is not defined there"));
            }
            Ok(plain(v))
        }
        "floor" | "ceil" | "round" if !matches!(a.pos.first(), Some((Value::Shape(_), _))) => {
            a.only(ev, f, &["x"])?;
            let x = a.of(ev, f, 0, "x", Dim::NONE)?;
            Ok(plain(match f {
                "floor" => x.floor(),
                "ceil" => x.ceil(),
                _ => x.round(),
            }))
        }
        "atan2" | "hypot" => {
            a.only(ev, f, &["y", "x"])?;
            let (y, dy, _) = a.num(ev, f, 0, "y")?;
            let (x, dx, s) = a.num(ev, f, 1, "x")?;
            let Some(d) = dy.unify(dx) else {
                return ev
                    .fail(s, format!("`{f}` takes two values of one dimension, not {} and {}", dy.name(), dx.name()));
            };
            Ok(if f == "atan2" { plain(y.atan2(x)) } else { Value::Num(y.hypot(x), d) })
        }
        "abs" => {
            a.only(ev, f, &["x"])?;
            let (x, d, _) = a.num(ev, f, 0, "x")?;
            Ok(Value::Num(x.abs(), d))
        }
        "min" | "max" | "sum" => {
            if !a.named.is_empty() {
                return ev.fail(a.named[0].2, format!("`{f}` takes no named arguments"));
            }
            let items = a.items();
            if items.is_empty() && f != "sum" {
                return ev.fail(a.span, format!("`{f}` of nothing"));
            }
            let mut acc: Option<(f64, Dim)> = None;
            for (v, s) in &items {
                let (x, d) = ev.num(v, *s)?;
                acc = Some(match acc {
                    None => (x, d),
                    Some((y, dy)) => {
                        let Some(dim) = dy.unify(d) else {
                            return ev.fail(*s, format!("`{f}` mixes {} and {}", dy.name(), d.name()));
                        };
                        let v = match f {
                            "min" => y.min(x),
                            "max" => y.max(x),
                            _ => y + x,
                        };
                        (v, dim)
                    }
                });
            }
            let (v, d) = acc.unwrap_or((0.0, Dim::ANY));
            Ok(Value::Num(v, d))
        }
        "clamp" => {
            a.only(ev, f, &["x", "lo", "hi"])?;
            let (x, d, _) = a.num(ev, f, 0, "x")?;
            let lo = a.of(ev, f, 1, "lo", d)?;
            let hi = a.of(ev, f, 2, "hi", d)?;
            Ok(Value::Num(x.max(lo).min(hi), d))
        }
        "any" | "all" => {
            let mut out = f == "all";
            for (v, s) in a.items() {
                let Value::Bool(b) = v else {
                    return ev.fail(s, format!("`{f}` takes true or false values, found {}", v.type_name()));
                };
                if f == "any" {
                    out |= b;
                } else {
                    out &= b;
                }
            }
            Ok(Value::Bool(out))
        }
        "len" => {
            a.only(ev, f, &["list"])?;
            let (v, s) = a.need(ev, f, 0, "list")?;
            match v {
                Value::List(l) => Ok(plain(l.len() as f64)),
                Value::Str(t) => Ok(plain(t.chars().count() as f64)),
                other => ev.fail(s, format!("`len` takes a list, not {}", other.type_name())),
            }
        }
        "rect" => {
            a.only(ev, f, &["a", "b"])?;
            let (p, ps) = a.need(ev, f, 0, "a")?;
            let (q, qs) = a.need(ev, f, 1, "b")?;
            let (p, q) = (ev.point(p, ps)?, ev.point(q, qs)?);
            Ok(shape(Geom::Rect([p[0].min(q[0]), p[1].min(q[1]), p[0].max(q[0]), p[1].max(q[1])])))
        }
        "poly" | "path" => {
            if !a.named.is_empty() {
                return ev.fail(a.named[0].2, format!("`{f}` takes points only"));
            }
            let pts: Vec<P> = a.items().iter().map(|(v, s)| ev.point(v, *s)).collect::<R<_>>()?;
            let least = if f == "poly" { 3 } else { 2 };
            if pts.len() < least {
                return ev.fail(a.span, format!("`{f}` needs at least {least} points"));
            }
            Ok(shape(if f == "poly" { Geom::Poly(pts) } else { Geom::Path(pts) }))
        }
        "segment" => {
            a.only(ev, f, &["a", "b"])?;
            let (p, ps) = a.need(ev, f, 0, "a")?;
            let (q, qs) = a.need(ev, f, 1, "b")?;
            Ok(shape(Geom::Segment(ev.point(p, ps)?, ev.point(q, qs)?)))
        }
        "area" | "length" => {
            a.only(ev, f, &["shape"])?;
            let (v, s) = a.need(ev, f, 0, "shape")?;
            let g = ev.shape(v, s)?;
            field(ev, &Value::Shape(g), f, s)
        }
        "mirror" => {
            a.only(ev, f, &["value", "x", "y"])?;
            let (v, _) = a.need(ev, f, 0, "value")?;
            let axis = match (a.get(usize::MAX, "x"), a.get(usize::MAX, "y")) {
                (Some(_), Some((_, s))) => return ev.fail(s, "`mirror` takes `x=` or `y=`, not both"),
                (None, Some(_)) => (1, a.of(ev, f, usize::MAX, "y", Dim::LENGTH)?),
                (Some(_), None) => (0, a.of(ev, f, usize::MAX, "x", Dim::LENGTH)?),
                (None, None) => (0, 0.0),
            };
            mirror(ev, v, axis, a.span)
        }
        "translate" => {
            a.only(ev, f, &["value", "by"])?;
            let (v, _) = a.need(ev, f, 0, "value")?;
            let (by, bs) = a.need(ev, f, 1, "by")?;
            let by = ev.point(by, bs)?;
            translate(ev, v, by, a.span)
        }
        "duct" | "par" => {
            let names: &[&str] =
                if f == "duct" { &["area", "length", "label"] } else { &["from", "to", "length", "label"] };
            a.only(ev, f, names)?;
            let n = names.len() - 1;
            let areas = if f == "duct" {
                let s = a.of(ev, f, 0, "area", Dim::AREA)?;
                [s, s]
            } else {
                [a.of(ev, f, 0, "from", Dim::AREA)?, a.of(ev, f, 1, "to", Dim::AREA)?]
            };
            let length = a.of(ev, f, n - 1, "length", Dim::LENGTH)?;
            let label = match a.get(n, "label") {
                Some((v, s)) => Some(label(ev, v, s)?),
                None => None,
            };
            let seg = Seg { areas, length, par: f == "par", label };
            Ok(Value::Segs(Rc::new(Segs { segs: vec![seg], outlines: Vec::new(), end: None })))
        }
        "channel" => {
            a.only(ev, f, &["points", "heights", "labels"])?;
            let (v, s) = a.need(ev, f, 0, "points")?;
            let Value::List(items) = v else {
                return ev
                    .fail(s, format!("`channel` takes a list of points along its centre line, not {}", v.type_name()));
            };
            let pts: Vec<P> = items.iter().map(|p| ev.point(p, s)).collect::<R<_>>()?;
            if pts.len() < 2 {
                return ev.fail(s, "`channel` needs at least two points");
            }
            let legs = pts.len() - 1;
            let (hv, hs) = a.need(ev, f, 1, "heights")?;
            let heights: Vec<f64> = match hv {
                Value::List(h) => h
                    .iter()
                    .map(|x| {
                        let (v, d) = ev.num(x, hs)?;
                        ev.expect_dim(d, Dim::LENGTH, hs, "A height").map(|()| v)
                    })
                    .collect::<R<_>>()?,
                other => {
                    return ev
                        .fail(hs, format!("`heights` is a list of lengths, one per leg, not {}", other.type_name()));
                }
            };
            if heights.len() != legs {
                return ev.fail(hs, format!("`heights` needs one height per leg: {legs}, not {}", heights.len()));
            }
            let labels: Vec<Option<String>> = match a.get(2, "labels") {
                None => vec![None; legs],
                Some((Value::List(l), ls)) if l.len() == legs => {
                    l.iter().map(|x| label(ev, x, ls).map(Some)).collect::<R<_>>()?
                }
                Some((_, ls)) => return ev.fail(ls, format!("`labels` needs one string per leg: {legs}")),
            };
            let z = ev.extrusion(a.span)?;
            let segs = (0..legs)
                .map(|k| Seg {
                    areas: [heights[k] * z; 2],
                    length: (pts[k + 1][0] - pts[k][0]).hypot(pts[k + 1][1] - pts[k][1]),
                    par: false,
                    label: labels[k].clone(),
                })
                .collect();
            let outline = channel_outline(&pts, &heights).ok_or_else(|| ev.report(s, "The channel has no length"))?;
            let end = pts.last().copied();
            Ok(Value::Segs(Rc::new(Segs { segs, outlines: vec![Geom::Poly(outline)], end })))
        }
        "slot" | "round" => {
            let names: &[&str] = if f == "slot" { &["rect", "per", "out"] } else { &["rect", "count", "out"] };
            a.only(ev, f, names)?;
            let (v, s) = a.need(ev, f, 0, "rect")?;
            let g = ev.shape(v, s)?;
            let rects: Vec<[f64; 4]> = g
                .parts()
                .into_iter()
                .map(|p| match p {
                    Geom::Rect(r) => Ok(*r),
                    _ => ev.fail(s, format!("`{f}` takes a rectangle per duct, through its panel")),
                })
                .collect::<R<_>>()?;
            let size = |r: &[f64; 4]| [r[2] - r[0], r[3] - r[1]];
            if rects.iter().any(|r| size(r).iter().zip(size(&rects[0])).any(|(a, b)| (a - b).abs() > 1e-9)) {
                return ev.fail(s, format!("The ducts of one `{f}` must be the same size"));
            }
            let mut out = VentShape { rects, round: None, per: None, out: None };
            if let Some((v, s)) = a.get(2, "out") {
                let d = ev.direction(v, s)?;
                if d[0].abs() > 1e-9 && d[1].abs() > 1e-9 {
                    return ev.fail(s, "`out` runs along x or y, e.g. (0, -1)");
                }
                out.out = Some([d[0].round(), d[1].round()]);
            }
            if f == "round" {
                let n = match a.get(1, "count") {
                    Some((v, s)) => ev.int(v, s)?,
                    None => 1,
                };
                if n < 1 {
                    return ev.fail(a.span, "A vent needs at least one tube");
                }
                out.round = Some(n as u32);
            } else if a.get(1, "per").is_some() {
                let w = a.of(ev, f, 1, "per", Dim::LENGTH)?;
                if w <= 0.0 {
                    return ev.fail(a.span, "`per` must be positive");
                }
                out.per = Some(w);
            }
            Ok(shape(Geom::Vent(out)))
        }
        "helmholtz" => {
            a.only(ev, f, &["volume", "area", "length"])?;
            let v = a.of(ev, f, 0, "volume", Dim::VOLUME)?;
            let s = a.of(ev, f, 1, "area", Dim::AREA)?;
            let l = a.of(ev, f, 2, "length", Dim::LENGTH)?;
            if v <= 0.0 || l <= 0.0 || s <= 0.0 {
                return ev.fail(a.span, "`helmholtz` needs a positive volume, area and length");
            }
            Ok(Value::Num(ev.air.c / (2.0 * PI) * (s / (v * l)).sqrt(), Dim::FREQUENCY))
        }
        "vent_length" => {
            a.only(ev, f, &["volume", "fb", "area_one", "count"])?;
            let v = a.of(ev, f, 0, "volume", Dim::VOLUME)?;
            let fb = a.of(ev, f, 1, "fb", Dim::FREQUENCY)?;
            let s = a.of(ev, f, 2, "area_one", Dim::AREA)?;
            let n = match a.get(3, "count") {
                Some((v, sp)) => ev.int(v, sp)?.max(1) as u32,
                None => 1,
            };
            if v <= 0.0 || fb <= 0.0 {
                return ev.fail(a.span, "`vent_length` needs a positive volume and tuning");
            }
            Ok(Value::Num(vent_length(&ev.air, v, fb, s, n), Dim::LENGTH))
        }
        "sealed_resonance" => {
            a.only(ev, f, &["volume"])?;
            let v = a.of(ev, f, 0, "volume", Dim::VOLUME)?;
            if v <= 0.0 {
                return ev.fail(a.span, "`sealed_resonance` needs a positive volume");
            }
            let (fc, qtc) = sealed_resonance(ev.driver, v);
            Ok(Value::record(vec![("fc", Value::Num(fc, Dim::FREQUENCY)), ("qtc", plain(qtc))]))
        }
        "inner_end" => {
            a.only(ev, f, &["area"])?;
            let s = a.of(ev, f, 0, "area", Dim::AREA)?;
            Ok(Value::Num(INNER_END * (s.max(0.0) / PI).sqrt(), Dim::LENGTH))
        }
        "outer_end" => {
            a.only(ev, f, &["area", "side"])?;
            let s = a.of(ev, f, 0, "area", Dim::AREA)?.max(0.0);
            let side = if a.get(1, "side").is_some() { Some(a.of(ev, f, 1, "side", Dim::LENGTH)?) } else { None };
            Ok(Value::Num(flange_end(s, side.filter(|&h| h > 0.0)), Dim::LENGTH))
        }
        _ => unreachable!("FUNCTIONS lists only implemented built-ins: {f}"),
    }
}

fn shape(g: Geom) -> Value {
    Value::Shape(Rc::new(g))
}

/// Returns `v` shown as text: a label.
fn label(ev: &Eval, v: &Value, span: Span) -> R<String> {
    ev.show(v, crate::units::Format::default(), span)
}

/// Returns `v` mirrored about the line `axis.0` = `axis.1` (0: x, 1: y): points and shapes
/// about that line, vectors (directions) by flipping that component, lists item by item.
fn mirror(ev: &Eval, v: &Value, axis: (usize, f64), span: Span) -> R<Value> {
    let (k, c) = axis;
    let point = |p: P| {
        let mut q = p;
        q[k] = 2.0 * c - p[k];
        q
    };
    match v {
        Value::Vec2(p, d) if d.concrete() == Dim::NONE && !d.is_any() => {
            let mut q = *p;
            q[k] = -p[k];
            Ok(Value::Vec2(q, *d))
        }
        Value::Vec2(p, d) => Ok(Value::Vec2(point(*p), *d)),
        Value::Shape(g) => Ok(shape(map_geom(g, &point, &|d: P| {
            let mut q = d;
            q[k] = -d[k];
            q
        }))),
        Value::List(items) => {
            Ok(Value::List(Rc::new(items.iter().map(|x| mirror(ev, x, axis, span)).collect::<R<_>>()?)))
        }
        other => ev.fail(span, format!("Cannot mirror {}", other.type_name())),
    }
}

/// Returns `v`, points or shapes, moved by vector `by`.
fn translate(ev: &Eval, v: &Value, by: P, span: Span) -> R<Value> {
    let point = |p: P| [p[0] + by[0], p[1] + by[1]];
    match v {
        Value::Vec2(p, d) if d.unify(Dim::LENGTH).is_some() => Ok(Value::Vec2(point(*p), *d)),
        Value::Shape(g) => Ok(shape(map_geom(g, &point, &|d| d))),
        Value::List(items) => {
            Ok(Value::List(Rc::new(items.iter().map(|x| translate(ev, x, by, span)).collect::<R<_>>()?)))
        }
        other => ev.fail(span, format!("Cannot move {}", other.type_name())),
    }
}

/// Returns `g` with `point` applied to its points and `dir` to its directions.
fn map_geom(g: &Geom, point: &dyn Fn(P) -> P, dir: &dyn Fn(P) -> P) -> Geom {
    let rect = |r: &[f64; 4]| {
        let (a, b) = (point([r[0], r[1]]), point([r[2], r[3]]));
        [a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1])]
    };
    match g {
        Geom::Rect(r) => Geom::Rect(rect(r)),
        Geom::Poly(p) => Geom::Poly(p.iter().map(|&q| point(q)).collect()),
        Geom::Path(p) => Geom::Path(p.iter().map(|&q| point(q)).collect()),
        Geom::Segment(a, b) => Geom::Segment(point(*a), point(*b)),
        Geom::Multi(parts) => Geom::Multi(parts.iter().map(|x| map_geom(x, point, dir)).collect()),
        Geom::Vent(v) => {
            Geom::Vent(VentShape { rects: v.rects.iter().map(rect).collect(), out: v.out.map(dir), ..v.clone() })
        }
    }
}

/// Returns the outline of a channel along centre line `pts` with leg heights `heights`: the
/// centre line offset by ± height / 2 on each leg, mitred at the corners. A leg of no length
/// runs the way of its neighbour. None if the whole line has no length.
fn channel_outline(pts: &[P], heights: &[f64]) -> Option<Vec<P>> {
    let raw: Vec<Option<P>> = pts
        .windows(2)
        .map(|w| {
            let (dx, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
            let l = dx.hypot(dy);
            (l > 0.0).then(|| [dx / l, dy / l])
        })
        .collect();
    let dirs: Vec<P> = (0..raw.len())
        .map(|k| raw[k].or_else(|| raw[..k].iter().rev().chain(&raw[k + 1..]).find_map(|d| *d)))
        .collect::<Option<_>>()?;
    let side = |s: f64| {
        let off = |k: usize, p: P| [p[0] - s * dirs[k][1] * heights[k] / 2.0, p[1] + s * dirs[k][0] * heights[k] / 2.0];
        let mut out = vec![off(0, pts[0])];
        for i in 1..dirs.len() {
            let (a, b) = (off(i - 1, pts[i]), off(i, pts[i]));
            let (d1, d2) = (dirs[i - 1], dirs[i]);
            let cross = d1[0] * d2[1] - d1[1] * d2[0];
            if cross.abs() < 1e-12 {
                out.push(a);
                out.push(b);
            } else {
                let t = ((b[0] - a[0]) * d2[1] - (b[1] - a[1]) * d2[0]) / cross;
                out.push([a[0] + t * d1[0], a[1] + t * d1[1]]);
            }
        }
        out.push(off(dirs.len() - 1, pts[pts.len() - 1]));
        out
    };
    // from the start of the right-hand side (looking down the line), round the far end and back
    let (left, right) = (side(1.0), side(-1.0));
    let mut outline = vec![right[0]];
    outline.extend(left);
    outline.extend(right.into_iter().skip(1).rev());
    Some(outline)
}

/// Calls method `m` of `v`: `segment.at(fraction)`, `path.at(fraction)`.
pub fn method(ev: &Eval, v: &Value, m: &str, a: Args, span: Span) -> R<Value> {
    let Value::Shape(g) = v else { return ev.fail(span, format!("{} has no method `{m}`", v.type_name())) };
    if m != "at" || !matches!(**g, Geom::Segment(..) | Geom::Path(_)) {
        return ev.fail(span, format!("{} has no method `{m}`", g.name()));
    }
    a.only(ev, "at", &["fraction"])?;
    let t = a.of(ev, "at", 0, "fraction", Dim::NONE)?;
    let pts = g.points();
    let total = g.length().unwrap_or(0.0);
    let mut left = t.clamp(0.0, 1.0) * total;
    for w in pts.windows(2) {
        let l = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        if left <= l && l > 0.0 {
            let k = left / l;
            return Ok(Value::Vec2(
                [w[0][0] + k * (w[1][0] - w[0][0]), w[0][1] + k * (w[1][1] - w[0][1])],
                Dim::LENGTH,
            ));
        }
        left -= l;
    }
    Ok(Value::Vec2(pts[pts.len() - 1], Dim::LENGTH))
}

/// Returns field `name` of `v`; `span` locates errors.
pub fn field(ev: &Eval, v: &Value, name: &str, span: Span) -> R<Value> {
    let none =
        |what: &str, fields: &str| ev.report(span, format!("{what} has no field `{name}`; its fields: {fields}"));
    match v {
        Value::Vec2(p, d) => match name {
            "x" => Ok(Value::Num(p[0], *d)),
            "y" => Ok(Value::Num(p[1], *d)),
            "length" => Ok(Value::Num(p[0].hypot(p[1]), *d)),
            _ => Err(none(&v.type_name(), "x, y, length")),
        },
        Value::Record(fields) => match fields.iter().find(|(k, _)| k == name) {
            Some((_, x)) => Ok(x.clone()),
            None => {
                let keys: Vec<&str> = fields.iter().map(|(k, _)| k.as_str()).collect();
                Err(none("This record", &keys.join(", ")))
            }
        },
        Value::Shape(g) => shape_field(g, name).ok_or_else(|| {
            let fields = match **g {
                Geom::Rect(_) | Geom::Vent(_) => "area, points, x0, y0, x1, y1, width, height, centre",
                Geom::Poly(_) => "area, points",
                Geom::Multi(_) => "area, length, points",
                Geom::Path(_) => "length, points, start, end, at()",
                Geom::Segment(..) => "length, points, start, end, dir, normal, at()",
            };
            none(&format!("{}", Capital(g.name())), fields)
        }),
        other => ev.fail(span, format!("{} has no fields", Capital(&other.type_name()))),
    }
}

fn shape_field(g: &Geom, name: &str) -> Option<Value> {
    let len = |x: f64| Value::Num(x, Dim::LENGTH);
    let pt = |p: P| Value::Vec2(p, Dim::LENGTH);
    let pts = g.points();
    let rect = match g {
        Geom::Rect(r) => Some(*r),
        Geom::Vent(v) => Some(v.rects[0]),
        _ => None,
    };
    match (g, name) {
        (_, "area") => g.area().map(|a| Value::Num(a, Dim::AREA)),
        (_, "length") => g.length().map(len),
        (_, "points") => Some(Value::List(Rc::new(pts.into_iter().map(pt).collect()))),
        (Geom::Rect(_) | Geom::Vent(_), _) => {
            let r = rect?;
            match name {
                "x0" => Some(len(r[0])),
                "y0" => Some(len(r[1])),
                "x1" => Some(len(r[2])),
                "y1" => Some(len(r[3])),
                "width" => Some(len(r[2] - r[0])),
                "height" => Some(len(r[3] - r[1])),
                "centre" => Some(pt([(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0])),
                _ => None,
            }
        }
        (Geom::Path(_) | Geom::Segment(..), "start") => Some(pt(pts[0])),
        (Geom::Path(_) | Geom::Segment(..), "end") => Some(pt(pts[pts.len() - 1])),
        (Geom::Segment(a, b), "dir" | "normal") => {
            let l = (b[0] - a[0]).hypot(b[1] - a[1]).max(f64::MIN_POSITIVE);
            let d = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
            Some(Value::Vec2(if name == "dir" { d } else { [-d[1], d[0]] }, Dim::NONE))
        }
        _ => None,
    }
}

/// Shows a phrase with its first letter capitalised.
struct Capital<'a>(&'a str);

impl std::fmt::Display for Capital<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut c = self.0.chars();
        match c.next() {
            Some(first) => write!(f, "{}{}", first.to_uppercase(), c.as_str()),
            None => Ok(()),
        }
    }
}
