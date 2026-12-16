//! The enclosure description language of drevezak: a text file that declares an enclosure's
//! parameters, geometry and network, read into the same [`Schema`] and [`Build`] the built-in
//! Rust types give. For the app's editor and its bindings; the language itself is described in
//! `docs/enclosure-language.md`.
//!
//! - [`analyze`] checks a source as it is typed: located diagnostics, and the schema.
//! - [`build`] builds it for a driver, a drive and losses; [`drag`] moves a handle.
//! - [`TEMPLATES`] are the starting points the editor offers; [`ENCLOSURES`] the built-in
//!   types written in the language, checked against the Rust types in `parity.rs`. [`port`]
//!   converts a built-in type's values for its port: the stack view builds through the ports,
//!   since only the language places a cabinet's openings.
//! - [`assist`] gives the editor its completions, parameter hints and hover docs.
//!
//! Everything is stateless: each call parses the source again. `analyze` takes 0.13 ms on the
//! slot template (WASM in Node, measured 2026-12-14).

pub mod assist;
mod ast;
mod builtins;
mod docs;
mod elements;
mod emit;
mod eval;
mod handles;
mod lexer;
mod lines;
mod parser;
mod program;
mod units;
mod value;

#[cfg(test)]
mod parity;
#[cfg(test)]
mod reference;
#[cfg(test)]
mod tests;

use drevezak_cabinets::{Build, Drive, DriverSpec, Losses, Schema, Values, builtin_drivers};
use serde::Serialize;

use crate::eval::Eval;
use crate::program::Program;

/// A byte range of the source.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    /// Returns the empty span at byte `pos`.
    pub fn at(pos: usize) -> Self {
        Self { start: pos, end: pos }
    }

    /// Returns the span from the start of `self` to the end of `other`.
    pub fn join(self, other: Self) -> Self {
        Self { start: self.start.min(other.start), end: self.end.max(other.end) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

/// A problem in a source, located.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Diagnostic {
    pub span: Span,
    pub severity: Severity,
    pub message: String,
}

impl Diagnostic {
    pub fn error(span: Span, message: impl Into<String>) -> Self {
        Self { span, severity: Severity::Error, message: message.into() }
    }

    pub fn warning(span: Span, message: impl Into<String>) -> Self {
        Self { span, severity: Severity::Warning, message: message.into() }
    }

    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }
}

/// What [`analyze`] finds in a source.
#[derive(Clone, Debug, Serialize)]
pub struct Analysis {
    /// Sorted by position, without duplicates.
    pub diagnostics: Vec<Diagnostic>,
    /// The schema, if every parameter evaluated.
    pub schema: Option<Schema>,
    /// The declarations that name a part of the cabinet, in source order.
    pub parts: Vec<Part>,
}

/// A declaration naming a part of the cabinet: an element or a named wall. Its `name` is the
/// `part` of the network elements, shapes and mounts it gives, so the app can link them to it.
#[derive(Clone, Debug, Serialize)]
pub struct Part {
    pub name: String,
    /// The whole declaration, clauses included.
    pub span: Span,
}

/// The editor's starting points: (name, source).
pub const TEMPLATES: [(&str, &str); 3] = [
    ("Sealed box", include_str!("../templates/sealed.dvz")),
    ("Vented box, round ports", include_str!("../templates/vented.dvz")),
    ("Slot-vented box", include_str!("../templates/slot.dvz")),
];

/// The built-in enclosure types written in the language, in the app's menu order: (id of
/// the Rust type each reproduces, source).
pub const ENCLOSURES: [(&str, &str); 11] = [
    ("sealed", include_str!("../enclosures/sealed.dvz")),
    ("vented", include_str!("../enclosures/vented.dvz")),
    ("bandpass4", include_str!("../enclosures/bandpass4.dvz")),
    ("bandpass6", include_str!("../enclosures/bandpass6.dvz")),
    ("rlh", include_str!("../enclosures/rlh.dvz")),
    ("th", include_str!("../enclosures/th.dvz")),
    ("paraflex", include_str!("../enclosures/paraflex.dvz")),
    ("x1", include_str!("../enclosures/x1.dvz")),
    ("mirrored", include_str!("../enclosures/mirrored.dvz")),
    ("mtb", include_str!("../enclosures/mtb.dvz")),
    ("f1", include_str!("../enclosures/f1.dvz")),
];

/// Returns the port of built-in type `id` in [`ENCLOSURES`], with `values` of the Rust type
/// as the port takes them: the Rust types keep angles in degrees, the language in radians.
/// None if `id` has no port.
pub fn port(id: &str, values: &Values) -> Option<(&'static str, Values)> {
    let (_, src) = ENCLOSURES.iter().find(|(i, _)| *i == id)?;
    let degrees: Vec<String> =
        drevezak_cabinets::find(id)?.schema().params.into_iter().filter(|p| p.unit == "°").map(|p| p.key).collect();
    let values =
        values.iter().map(|(k, v)| (k.clone(), if degrees.contains(k) { v.to_radians() } else { *v })).collect();
    Some((src, values))
}

/// Returns `diags` sorted by position, without duplicates.
fn tidy(mut diags: Vec<Diagnostic>) -> Vec<Diagnostic> {
    diags.sort_by_key(|d| (d.span.start, d.span.end));
    diags.dedup();
    diags
}

fn program(src: &str, diags: &mut Vec<Diagnostic>) -> Program {
    let (decls, broken) = parser::parse(src, diags);
    Program::new(decls, broken, diags)
}

/// Checks `src` at its defaults, built for the first built-in driver: every declaration is
/// evaluated, so every error shows. Returns the diagnostics and, if the parameters evaluate,
/// the schema.
pub fn analyze(src: &str) -> Analysis {
    let mut diags = Vec::new();
    let prog = program(src, &mut diags);
    let driver = &builtin_drivers()[0];
    let values = Values::new();
    let ev = Eval::new(&prog, &values, driver);
    let schema = emit::schema(&ev).ok();
    let _ = emit::build(&ev, &Drive::default(), &Losses::NONE);
    for d in &prog.decls {
        if let ast::DeclKind::Let { name, .. } | ast::DeclKind::Wall { name: Some(name), .. } = &d.kind {
            let _ = ev.expr(&ast::Expr { kind: ast::ExprKind::Name(name.text.clone()), span: name.span }, None);
        }
    }
    diags.extend(ev.diags.take());
    let parts = prog
        .decls
        .iter()
        .filter_map(|d| {
            let name = match &d.kind {
                ast::DeclKind::Element(el) if el.kind != ast::ElemKind::Node => &el.name,
                ast::DeclKind::Wall { name: Some(name), .. } => name,
                _ => return None,
            };
            Some(Part { name: name.text.clone(), span: d.span })
        })
        .collect();
    Analysis { diagnostics: tidy(diags), schema, parts }
}

/// Returns the schema of `src`, or its errors.
pub fn schema(src: &str) -> Result<Schema, Vec<Diagnostic>> {
    let a = analyze(src);
    match a.schema {
        Some(s) if !a.diagnostics.iter().any(Diagnostic::is_error) => Ok(s),
        _ => Err(a.diagnostics.into_iter().filter(Diagnostic::is_error).collect()),
    }
}

/// Builds `src` from `values` (SI, keyed like the schema; a missing key takes its default)
/// with `driver`, for `drive.cabinets` cabinets, with `losses`. Fails with the errors if the
/// source has any.
pub fn build(
    src: &str,
    values: &Values,
    driver: &DriverSpec,
    drive: &Drive,
    losses: &Losses,
) -> Result<Build, Vec<Diagnostic>> {
    let mut diags = Vec::new();
    let prog = program(src, &mut diags);
    let ev = Eval::with_cabinets(&prog, values, driver, drive.cabinets);
    let built = if diags.iter().any(Diagnostic::is_error) { None } else { emit::build(&ev, drive, losses).ok() };
    diags.extend(ev.diags.take());
    match built {
        Some(b) if !diags.iter().any(Diagnostic::is_error) => Ok(b),
        _ => Err(tidy(diags.into_iter().filter(Diagnostic::is_error).collect())),
    }
}

/// Returns `values` with handle `handle` of `src` dragged to (`x`, `y`), section coordinates.
/// The moved parameters are clamped to their bounds. An unknown handle, a source with errors,
/// or a drag that does not converge returns `values` unchanged.
pub fn drag(src: &str, handle: &str, x: f64, y: f64, values: &Values, driver: &DriverSpec) -> Values {
    let mut diags = Vec::new();
    let prog = program(src, &mut diags);
    if diags.iter().any(Diagnostic::is_error) {
        return values.clone();
    }
    handles::drag(&prog, handle, x, y, values, driver)
}
