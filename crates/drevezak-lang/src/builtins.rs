//! Built-in functions, methods and fields of values. The acoustic ones wrap the cabinets
//! crate, so the physics keeps one implementation.

use std::f64::consts::PI;
use std::rc::Rc;

use drevezak_cabinets::{INNER_END, OUTER_END, sealed_resonance, vent_length};

use crate::Span;
use crate::eval::{Args, Eval, R};
use crate::units::Dim;
use crate::value::{Geom, P, Value};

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
            field(ev, v, f, s)
        }
        "slot" | "round" => {
            let names: &[&str] = if f == "slot" { &["rect"] } else { &["rect", "count"] };
            a.only(ev, f, names)?;
            let (v, s) = a.need(ev, f, 0, "rect")?;
            let g = ev.shape(v, s)?;
            let Geom::Rect(r) = *g else {
                return ev.fail(s, format!("`{f}` takes a rectangle: the duct, through its panel"));
            };
            let round = if f == "round" {
                let n = match a.get(1, "count") {
                    Some((v, s)) => ev.int(v, s)?,
                    None => 1,
                };
                if n < 1 {
                    return ev.fail(a.span, "A vent needs at least one tube");
                }
                Some(n as u32)
            } else {
                None
            };
            Ok(shape(Geom::Vent { rect: r, round }))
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
        "inner_end" | "outer_end" => {
            a.only(ev, f, &["area"])?;
            let s = a.of(ev, f, 0, "area", Dim::AREA)?;
            let k = if f == "inner_end" { INNER_END } else { OUTER_END };
            Ok(Value::Num(k * (s.max(0.0) / PI).sqrt(), Dim::LENGTH))
        }
        _ => unreachable!("FUNCTIONS lists only implemented built-ins: {f}"),
    }
}

fn shape(g: Geom) -> Value {
    Value::Shape(Rc::new(g))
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
                Geom::Rect(_) | Geom::Vent { .. } => "area, points, x0, y0, x1, y1, width, height, centre",
                Geom::Poly(_) => "area, points",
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
    match (g, name) {
        (_, "area") => g.area().map(|a| Value::Num(a, Dim::AREA)),
        (_, "length") => g.length().map(len),
        (_, "points") => Some(Value::List(Rc::new(pts.into_iter().map(pt).collect()))),
        (Geom::Rect(r) | Geom::Vent { rect: r, .. }, _) => match name {
            "x0" => Some(len(r[0])),
            "y0" => Some(len(r[1])),
            "x1" => Some(len(r[2])),
            "y1" => Some(len(r[3])),
            "width" => Some(len(r[2] - r[0])),
            "height" => Some(len(r[3] - r[1])),
            "centre" => Some(pt([(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0])),
            _ => None,
        },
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
