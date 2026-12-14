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
    /// A vent's duct as the section shows it: a slot spanning the whole extrusion, or
    /// `round` tubes whose diameter is the rectangle's width across the duct.
    Vent {
        rect: [f64; 4],
        round: Option<u32>,
    },
}

impl Geom {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Rect(_) => "a rectangle",
            Self::Poly(_) => "a polygon",
            Self::Path(_) => "a path",
            Self::Segment(..) => "a segment",
            Self::Vent { .. } => "a vent shape",
        }
    }

    /// Returns the outline: the corners of a rectangle, the points of a polygon or a path.
    pub fn points(&self) -> Vec<P> {
        match self {
            Self::Rect(r) | Self::Vent { rect: r, .. } => vec![[r[0], r[1]], [r[2], r[1]], [r[2], r[3]], [r[0], r[3]]],
            Self::Poly(p) | Self::Path(p) => p.clone(),
            Self::Segment(a, b) => vec![*a, *b],
        }
    }

    /// Returns the enclosed area of a closed shape.
    pub fn area(&self) -> Option<f64> {
        match self {
            Self::Rect(_) | Self::Poly(_) | Self::Vent { .. } => Some(shoelace(&self.points())),
            Self::Path(_) | Self::Segment(..) => None,
        }
    }

    /// Returns the length of an open shape.
    pub fn length(&self) -> Option<f64> {
        match self {
            Self::Path(p) => Some(p.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum()),
            Self::Segment(a, b) => Some((b[0] - a[0]).hypot(b[1] - a[1])),
            _ => None,
        }
    }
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
        }
    }

    pub fn record(fields: Vec<(&str, Value)>) -> Self {
        Self::Record(Rc::new(fields.into_iter().map(|(k, v)| (k.to_owned(), v)).collect()))
    }
}
