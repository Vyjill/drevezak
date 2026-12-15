//! Runtime values: numbers with their dimension, points, lists, records and shapes.

use std::rc::Rc;

use drevezak_cabinets::geometry::shoelace;

use crate::units::Dim;

/// A point or a vector in the section (m).
pub type P = [f64; 2];

#[derive(Clone, Debug)]
pub enum Value {
    /// SI value and dimension.
    Num(f64, Dim),
    Bool(bool),
    Str(Rc<str>),
    /// A point (a length) or a direction (a number).
    Vec2(P, Dim),
    List(Rc<Vec<Value>>),
    /// `lo..hi`: bounds, or integers to iterate over (`hi` excluded).
    Range(f64, f64, Dim),
    Record(Rc<Vec<(String, Value)>>),
    Shape(Rc<Geom>),
    /// Segments of a line, from `duct`, `par` or `channel`.
    Segs(Rc<Segs>),
}

/// A shape in the section, in metres.
#[derive(Clone, Debug, PartialEq)]
pub enum Geom {
    /// x0, y0, x1, y1, with x0 ≤ x1 and y0 ≤ y1.
    Rect([f64; 4]),
    /// A closed polygon.
    Poly(Vec<P>),
    /// An open polyline.
    Path(Vec<P>),
    Segment(P, P),
    /// Several shapes as one: the two halves of a mirrored chamber, say.
    Multi(Vec<Geom>),
    /// A vent's ducts as the section shows them, one rectangle each.
    Vent(VentShape),
}

/// A vent's ducts: slots spanning the whole extrusion, or `round` tubes whose diameter is
/// the rectangle's width across the duct.
#[derive(Clone, Debug, PartialEq)]
pub struct VentShape {
    /// One per duct, all the same size.
    pub rects: Vec<[f64; 4]>,
    /// Tubes per rectangle, or None for slots.
    pub round: Option<u32>,
    /// A slot made of units this wide along the extrusion (v1's "width per driver").
    pub per: Option<f64>,
    /// The direction the mouths face, if given; else the box face the rectangles reach.
    pub out: Option<P>,
}

impl Geom {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Rect(_) => "a rectangle",
            Self::Poly(_) => "a polygon",
            Self::Path(_) => "a path",
            Self::Segment(..) => "a segment",
            Self::Multi(_) => "a group of shapes",
            Self::Vent(_) => "a vent shape",
        }
    }

    /// Returns the outline: the corners of a rectangle, the points of a polygon or a path;
    /// every part's, one after the other, for a group or a vent.
    pub fn points(&self) -> Vec<P> {
        match self {
            Self::Rect(r) => corners(r),
            Self::Vent(v) => v.rects.iter().flat_map(corners).collect(),
            Self::Poly(p) | Self::Path(p) => p.clone(),
            Self::Segment(a, b) => vec![*a, *b],
            Self::Multi(parts) => parts.iter().flat_map(Self::points).collect(),
        }
    }

    /// Returns the parts drawn one by one: each shape of a group, else the shape itself.
    pub fn parts(&self) -> Vec<&Geom> {
        match self {
            Self::Multi(parts) => parts.iter().flat_map(Self::parts).collect(),
            _ => vec![self],
        }
    }

    /// Returns the enclosed area of a closed shape; of a group, the sum of its parts'.
    pub fn area(&self) -> Option<f64> {
        match self {
            Self::Rect(_) | Self::Poly(_) => Some(shoelace(&self.points())),
            Self::Vent(v) => Some(v.rects.iter().map(|r| shoelace(&corners(r))).sum()),
            Self::Multi(parts) => parts.iter().map(Self::area).sum(),
            Self::Path(_) | Self::Segment(..) => None,
        }
    }

    /// Returns the length of an open shape; of a group, the sum of its parts'.
    pub fn length(&self) -> Option<f64> {
        match self {
            Self::Path(p) => Some(p.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum()),
            Self::Segment(a, b) => Some((b[0] - a[0]).hypot(b[1] - a[1])),
            Self::Multi(parts) => parts.iter().map(Self::length).sum(),
            _ => None,
        }
    }
}

/// Returns the corners of rectangle `r`, anticlockwise from its lower left.
pub fn corners(r: &[f64; 4]) -> Vec<P> {
    vec![[r[0], r[1]], [r[2], r[1]], [r[2], r[3]], [r[0], r[3]]]
}

/// One segment of a line: a duct (both areas equal) or a Par segment, per cabinet (m², m).
#[derive(Clone, Debug, PartialEq)]
pub struct Seg {
    pub areas: [f64; 2],
    pub length: f64,
    pub par: bool,
    pub label: Option<String>,
}

/// Segments in series, the outlines they draw, and where they end in the section, if they
/// are drawn (a channel's last point).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Segs {
    pub segs: Vec<Seg>,
    pub outlines: Vec<Geom>,
    pub end: Option<P>,
}

impl Value {
    pub fn str(s: &str) -> Self {
        Self::Str(s.into())
    }

    /// Returns what the value is, for messages: "a length", "a list", "a rectangle"...
    pub fn type_name(&self) -> String {
        match self {
            Self::Num(_, d) => d.name(),
            Self::Bool(_) => "true or false".to_owned(),
            Self::Str(_) => "a string".to_owned(),
            Self::Vec2(_, d) if d.concrete() == Dim::LENGTH => "a point".to_owned(),
            Self::Vec2(..) => "a vector".to_owned(),
            Self::List(_) => "a list".to_owned(),
            Self::Range(..) => "a range".to_owned(),
            Self::Record(_) => "a record".to_owned(),
            Self::Shape(g) => g.name().to_owned(),
            Self::Segs(_) => "line segments".to_owned(),
        }
    }

    pub fn record(fields: Vec<(&str, Value)>) -> Self {
        Self::Record(Rc::new(fields.into_iter().map(|(k, v)| (k.to_owned(), v)).collect()))
    }
}
