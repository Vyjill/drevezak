//! The enclosure description language of drevezak: a text file that declares an enclosure's
//! parameters, geometry and network, read into the same [`Schema`] and [`Build`] the built-in
//! Rust types give. For the app's editor and its bindings; the language itself is described in
//! `docs/enclosure-language.md`.
//!
//! - [`analyze`] checks a source as it is typed: located diagnostics, and the schema.
//! - [`build`] builds it for a driver, a drive and losses; [`drag`] moves a handle.
//! - [`TEMPLATES`] are the starting points the editor offers.
//!
//! Everything is stateless: each call parses the source again. `analyze` takes 0.13 ms on the
//! slot template (WASM in Node, measured 2026-12-14).

mod ast;
mod builtins;
mod elements;
mod emit;
mod eval;
mod handles;
mod lexer;
mod parser;
mod program;
mod units;
mod value;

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
}

/// The editor's starting points: (name, source).
pub const TEMPLATES: [(&str, &str); 3] = [
    ("Sealed box", include_str!("../templates/sealed.dvz")),
    ("Vented box, round ports", include_str!("../templates/vented.dvz")),
    ("Slot-vented box", include_str!("../templates/slot.dvz")),
];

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
    Analysis { diagnostics: tidy(diags), schema }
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
    let ev = Eval::new(&prog, values, driver);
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
