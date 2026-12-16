//! Element fields: what a chamber, duct, driver or vent derives from its shape and clauses.
//! Explicit clauses win over derived values. Lines are in `lines.rs`.

use std::f64::consts::PI;
use std::rc::Rc;

use drevezak_cabinets::geometry::body_points;
use drevezak_cabinets::{ShapeKind, Vent};

use crate::Span;
use crate::ast::{DeclKind, ElemKind, Element};
use crate::eval::{Eval, R};
use crate::units::Dim;
use crate::value::{Geom, P, Value, VentShape};

/// Acoustic resistance, mass and compliance, for branches.
const RESISTANCE: Dim = Dim::new(-4, 1, -1);
pub const MASS: Dim = Dim::new(-4, 1, 0);
const COMPLIANCE: Dim = Dim::new(4, -1, 2);

/// The face of the box a duct opens through, or the direction its mouth faces: −x, +x,
/// −y, +y.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Back,
    Front,
    Bottom,
    Top,
}

impl Side {
    /// Returns the side direction `d` (along x or y) faces.
    fn of(d: P) -> Self {
        if d[0] < 0.0 {
            Self::Back
        } else if d[0] > 0.0 {
            Self::Front
        } else if d[1] < 0.0 {
            Self::Bottom
        } else {
            Self::Top
        }
    }

    /// Returns 0 if the side faces along x, 1 along y.
    fn axis(self) -> usize {
        match self {
            Self::Back | Self::Front => 0,
            Self::Bottom | Self::Top => 1,
        }
    }
}

/// A vent as the box places it.
#[derive(Clone, Debug)]
pub struct VentInfo {
    pub shape: VentShape,
    /// The face each duct opens through.
    pub sides: Vec<Side>,
    /// The ducts reach the box's outer face: they pass through its panel.
    pub through: bool,
    /// Along each duct, panel included, unless a `length` clause gives it.
    pub length: f64,
    /// The extent of each duct across it.
    pub cross: Vec<[f64; 2]>,
    pub area_one: f64,
    /// Tubes (round ports) or units (slots `per` a width) in each duct, per cabinet.
    pub per_duct: u32,
}

impl VentInfo {
    /// Returns the vents of an array of `n` cabinets: a slot joins its neighbours' into one
    /// opening (its units too) and radiates as a rectangle its height high, round tubes stay
    /// separate circles.
    pub fn vents(&self, n: u32) -> Vent {
        let length = self.length.max(1e-4);
        let count = self.shape.rects.len() as u32 * self.per_duct * n;
        let (group, side) = if self.shape.round.is_some() { (1, None) } else { (self.per_duct * n, Some(self.size())) };
        Vent { area_one: self.area_one, count, length, group, side }
    }

    /// Returns the diameter of a tube, or the height of a slot.
    pub fn size(&self) -> f64 {
        self.cross[0][1] - self.cross[0][0]
    }
}

/// Where a driver element puts one group of its drivers: centre, along the baffle, normal
/// to the magnet.
pub type Placement = (P, P, P);

impl Eval<'_> {
    pub(crate) fn compute_field(&self, i: usize, f: &'static str) -> R<Value> {
        let el = self.prog.element(i);
        let span = el.name.span;
        let num = |v: f64, d: Dim| Ok(Value::Num(v, d));
        match (el.kind, f) {
            (ElemKind::Chamber | ElemKind::Duct, "shape") => {
                let Some(e) = &el.shape else {
                    return self.fail(span, format!("`{}` has no shape: give it one with = SHAPE", el.name.text));
                };
                let v = self.expr(e, None)?;
                let g = self.shape(&v, e.span)?;
                if g.parts().iter().any(|p| !matches!(p, Geom::Rect(_) | Geom::Poly(_))) {
                    return self.fail(
                        e.span,
                        format!("A {}'s shape must be a rectangle, a polygon, or a list of them", el.kind.keyword()),
                    );
                }
                Ok(Value::Shape(g))
            }
            (ElemKind::Chamber, "area") => num(self.geom(i, span)?.area().unwrap_or(0.0), Dim::AREA),
            (ElemKind::Chamber, "volume") => {
                if let Some(v) = self.clause(el, "volume", Dim::VOLUME)? {
                    return num(v, Dim::VOLUME);
                }
                let area = self.geom(i, span)?.area().unwrap_or(0.0);
                let mut volume = area * self.extrusion(span)?;
                for (d, driver) in self.prog.elements_of(ElemKind::Driver) {
                    if driver.nodes.get(1).is_some_and(|n| n.text == el.name.text) {
                        let Value::Num(x, _) = self.elem_field(d, "displacement", span)? else { unreachable!() };
                        volume -= x;
                    }
                }
                num(volume, Dim::VOLUME)
            }
            (ElemKind::Duct, "area") => match self.clause(el, "area", Dim::AREA)? {
                Some(a) => num(a, Dim::AREA),
                None => num(self.duct_rect(i, el, "area")?[0] * self.extrusion(span)?, Dim::AREA),
            },
            (ElemKind::Duct, "length") => match self.clause(el, "length", Dim::LENGTH)? {
                Some(l) => num(l, Dim::LENGTH),
                None => num(self.duct_rect(i, el, "length")?[1], Dim::LENGTH),
            },
            (ElemKind::Par, _) => match self.clause(el, f, if f == "length" { Dim::LENGTH } else { Dim::AREA })? {
                Some(x) => num(x, if f == "length" { Dim::LENGTH } else { Dim::AREA }),
                None => self.fail(span, format!("A par segment needs its `{f}`")),
            },
            (ElemKind::Branch, "resistance" | "mass" | "compliance") => {
                let dim = match f {
                    "resistance" => RESISTANCE,
                    "mass" => MASS,
                    _ => COMPLIANCE,
                };
                let Some(e) = el.clause(f) else { return num(0.0, dim) };
                let (v, d) = self.num_of(e, None)?;
                if d.concrete() != Dim::NONE {
                    self.expect_dim(d, dim, e.span, &format!("`{f}`"))?;
                }
                num(v, dim)
            }
            (ElemKind::Radiator, "area") => match self.clause(el, "area", Dim::AREA)? {
                Some(a) => num(a, Dim::AREA),
                None => self.fail(span, "A radiator needs its `area`"),
            },
            (ElemKind::Radiator, "count") => num(f64::from(self.count_clause(el)?), Dim::NONE),
            (ElemKind::Driver, "count") => num(f64::from(self.driver_count(i)?), Dim::NONE),
            (ElemKind::Driver, "centre" | "along" | "normal") => {
                let (c, u, n) = self.placements(i)?[0];
                let v = match f {
                    "centre" => Value::Vec2(c, Dim::LENGTH),
                    "along" => Value::Vec2(u, Dim::NONE),
                    _ => Value::Vec2(n, Dim::NONE),
                };
                Ok(v)
            }
            (ElemKind::Driver, "displacement") => {
                num(self.driver.mounting().displacement * f64::from(self.driver_count(i)?), Dim::VOLUME)
            }
            (ElemKind::Driver, "cutout") => num(self.driver.mounting().cutout, Dim::LENGTH),
            (ElemKind::Driver, "depth") => num(self.driver.mounting().depth, Dim::LENGTH),
            (ElemKind::Driver, "body") => {
                let (c, u, n) = self.placements(i)?[0];
                let pts = body_points(c, u, n, &self.driver.mounting(), 0.0);
                Ok(Value::List(Rc::new(pts.into_iter().map(|q| Value::Vec2(q, Dim::LENGTH)).collect())))
            }
            (ElemKind::Vent, "shape") => {
                let e = el.shape.as_ref().expect("the parser requires a vent's shape");
                let v = self.expr(e, None)?;
                if !matches!(*self.shape(&v, e.span)?, Geom::Vent(_)) {
                    return self.fail(e.span, "A vent's shape is slot(RECT) or round(RECT, count=N)");
                }
                Ok(v)
            }
            (ElemKind::Vent, "volume") => num(self.vent_volume(i)?, Dim::VOLUME),
            (ElemKind::Vent, _) => {
                let v = self.vent_info(i)?;
                let count = v.vents(1).count;
                match f {
                    "area_one" => num(v.area_one, Dim::AREA),
                    "count" => num(f64::from(count), Dim::NONE),
                    "area" => num(v.area_one * f64::from(count), Dim::AREA),
                    "length" => num(v.length, Dim::LENGTH),
                    "mass" => {
                        let one = v.vents(1);
                        num(self.air.rho * one.acoustic_length() / one.area(), MASS)
                    }
                    "tuning" => {
                        let n = self.cabinets;
                        num(v.vents(n).tuning(&self.air, self.vent_volume(i)?.max(1e-4) * f64::from(n)), Dim::FREQUENCY)
                    }
                    _ => unreachable!("vent fields are listed in ElemKind::fields"),
                }
            }
            (ElemKind::Line, _) => self.line_field(i, f),
            _ => unreachable!("{f} is listed in ElemKind::fields for {:?}", el.kind),
        }
    }

    /// Returns the shape of chamber or duct `i`.
    fn geom(&self, i: usize, span: Span) -> R<Rc<Geom>> {
        let v = self.elem_field(i, "shape", span)?;
        self.shape(&v, span)
    }

    /// Returns clause `word` of `el`, a number of dimension `dim`, if given.
    pub(crate) fn clause(&self, el: &Element, word: &str, dim: Dim) -> R<Option<f64>> {
        let Some(e) = el.clause(word) else { return Ok(None) };
        let (v, d) = self.num_of(e, None)?;
        self.expect_dim(d, dim, e.span, &format!("`{word}`"))?;
        Ok(Some(v))
    }

    /// Returns boolean clause `word` of `el`, or `default` if it is not given.
    pub(crate) fn flag(&self, el: &Element, word: &str, default: bool) -> R<bool> {
        el.clause(word).map_or(Ok(default), |e| self.truth(e, None))
    }

    /// Returns the colour clause `fill` of `el` as a shape kind, if given.
    pub(crate) fn fill(&self, el: &Element) -> R<Option<ShapeKind>> {
        let Some(e) = el.clause("fill") else { return Ok(None) };
        match self.expr(e, None)? {
            Value::Str(s) if &*s == "front" => Ok(Some(ShapeKind::Front)),
            Value::Str(s) if &*s == "rear" => Ok(Some(ShapeKind::Rear)),
            Value::Str(s) if &*s == "port" => Ok(Some(ShapeKind::Port)),
            _ => self.fail(
                e.span,
                "`fill` is \"front\", \"rear\" or \"port\": the air on the cone side, the magnet side, or in a duct",
            ),
        }
    }

    pub(crate) fn count_clause(&self, el: &Element) -> R<u32> {
        let Some(e) = el.clause("count") else { return Ok(1) };
        let v = self.expr(e, None)?;
        let n = self.int(&v, e.span)?;
        if n < 1 {
            return self.fail(e.span, "A count must be at least 1");
        }
        Ok(n as u32)
    }

    /// Returns the drivers of driver element `i` per cabinet: its `count` at each place, or
    /// just its `count` if it is not placed.
    pub fn driver_count(&self, i: usize) -> R<u32> {
        let el = self.prog.element(i);
        let places = if el.clause("at").is_some() { self.placements(i)?.len() as u32 } else { 1 };
        Ok(self.count_clause(el)? * places)
    }

    /// Returns the places of driver element `i`: one per point of its `at`, a point or a list
    /// of them. `along` and `normal` give one direction for all, or one per point; `along`
    /// defaults to the normal turned a quarter turn.
    pub fn placements(&self, i: usize) -> R<Vec<Placement>> {
        let el = self.prog.element(i);
        let span = el.name.span;
        let Some(at) = el.clause("at") else {
            return self.fail(span, format!("`{}` has no `at`: add at POINT to place it", el.name.text));
        };
        let centres: Vec<P> = match self.expr(at, None)? {
            Value::List(items) if !items.is_empty() => {
                items.iter().map(|p| self.point(p, at.span)).collect::<R<_>>()?
            }
            v => vec![self.point(&v, at.span)?],
        };
        let directions = |word: &str| -> R<Option<Vec<P>>> {
            let Some(e) = el.clause(word) else { return Ok(None) };
            let ds: Vec<P> = match self.expr(e, None)? {
                Value::List(items) => items.iter().map(|d| self.direction(d, e.span)).collect::<R<_>>()?,
                v => vec![self.direction(&v, e.span)?],
            };
            match ds.len() {
                1 => Ok(Some(vec![ds[0]; centres.len()])),
                n if n == centres.len() => Ok(Some(ds)),
                n => self.fail(e.span, format!("`{word}` gives {n} directions for {} places", centres.len())),
            }
        };
        let Some(normals) = directions("normal")? else {
            return self.fail(
                span,
                format!("`{}` has no `normal`: add the direction of its magnet, e.g. normal (-1, 0)", el.name.text),
            );
        };
        let alongs = directions("along")?.unwrap_or_else(|| normals.iter().map(|n| [-n[1], n[0]]).collect());
        Ok(centres.into_iter().zip(alongs).zip(normals).map(|((c, u), n)| (c, u, n)).collect())
    }

    /// Returns [cross size, length] of duct `i` from its rectangle: it runs along the longer
    /// side. `what` names the missing clause for the message.
    fn duct_rect(&self, i: usize, el: &Element, what: &str) -> R<[f64; 2]> {
        let span = el.name.span;
        if el.shape.is_none() {
            return self.fail(span, format!("`{}` needs its `{what}`, or a rectangle to derive it from", el.name.text));
        }
        match *self.geom(i, span)? {
            Geom::Rect(r) => {
                let (w, h) = (r[2] - r[0], r[3] - r[1]);
                Ok([w.min(h), w.max(h)])
            }
            _ => self.fail(span, format!("`{}` needs its `{what}`: only a rectangle derives it", el.name.text)),
        }
    }

    /// Returns the box's inner rectangle and panel thickness.
    pub fn box_geom(&self, span: Span) -> R<([f64; 4], f64)> {
        let Some(b) = self.prog.boxed else {
            return self.fail(span, "No `box`: a vent opens through the box's panels, or give its `out=` direction");
        };
        let DeclKind::Box { shape, panels } = &self.prog.decls[b].kind else { unreachable!() };
        let v = self.expr(shape, None)?;
        let Geom::Rect(r) = *self.shape(&v, shape.span)? else {
            return self.fail(shape.span, "A box is a rectangle, e.g. rect((0, 0), (depth, height))");
        };
        let (t, d) = self.num_of(panels, None)?;
        self.expect_dim(d, Dim::LENGTH, panels.span, "The panel thickness")?;
        Ok((r, t))
    }

    /// Places vent `i`. Each duct's mouth faces `out=` if the shape gives it; else it is the
    /// side of its rectangle on the box's outer face, and the duct runs across that face.
    pub fn vent_info(&self, i: usize) -> R<VentInfo> {
        let el = self.prog.element(i);
        let span = el.name.span;
        let shape_span = el.shape.as_ref().map_or(span, |e| e.span);
        let Geom::Vent(v) = &*self.geom(i, span)? else { unreachable!() };
        let boxed = if self.prog.boxed.is_some() { Some(self.box_geom(span)?) } else { None };
        let outer = boxed.map(|(r, t)| [r[0] - t, r[1] - t, r[2] + t, r[3] + t]);
        let near = |a: f64, b: f64| (a - b).abs() < 1e-7;
        let on_face = |r: &[f64; 4], o: &[f64; 4]| {
            if near(r[2], o[2]) {
                Some(Side::Front)
            } else if near(r[0], o[0]) {
                Some(Side::Back)
            } else if near(r[3], o[3]) {
                Some(Side::Top)
            } else if near(r[1], o[1]) {
                Some(Side::Bottom)
            } else {
                None
            }
        };
        let (sides, through) = match (v.out, outer) {
            (Some(d), o) => {
                let side = Side::of(d);
                let through = o.is_some_and(|o| v.rects.iter().all(|r| on_face(r, &o) == Some(side)));
                (vec![side; v.rects.len()], through)
            }
            (None, Some(o)) => {
                let sides: Option<Vec<Side>> = v.rects.iter().map(|r| on_face(r, &o)).collect();
                let Some(sides) = sides else {
                    let mm = |x: f64| format!("{:.0} mm", x * 1e3);
                    let msg = format!(
                        "`{}` must reach the outside: put one side of its rectangle on the box's outer face (x = {} or {}, \
                         y = {} or {}), or give the direction its mouth faces with out=(…)",
                        el.name.text,
                        mm(o[0]),
                        mm(o[2]),
                        mm(o[1]),
                        mm(o[3])
                    );
                    return self.fail(shape_span, msg);
                };
                (sides, true)
            }
            (None, None) => {
                return self.fail(
                    shape_span,
                    format!(
                        "`{}` needs the direction its mouth faces, e.g. out=(0, -1), or a `box` to open through",
                        el.name.text
                    ),
                );
            }
        };
        let extent = |r: &[f64; 4], k: usize| [r[k], r[k + 2]];
        let cross: Vec<[f64; 2]> = v.rects.iter().zip(&sides).map(|(r, s)| extent(r, 1 - s.axis())).collect();
        let lengths: Vec<f64> = v.rects.iter().zip(&sides).map(|(r, s)| r[s.axis() + 2] - r[s.axis()]).collect();
        if lengths.iter().any(|l| (l - lengths[0]).abs() > 1e-9) {
            return self.fail(shape_span, format!("The ducts of `{}` must have the same length", el.name.text));
        }
        let length = self.clause(el, "length", Dim::LENGTH)?.unwrap_or(lengths[0]);
        let size = cross[0][1] - cross[0][0];
        let (area_one, per_duct) = match (v.round, v.per) {
            (Some(c), _) => (PI * size * size / 4.0, c),
            (None, Some(w)) => (size * w, (self.extrusion(span)? / w).round().max(1.0) as u32),
            (None, None) => (size * self.extrusion(span)?, 1),
        };
        Ok(VentInfo { shape: v.clone(), sides, through, length, cross, area_one: area_one.max(1e-5), per_duct })
    }

    /// Returns the node a vent starts from, and its chamber's declaration index if it is one.
    pub fn vent_start(&self, i: usize) -> (String, Option<usize>) {
        let n = &self.prog.element(i).nodes[0];
        let chamber = self.prog.element_named(&n.text).filter(|(_, e)| e.kind == ElemKind::Chamber).map(|(c, _)| c);
        (n.text.clone(), chamber)
    }

    /// Returns the volume vent `i` tunes, per cabinet: its `volume` clause, else its chamber's.
    fn vent_volume(&self, i: usize) -> R<f64> {
        let el = self.prog.element(i);
        if let Some(v) = self.clause(el, "volume", Dim::VOLUME)? {
            return Ok(v);
        }
        match self.vent_start(i).1 {
            Some(c) => match self.elem_field(c, "volume", el.name.span)? {
                Value::Num(v, _) => Ok(v),
                _ => unreachable!(),
            },
            None => self.fail(
                el.name.span,
                format!(
                    "`{}` starts from a node, not a chamber: give the volume it tunes with `volume V`",
                    el.name.text
                ),
            ),
        }
    }
}
