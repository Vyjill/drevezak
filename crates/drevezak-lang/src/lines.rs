//! Lines: ducts and Par segments in series, from a chamber or a node to an open end, a
//! closed end or another node.
//!
//! What a line derives, for an array of N cabinets (areas × N, as the network gets them):
//! - Inner end: 0.614 × the radius of one cabinet's first area, added to the first segment.
//!   On by default when the line starts at a chamber (`inner_end` clause).
//! - Outer end: the flanged end correction of the open end, joined across the array unless
//!   `joined false`. A joined end is a slot spanning the extrusion, so a rectangle (its area
//!   over the extrusion high, `acoustics::flange_end`); a separate one a circle, 8 / (3π) ×
//!   its radius. Only for tunings and masses: the radiator carries it in the solve.
//! - Continuation: a line ending at a node where exactly one other line starts goes on
//!   through it, so a shared mouth counts in both paths' lengths and tunings.
//! - Tuning: the lowest resonance of the starting chamber with the whole path, the mouth a
//!   pressure release (`line_tuning`); a `tuned` clause overrides it.

use std::f64::consts::PI;

use drevezak_cabinets::{INNER_END, line_tuning};
use drevezak_core::acoustics::{flange_end, par};

use crate::ast::{ElemKind, Element, End};
use crate::eval::{Eval, R};
use crate::units::Dim;
use crate::value::{Geom, P, Seg, Value};

/// A segment as the acoustics see it: areas of the whole array, length with end corrections.
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub areas: [f64; 2],
    pub length: f64,
    pub par: bool,
}

/// Smallest area and length a segment takes, per cabinet, so a closed-up geometry still solves.
const MIN_AREA: f64 = 1e-5;
const MIN_LENGTH: f64 = 1e-4;

/// A line's own segments, per cabinet and floored, the outlines its segments draw, and where
/// its last segment ends in the section, if it is drawn.
#[derive(Clone, Debug)]
pub struct LineInfo {
    pub segs: Vec<Seg>,
    pub outlines: Vec<Geom>,
    pub end: Option<P>,
    /// Added to the first segment: the inner end correction, if on.
    pub inner_end: f64,
}

impl Eval<'_> {
    /// Returns line `i`'s segments, flattened from its path.
    pub fn line_info(&self, i: usize) -> R<LineInfo> {
        let el = self.prog.element(i);
        let path = el.path.as_ref().expect("the parser gives every line a path");
        let mut segs = Vec::new();
        let mut outlines = Vec::new();
        let mut end = None;
        for e in &path.segs {
            match self.expr(e, None)? {
                Value::Segs(s) => {
                    segs.extend(s.segs.iter().cloned());
                    outlines.extend(s.outlines.iter().cloned());
                    end = s.end;
                }
                Value::List(items) if items.iter().all(|x| matches!(x, Value::Segs(_))) => {
                    for x in items.iter() {
                        let Value::Segs(s) = x else { unreachable!() };
                        segs.extend(s.segs.iter().cloned());
                        outlines.extend(s.outlines.iter().cloned());
                        end = s.end;
                    }
                }
                other => {
                    return self.fail(
                        e.span,
                        format!("A line's segments come from duct(…), par(…) or channel(…), not {}", other.type_name()),
                    );
                }
            }
        }
        if segs.is_empty() {
            return self.fail(el.name.span, format!("`{}` has no segments", el.name.text));
        }
        for s in &mut segs {
            s.areas = s.areas.map(|a| a.max(MIN_AREA));
            s.length = s.length.max(MIN_LENGTH);
        }
        let first = segs[0].areas[0];
        let inner_end = if self.flag(el, "inner_end", self.line_chamber(i).is_some())? {
            INNER_END * (first / PI).sqrt()
        } else {
            0.0
        };
        Ok(LineInfo { segs, outlines, end, inner_end })
    }

    /// Returns the chamber line `i` starts from, if it starts from one.
    pub fn line_chamber(&self, i: usize) -> Option<usize> {
        let el = self.prog.element(i);
        let start = el.path.as_ref()?.start.node()?;
        self.prog.element_named(&start.text).filter(|(_, e)| e.kind == ElemKind::Chamber).map(|(c, _)| c)
    }

    /// Returns the line that line `i` continues into: the only other line starting at the node
    /// it ends at.
    fn continuation(&self, i: usize) -> Option<usize> {
        let end = self.prog.element(i).path.as_ref()?.end.node()?;
        let mut next = self.prog.elements_of(ElemKind::Line).filter(|&(j, e)| {
            j != i && e.path.as_ref().and_then(|p| p.start.node()).is_some_and(|s| s.text == end.text)
        });
        let first = next.next().map(|(j, _)| j);
        if next.next().is_some() { None } else { first }
    }

    /// Returns the path from line `i`'s start to where it ends, continuations included, as
    /// the acoustics see it for the whole array: the outer end added to the last piece if
    /// the path ends open.
    pub fn acoustic_path(&self, i: usize) -> R<Vec<Piece>> {
        let n = f64::from(self.cabinets);
        let mut pieces = Vec::new();
        let mut seen = vec![i];
        let mut at = i;
        loop {
            let info = self.line_info(at)?;
            for (k, s) in info.segs.iter().enumerate() {
                let length = s.length + if k == 0 { info.inner_end } else { 0.0 };
                pieces.push(Piece { areas: s.areas.map(|a| a * n), length, par: s.par });
            }
            match self.continuation(at) {
                Some(next) if !seen.contains(&next) => {
                    seen.push(next);
                    at = next;
                }
                _ => break,
            }
        }
        let el = self.prog.element(at);
        if matches!(el.path.as_ref().map(|p| &p.end), Some(End::Open(_))) {
            let last = pieces.last_mut().expect("a line has segments");
            let side = self.open_side(el, last.areas[1] / n)?;
            let opening = if self.joined(el)? { last.areas[1] } else { last.areas[1] / n };
            last.length += flange_end(opening, side);
        }
        Ok(pieces)
    }

    /// Returns whether line `el`'s open end joins its neighbours' across the array.
    pub fn joined(&self, el: &Element) -> R<bool> {
        self.flag(el, "joined", true)
    }

    /// Returns the side of the rectangle line `el`'s open end radiates as, given its area
    /// `area` per cabinet: joined, it spans the extrusion, so `area` over the extrusion;
    /// None (a circle) if it is not joined or nothing is extruded.
    pub fn open_side(&self, el: &Element, area: f64) -> R<Option<f64>> {
        if !self.joined(el)? || self.prog.extrude.is_none() {
            return Ok(None);
        }
        let depth = self.extrusion(el.name.span)?;
        Ok((depth > 0.0).then(|| area / depth))
    }

    /// Returns the acoustic mass of line `i`'s path for the whole array, end corrections
    /// included: ρ Σ l / S, with S the mean area of a Par segment.
    pub fn line_mass(&self, i: usize) -> R<f64> {
        let p = self.acoustic_path(i)?;
        Ok(self.air.rho * p.iter().map(|s| s.length / (0.5 * (s.areas[0] + s.areas[1])).max(1e-12)).sum::<f64>())
    }

    /// Returns the frequency line `i`'s loss is defined at: its `tuned` clause, else its
    /// starting chamber's resonance with the path. None if neither applies.
    pub fn line_tuning(&self, i: usize) -> R<Option<f64>> {
        let el = self.prog.element(i);
        if let Some(f) = self.clause(el, "tuned", Dim::FREQUENCY)? {
            return Ok(Some(f));
        }
        let Some(c) = self.line_chamber(i) else { return Ok(None) };
        let Value::Num(v, _) = self.elem_field(c, "volume", el.name.span)? else { unreachable!() };
        let volume = v.max(1e-4) * f64::from(self.cabinets);
        let p = self.acoustic_path(i)?;
        if p.iter().all(|s| !s.par) {
            let ducts: Vec<(f64, f64)> = p.iter().map(|s| (s.areas[0], s.length)).collect();
            return Ok(Some(line_tuning(&self.air, volume, &ducts)));
        }
        Ok(Some(resonance(self, volume, &p)))
    }

    pub(crate) fn line_field(&self, i: usize, f: &str) -> R<Value> {
        let el = self.prog.element(i);
        let len = |x: f64| Ok(Value::Num(x, Dim::LENGTH));
        match f {
            "length" => len(self.line_info(i)?.segs.iter().map(|s| s.length).sum()),
            "acoustic_length" => len(self.acoustic_path(i)?.iter().map(|s| s.length).sum()),
            "quarter_wave" => {
                let l: f64 = self.acoustic_path(i)?.iter().map(|s| s.length).sum();
                Ok(Value::Num(self.air.c / (4.0 * l.max(1e-6)), Dim::FREQUENCY))
            }
            "tuning" => match self.line_tuning(i)? {
                Some(f) => Ok(Value::Num(f, Dim::FREQUENCY)),
                None => self.fail(
                    el.name.span,
                    format!(
                        "`{}` starts at a node, not a chamber: it has no tuning unless given one with `tuned`",
                        el.name.text
                    ),
                ),
            },
            _ => unreachable!("line fields are listed in ElemKind::fields"),
        }
    }
}

/// Returns the lowest frequency (Hz) at which chamber `volume` resonates with `path`, the
/// mouth a pressure release: like `line_tuning`, through Par segments too. 1 kHz if none is
/// found below.
fn resonance(ev: &Eval, volume: f64, path: &[Piece]) -> f64 {
    let air = ev.air;
    let compliance = volume / (air.rho * air.c * air.c);
    let mismatch = |f: f64| {
        let w = 2.0 * PI * f;
        let z = path.iter().rev().fold(drevezak_core::Complex64::new(0.0, 0.0), |z, s| {
            let m = par(&air, s.areas[0], s.areas[1], s.length, f);
            (m.a * z + m.b) / (m.c * z + m.d)
        });
        z.im - 1.0 / (w * compliance)
    };
    let mut f = 1.0;
    while f < 1000.0 {
        let next = f * 1.01;
        if mismatch(next) >= 0.0 {
            let (mut lo, mut hi) = (f, next);
            for _ in 0..60 {
                let mid = 0.5 * (lo + hi);
                if mismatch(mid) < 0.0 { lo = mid } else { hi = mid }
            }
            return 0.5 * (lo + hi);
        }
        f = next;
    }
    1000.0
}
