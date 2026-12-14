//! The syntax tree. Every node keeps the span it came from, for diagnostics.

use crate::Span;
use crate::units::{Format, Unit};

#[derive(Clone, Debug)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum ExprKind {
    /// A number and the unit written after it, if any.
    Num(f64, Option<&'static Unit>),
    Str(Vec<StrPart>),
    Bool(bool),
    Name(String),
    /// `(x, y)`: a point or a vector.
    Vec2(Box<Expr>, Box<Expr>),
    List(Vec<Expr>),
    /// `[item for var in iter if cond]`, also as the single argument of a call.
    Comp {
        item: Box<Expr>,
        var: String,
        iter: Box<Expr>,
        cond: Option<Box<Expr>>,
    },
    Record(Vec<(String, Expr)>),
    /// `base.name`; the span is the name's.
    Field(Box<Expr>, String, Span),
    Index(Box<Expr>, Box<Expr>),
    Call(Box<Expr>, Vec<Arg>),
    Neg(Box<Expr>),
    Not(Box<Expr>),
    /// The span is the operator's.
    Binary(BinOp, Box<Expr>, Box<Expr>, Span),
    /// `a < b <= c`: each comparison with its operator's span.
    Compare(Box<Expr>, Vec<(CmpOp, Span, Expr)>),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    /// `then if cond else otherwise`.
    If(Box<Expr>, Box<Expr>, Box<Expr>),
    Range(Box<Expr>, Box<Expr>),
}

#[derive(Clone, Debug)]
pub enum StrPart {
    Lit(String),
    Expr(Expr, Format),
}

#[derive(Clone, Debug)]
pub struct Arg {
    pub name: Option<String>,
    pub value: Expr,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CmpOp {
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
}

/// A name as written, with its span.
#[derive(Clone, Debug)]
pub struct Name {
    pub text: String,
    pub span: Span,
}

/// One declaration: a column-0 line and its indented continuation.
#[derive(Clone, Debug)]
pub struct Decl {
    /// The `##` comment above it: help text and hover.
    pub doc: String,
    pub span: Span,
    pub kind: DeclKind,
}

#[derive(Clone, Debug)]
pub enum DeclKind {
    Version(f64),
    Enclosure { id: Name, name: String },
    View(String),
    Group(String),
    Param { name: Name, label: String, default: Expr, lo: Expr, hi: Expr, step: Option<Expr> },
    Let { name: Name, value: Expr },
    Fn { name: Name, params: Vec<String>, body: Expr },
    Extrude(Expr),
    Box { shape: Expr, panels: Expr },
    Panel(Expr),
    Wall { name: Option<Name>, shape: Expr },
    Text { text: Expr, at: Expr, anchor: Option<Expr> },
    Bounds(Expr),
    Element(Element),
    Handle { name: Name, at: Expr, axis: Option<Axis>, moves: Vec<Name>, keeping: Vec<Expr> },
    Readout { label: Expr, value: Expr },
    Warn(Vec<WarnBranch>),
    Preset { name: String, values: Vec<(Name, Expr)> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
}

#[derive(Clone, Debug)]
pub struct WarnBranch {
    pub cond: Expr,
    pub on: Option<Name>,
    pub message: Expr,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElemKind {
    Node,
    Chamber,
    Duct,
    Branch,
    Radiator,
    Driver,
    Vent,
}

impl ElemKind {
    pub fn keyword(self) -> &'static str {
        match self {
            Self::Node => "node",
            Self::Chamber => "chamber",
            Self::Duct => "duct",
            Self::Branch => "branch",
            Self::Radiator => "radiator",
            Self::Driver => "driver",
            Self::Vent => "vent",
        }
    }

    /// The clauses each kind takes, in the order they are listed in messages.
    pub fn clauses(self) -> &'static [&'static str] {
        match self {
            Self::Node => &["label"],
            Self::Chamber => &["volume", "label"],
            Self::Duct => &["area", "length", "label"],
            Self::Branch => &["resistance", "mass", "compliance", "label"],
            Self::Radiator => &["area", "count", "joined", "label"],
            Self::Driver => &["at", "normal", "along", "count", "label"],
            Self::Vent => &["tuned", "label"],
        }
    }

    /// The fields an element of this kind exposes, for `name.field`.
    pub fn fields(self) -> &'static [&'static str] {
        match self {
            Self::Node => &[],
            Self::Chamber => &["volume", "shape", "area"],
            Self::Duct => &["area", "length", "shape"],
            Self::Branch => &["resistance", "mass", "compliance"],
            Self::Radiator => &["area", "count"],
            Self::Driver => &["count", "centre", "normal", "along", "displacement", "cutout", "depth", "body"],
            Self::Vent => &["tuning", "area", "area_one", "count", "length", "mass", "shape"],
        }
    }
}

/// An acoustic element: `KIND name [connection] [= shape] clauses…`.
#[derive(Clone, Debug)]
pub struct Element {
    pub kind: ElemKind,
    pub name: Name,
    /// Node names, in the order the connection gives them: from/to, at, front/rear.
    pub nodes: Vec<Name>,
    pub shape: Option<Expr>,
    pub clauses: Vec<(Name, Expr)>,
}

impl Element {
    pub fn clause(&self, word: &str) -> Option<&Expr> {
        self.clauses.iter().find(|(n, _)| n.text == word).map(|(_, e)| e)
    }
}
