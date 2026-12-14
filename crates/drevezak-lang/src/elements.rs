//! Element fields: what a chamber, duct, driver or vent derives from its shape and clauses.
//! Explicit clauses win over derived values.

use std::f64::consts::PI;
use std::rc::Rc;

use drevezak_cabinets::Vent;
use drevezak_cabinets::geometry::body_points;

use crate::Span;
use crate::ast::{DeclKind, ElemKind, Element};
use crate::eval::{Eval, R};
use crate::units::Dim;
use crate::value::{Geom, Value};

/// Acoustic resistance, mass and compliance, for branches.
const RESISTANCE: Dim = Dim::new(-4, 1, -1);
const MASS: Dim = Dim::new(-4, 1, 0);
const COMPLIANCE: Dim = Dim::new(4, -1, 2);

/// The panel of the box a vent opens through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Back,
    Front,
    Bottom,
    Top,
}

/// A vent as the box places it.
#[derive(Clone, Copy, Debug)]
pub struct VentInfo {
    pub rect: [f64; 4],
    /// Round tubes, or None for a slot across the whole extrusion.
    pub round: Option<u32>,
    pub side: Side,
    /// Along the duct, panel included.
    pub length: f64,
    /// The extent across the duct, along the panel.
    pub cross: [f64; 2],
    pub area_one: f64,
    /// Tubes per cabinet; 1 for a slot.
    pub count: u32,
}

impl VentInfo {
    /// Returns the vents of an array of `n` cabinets: a slot joins its neighbours' into one
    /// opening, round tubes stay separate.
    pub fn vents(&self, n: u32) -> Vent {
        let length = self.length.max(1e-4);
        match self.round {
            None => Vent { area_one: self.area_one, count: n, length, group: n },
            Some(c) => Vent { area_one: self.area_one, count: c * n, length, group: 1 },
        }
    }

    /// Returns the diameter of a tube, or the height of the slot.
    pub fn size(&self) -> f64 {
        self.cross[1] - self.cross[0]
    }
}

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
                if g.area().is_none() || matches!(*g, Geom::Vent { .. }) {
                    return self
                        .fail(e.span, format!("A {}'s shape must be a rectangle or a polygon", el.kind.keyword()));
                }
                Ok(v)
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
            (ElemKind::Radiator | ElemKind::Driver, "count") => num(self.count_clause(el)? as f64, Dim::NONE),
            (ElemKind::Driver, "centre") => match el.clause("at") {
                Some(e) => Ok(Value::Vec2(self.point(&self.expr(e, None)?, e.span)?, Dim::LENGTH)),
                None => self.fail(span, format!("`{}` has no `at`: add at POINT to place it", el.name.text)),
            },
            (ElemKind::Driver, "normal") => match el.clause("normal") {
                Some(e) => Ok(Value::Vec2(self.direction(&self.expr(e, None)?, e.span)?, Dim::NONE)),
                None => self.fail(
                    span,
                    format!("`{}` has no `normal`: add the direction of its magnet, e.g. normal (-1, 0)", el.name.text),
                ),
            },
            (ElemKind::Driver, "along") => match el.clause("along") {
                Some(e) => Ok(Value::Vec2(self.direction(&self.expr(e, None)?, e.span)?, Dim::NONE)),
                None => {
                    let Value::Vec2(n, _) = self.elem_field(i, "normal", span)? else { unreachable!() };
                    Ok(Value::Vec2([-n[1], n[0]], Dim::NONE))
                }
            },
            (ElemKind::Driver, "displacement") => {
                num(self.driver.mounting().displacement * self.count_clause(el)? as f64, Dim::VOLUME)
            }
            (ElemKind::Driver, "cutout") => num(self.driver.mounting().cutout, Dim::LENGTH),
            (ElemKind::Driver, "depth") => num(self.driver.mounting().depth, Dim::LENGTH),
            (ElemKind::Driver, "body") => {
                let p = |f| -> R<[f64; 2]> {
                    match self.elem_field(i, f, span)? {
                        Value::Vec2(p, _) => Ok(p),
                        _ => unreachable!(),
                    }
                };
                let pts = body_points(p("centre")?, p("along")?, p("normal")?, &self.driver.mounting(), 0.0);
                Ok(Value::List(Rc::new(pts.into_iter().map(|q| Value::Vec2(q, Dim::LENGTH)).collect())))
            }
            (ElemKind::Vent, "shape") => {
                let e = el.shape.as_ref().expect("the parser requires a vent's shape");
                let v = self.expr(e, None)?;
                if !matches!(*self.shape(&v, e.span)?, Geom::Vent { .. }) {
                    return self.fail(e.span, "A vent's shape is slot(RECT) or round(RECT, count=N)");
                }
                Ok(v)
            }
            (ElemKind::Vent, _) => {
                let v = self.vent_info(i)?;
                match f {
                    "area_one" => num(v.area_one, Dim::AREA),
                    "count" => num(f64::from(v.count), Dim::NONE),
                    "area" => num(v.area_one * f64::from(v.count), Dim::AREA),
                    "length" => num(v.length, Dim::LENGTH),
                    "mass" => {
                        let one = v.vents(1);
                        num(self.air.rho * one.acoustic_length() / one.area(), MASS)
                    }
                    "tuning" => num(self.vent_tuning(i, &v)?, Dim::FREQUENCY),
                    _ => unreachable!("vent fields are listed in ElemKind::fields"),
                }
            }
            _ => unreachable!("{f} is listed in ElemKind::fields for {:?}", el.kind),
        }
    }

    /// Returns the shape of chamber or duct `i`.
    fn geom(&self, i: usize, span: Span) -> R<Rc<Geom>> {
        let v = self.elem_field(i, "shape", span)?;
        self.shape(&v, span)
    }

    /// Returns clause `word` of `el`, a number of dimension `dim`, if given.
    fn clause(&self, el: &Element, word: &str, dim: Dim) -> R<Option<f64>> {
        let Some(e) = el.clause(word) else { return Ok(None) };
        let (v, d) = self.num_of(e, None)?;
        self.expect_dim(d, dim, e.span, &format!("`{word}`"))?;
        Ok(Some(v))
    }

    fn count_clause(&self, el: &Element) -> R<u32> {
        let Some(e) = el.clause("count") else { return Ok(1) };
        let v = self.expr(e, None)?;
        let n = self.int(&v, e.span)?;
        if n < 1 {
            return self.fail(e.span, "A count must be at least 1");
        }
        Ok(n as u32)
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
            return self.fail(span, "No `box`: a vent opens through the box's panels");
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

    /// Places vent `i` on the box: the side of its rectangle on the box's outer face is the
    /// mouth, and the duct runs across that face.
    pub fn vent_info(&self, i: usize) -> R<VentInfo> {
        let el = self.prog.element(i);
        let span = el.name.span;
        let Geom::Vent { rect, round } = *self.geom(i, span)? else { unreachable!() };
        let (inner, t) = self.box_geom(span)?;
        let outer = [inner[0] - t, inner[1] - t, inner[2] + t, inner[3] + t];
        let near = |a: f64, b: f64| (a - b).abs() < 1e-7;
        let side = if near(rect[2], outer[2]) {
            Side::Front
        } else if near(rect[0], outer[0]) {
            Side::Back
        } else if near(rect[3], outer[3]) {
            Side::Top
        } else if near(rect[1], outer[1]) {
            Side::Bottom
        } else {
            let mm = |x: f64| format!("{:.0} mm", x * 1e3);
            let msg = format!(
                "`{}` must reach the outside: put one side of its rectangle on the box's outer face (x = {} or {}, y = {} or {})",
                el.name.text,
                mm(outer[0]),
                mm(outer[2]),
                mm(outer[1]),
                mm(outer[3])
            );
            return self.fail(el.shape.as_ref().map_or(span, |e| e.span), msg);
        };
        let (length, cross) = match side {
            Side::Back | Side::Front => (rect[2] - rect[0], [rect[1], rect[3]]),
            Side::Bottom | Side::Top => (rect[3] - rect[1], [rect[0], rect[2]]),
        };
        let size = cross[1] - cross[0];
        let (area_one, count) = match round {
            None => (size * self.extrusion(span)?, 1),
            Some(c) => (PI * size * size / 4.0, c),
        };
        Ok(VentInfo { rect, round, side, length, cross, area_one: area_one.max(1e-5), count })
    }

    /// Returns the chamber a vent or duct starts from, by declaration index.
    pub fn vent_chamber(&self, i: usize) -> R<usize> {
        let el = self.prog.element(i);
        let n = &el.nodes[0];
        match self.prog.element_named(&n.text) {
            Some((c, e)) if e.kind == ElemKind::Chamber => Ok(c),
            _ => self.fail(n.span, "A vent starts from a chamber"),
        }
    }

    /// Returns the Helmholtz tuning of vent `i` on its chamber, for one cabinet.
    fn vent_tuning(&self, i: usize, v: &VentInfo) -> R<f64> {
        let c = self.vent_chamber(i)?;
        let Value::Num(volume, _) = self.elem_field(c, "volume", self.prog.element(i).name.span)? else {
            unreachable!()
        };
        Ok(v.vents(1).tuning(&self.air, volume.max(1e-4)))
    }
}
