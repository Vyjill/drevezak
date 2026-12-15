//! The parsed file as the evaluator sees it: every name bound to its declaration, plus the
//! checks that need no evaluation (duplicates, unknown names, connections).

use std::collections::HashMap;

use crate::ast::{Decl, DeclKind, ElemKind, Element, Expr, ExprKind, Name, StrPart};
use crate::{Diagnostic, Span};

/// What a global name is bound to; the index is the declaration's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Global {
    Param(usize),
    Let(usize),
    Fn(usize),
    Elem(usize),
    Wall(usize),
}

/// Inputs every file can read.
pub const INPUTS: [&str; 4] = ["pi", "driver", "air", "extrusion"];

/// Built-in functions.
pub const FUNCTIONS: [&str; 37] = [
    "sqrt",
    "cbrt",
    "sin",
    "cos",
    "tan",
    "atan2",
    "hypot",
    "abs",
    "min",
    "max",
    "clamp",
    "round",
    "floor",
    "ceil",
    "exp",
    "log",
    "sum",
    "any",
    "all",
    "len",
    "rect",
    "poly",
    "path",
    "segment",
    "area",
    "length",
    "mirror",
    "translate",
    "duct",
    "par",
    "channel",
    "slot",
    "helmholtz",
    "vent_length",
    "sealed_resonance",
    "inner_end",
    "outer_end",
];

/// Names a declaration may not take: the inputs and the connection words.
const TAKEN: [&str; 7] = ["pi", "driver", "air", "extrusion", "open", "closed", "ground"];

#[derive(Debug, Default)]
pub struct Program {
    pub decls: Vec<Decl>,
    pub globals: HashMap<String, Global>,
    /// Parameters, in source order, with their group.
    pub params: Vec<(usize, String)>,
    /// Elements, in source order.
    pub elements: Vec<usize>,
    pub enclosure: Option<usize>,
    pub extrude: Option<usize>,
    pub boxed: Option<usize>,
    pub panels: Option<usize>,
    pub view: Option<usize>,
    pub bounds: Option<usize>,
    /// Names of declarations that failed to parse: known, so their uses are not reported
    /// again, but without a value.
    pub broken: Vec<String>,
}

impl Program {
    /// Binds the names of `decls`; `broken` are the names of declarations that did not
    /// parse. Problems go to `diags`.
    pub fn new(decls: Vec<Decl>, broken: Vec<String>, diags: &mut Vec<Diagnostic>) -> Self {
        let mut p = Self { decls, broken, ..Self::default() };
        let mut group = String::new();
        for i in 0..p.decls.len() {
            let d = &p.decls[i];
            let span = d.span;
            let (name, global) = match &d.kind {
                DeclKind::Param { name, .. } => {
                    p.params.push((i, group.clone()));
                    (Some(name), Global::Param(i))
                }
                DeclKind::Let { name, .. } => (Some(name), Global::Let(i)),
                DeclKind::Fn { name, .. } => (Some(name), Global::Fn(i)),
                DeclKind::Wall { name, .. } => (name.as_ref(), Global::Wall(i)),
                DeclKind::Element(e) => {
                    p.elements.push(i);
                    (Some(&e.name), Global::Elem(i))
                }
                DeclKind::Group(g) => {
                    group.clone_from(g);
                    continue;
                }
                DeclKind::Enclosure { .. } => {
                    once(&mut p.enclosure, i, span, "enclosure", diags);
                    continue;
                }
                DeclKind::Extrude(_) => {
                    once(&mut p.extrude, i, span, "extrude", diags);
                    continue;
                }
                DeclKind::Box { .. } => {
                    once(&mut p.boxed, i, span, "box", diags);
                    continue;
                }
                DeclKind::Panels(_) => {
                    once(&mut p.panels, i, span, "panels", diags);
                    continue;
                }
                DeclKind::View { .. } => {
                    once(&mut p.view, i, span, "view", diags);
                    continue;
                }
                DeclKind::Bounds(_) => {
                    once(&mut p.bounds, i, span, "bounds", diags);
                    continue;
                }
                DeclKind::Version(v) => {
                    if *v != 1.0 {
                        diags.push(Diagnostic::error(
                            span,
                            format!("Unknown language version {v}: this app reads version 1"),
                        ));
                    }
                    continue;
                }
                _ => continue,
            };
            let Some(name) = name else { continue };
            if TAKEN.contains(&name.text.as_str()) {
                diags.push(Diagnostic::error(name.span, format!("`{}` is reserved: choose another name", name.text)));
            } else if p.globals.contains_key(&name.text) {
                diags.push(Diagnostic::error(
                    name.span,
                    format!("`{}` is already declared: choose another name", name.text),
                ));
            } else {
                p.globals.insert(name.text.clone(), global);
            }
        }
        if let (Some(_), Some(i)) = (p.boxed, p.panels) {
            diags.push(Diagnostic::error(p.decls[i].span, "The box gives the panel thickness already"));
        }
        if p.enclosure.is_none() {
            diags.push(Diagnostic::error(Span::at(0), "Missing the header: enclosure ID \"Name\""));
        }
        if !p.elements.iter().any(|&i| p.element(i).kind == ElemKind::Driver) {
            diags.push(Diagnostic::error(Span::at(0), "No driver: add one, e.g. driver woofer front open rear box"));
        }
        p.check(diags);
        p
    }

    /// Returns whether parameter `i` is a count: its default and bounds are whole numbers
    /// written without a unit.
    pub fn is_count(&self, i: usize) -> bool {
        let DeclKind::Param { default, lo, hi, .. } = &self.decls[i].kind else { return false };
        let int = |e: &Expr| matches!(e.kind, ExprKind::Num(v, None) if v.fract() == 0.0);
        int(default) && int(lo) && int(hi)
    }

    pub fn element(&self, i: usize) -> &Element {
        match &self.decls[i].kind {
            DeclKind::Element(e) => e,
            _ => unreachable!("element indices point at elements"),
        }
    }

    /// Returns the elements of kind `kind`, with their declaration index.
    pub fn elements_of(&self, kind: ElemKind) -> impl Iterator<Item = (usize, &Element)> {
        self.elements.iter().map(|&i| (i, self.element(i))).filter(move |(_, e)| e.kind == kind)
    }

    /// Returns the element named `name`, if any.
    pub fn element_named(&self, name: &str) -> Option<(usize, &Element)> {
        match self.globals.get(name) {
            Some(Global::Elem(i)) => Some((*i, self.element(*i))),
            _ => None,
        }
    }

    /// Returns the parameter named `name`, if any.
    pub fn param_named(&self, name: &str) -> Option<usize> {
        match self.globals.get(name) {
            Some(Global::Param(i)) => Some(*i),
            _ => None,
        }
    }

    /// Reports unknown names in every expression, and connections to anything but a node.
    fn check(&self, diags: &mut Vec<Diagnostic>) {
        for d in &self.decls {
            let mut locals = Vec::new();
            match &d.kind {
                DeclKind::Param { name, default, lo, hi, step, .. } => {
                    self.walk(default, &mut locals, diags);
                    for b in [lo, hi] {
                        self.walk(b, &mut locals, diags);
                        if mentions(b, &name.text) {
                            diags.push(Diagnostic::error(b.span, format!("A bound of `{}` cannot use it", name.text)));
                        }
                    }
                    if let Some(s) = step {
                        self.walk(s, &mut locals, diags);
                    }
                }
                DeclKind::Let { value, .. } => self.walk(value, &mut locals, diags),
                DeclKind::Fn { params, body, .. } => {
                    locals.extend(params.iter().cloned());
                    self.walk(body, &mut locals, diags);
                }
                DeclKind::Extrude(e) | DeclKind::Panel(e) | DeclKind::Panels(e) | DeclKind::Bounds(e) => {
                    self.walk(e, &mut locals, diags);
                }
                DeclKind::Wall { shape, .. } => self.walk(shape, &mut locals, diags),
                DeclKind::Box { shape, panels } => {
                    self.walk(shape, &mut locals, diags);
                    self.walk(panels, &mut locals, diags);
                }
                DeclKind::Text { text, at, anchor } => {
                    for e in [Some(text), Some(at), anchor.as_ref()].into_iter().flatten() {
                        self.walk(e, &mut locals, diags);
                    }
                }
                DeclKind::Element(el) => {
                    let segs = el.path.iter().flat_map(|p| &p.segs);
                    for e in el.shape.iter().chain(segs).chain(el.clauses.iter().map(|(_, e)| e)) {
                        self.walk(e, &mut locals, diags);
                    }
                    for n in &el.nodes {
                        self.check_node(el, n, diags);
                    }
                }
                DeclKind::Handle { name, at, axis, moves, keeping } => {
                    self.walk(at, &mut locals, diags);
                    let fixed = if axis.is_some() { 1 } else { 2 } + keeping.len();
                    if moves.len() != fixed {
                        let msg = format!(
                            "`{}` moves {} parameter{} but fixes {fixed} value{}: the handle's free axes ({}) plus \
                             each `keeping`; make the counts equal",
                            name.text,
                            moves.len(),
                            if moves.len() == 1 { "" } else { "s" },
                            if fixed == 1 { "" } else { "s" },
                            if axis.is_some() { 1 } else { 2 },
                        );
                        diags.push(Diagnostic::error(name.span, msg));
                    }
                    keeping.iter().for_each(|k| self.walk(k, &mut locals, diags));
                    for m in moves {
                        if self.param_named(&m.text).is_none() {
                            diags.push(Diagnostic::error(m.span, format!("`{}` is not a parameter", m.text)));
                        }
                    }
                }
                DeclKind::Readout { label, value } => {
                    self.walk(label, &mut locals, diags);
                    self.walk(value, &mut locals, diags);
                }
                DeclKind::Warn(branches) => {
                    for b in branches {
                        self.walk(&b.cond, &mut locals, diags);
                        self.walk(&b.message, &mut locals, diags);
                        if let Some(on) = &b.on
                            && !matches!(self.globals.get(&on.text), Some(Global::Elem(_) | Global::Wall(_)))
                        {
                            diags
                                .push(Diagnostic::error(on.span, format!("`{}` is not a wall or an element", on.text)));
                        }
                    }
                }
                DeclKind::Preset { values, .. } => {
                    for (n, e) in values {
                        self.walk(e, &mut locals, diags);
                        if self.param_named(&n.text).is_none() {
                            diags.push(Diagnostic::error(n.span, format!("`{}` is not a parameter", n.text)));
                        }
                    }
                }
                DeclKind::Version(_) | DeclKind::Enclosure { .. } | DeclKind::View { .. } | DeclKind::Group(_) => {}
            }
        }
    }

    /// Reports `n` if it cannot be connection `n` of element `el`.
    fn check_node(&self, el: &Element, n: &Name, diags: &mut Vec<Diagnostic>) {
        let ok = match n.text.as_str() {
            "air" => matches!(el.kind, ElemKind::Duct | ElemKind::Par | ElemKind::Branch | ElemKind::Driver),
            "open" => matches!(el.kind, ElemKind::Driver | ElemKind::Duct | ElemKind::Par),
            other => {
                self.broken.iter().any(|b| b == other)
                    || matches!(self.element_named(other), Some((_, e)) if matches!(e.kind, ElemKind::Node | ElemKind::Chamber))
            }
        };
        if ok {
            return;
        }
        let msg = match n.text.as_str() {
            "open" if el.kind == ElemKind::Line => "A line radiates at `open \"name\"`: give the name".to_owned(),
            "open" => {
                format!("A {} cannot connect to `open`: only drivers, ducts and lines radiate", el.kind.keyword())
            }
            "air" => format!("A {} cannot connect to `air`: connect it to a chamber or a node", el.kind.keyword()),
            other => match self.element_named(other) {
                Some((_, e)) => {
                    format!("`{other}` is a {}, not a node: connect to a chamber or a node", e.kind.keyword())
                }
                None => {
                    let mut known: Vec<&str> = vec!["open", "air"];
                    known.extend(
                        self.elements
                            .iter()
                            .map(|&i| self.element(i))
                            .filter(|e| matches!(e.kind, ElemKind::Node | ElemKind::Chamber))
                            .map(|e| e.name.text.as_str()),
                    );
                    format!("Unknown node `{other}`{}", suggest(other, known.into_iter()))
                }
            },
        };
        diags.push(Diagnostic::error(n.span, msg));
    }

    /// Reports names in `e` bound neither in `locals`, nor globally, nor as built-ins.
    fn walk(&self, e: &Expr, locals: &mut Vec<String>, diags: &mut Vec<Diagnostic>) {
        match &e.kind {
            ExprKind::Name(n) => {
                let known = locals.contains(n)
                    || self.globals.contains_key(n)
                    || self.broken.contains(n)
                    || INPUTS.contains(&n.as_str())
                    || FUNCTIONS.contains(&n.as_str());
                if !known {
                    let names = self
                        .globals
                        .keys()
                        .map(String::as_str)
                        .chain(INPUTS)
                        .chain(FUNCTIONS)
                        .chain(locals.iter().map(String::as_str));
                    diags.push(Diagnostic::error(e.span, format!("Unknown name `{n}`{}", suggest(n, names))));
                }
            }
            ExprKind::Num(..) | ExprKind::Bool(_) => {}
            ExprKind::Str(parts) => {
                for p in parts {
                    if let StrPart::Expr(x, _) = p {
                        self.walk(x, locals, diags);
                    }
                }
            }
            ExprKind::Comp { item, var, iter, cond } => {
                self.walk(iter, locals, diags);
                locals.push(var.clone());
                self.walk(item, locals, diags);
                if let Some(c) = cond {
                    self.walk(c, locals, diags);
                }
                locals.pop();
            }
            ExprKind::Field(base, ..) | ExprKind::Neg(base) | ExprKind::Not(base) => self.walk(base, locals, diags),
            ExprKind::Vec2(a, b)
            | ExprKind::Index(a, b)
            | ExprKind::Binary(_, a, b, _)
            | ExprKind::And(a, b)
            | ExprKind::Or(a, b)
            | ExprKind::Range(a, b) => {
                self.walk(a, locals, diags);
                self.walk(b, locals, diags);
            }
            ExprKind::If(a, b, c) => {
                for x in [a, b, c] {
                    self.walk(x, locals, diags);
                }
            }
            ExprKind::List(items) => items.iter().for_each(|x| self.walk(x, locals, diags)),
            ExprKind::Record(fields) => fields.iter().for_each(|(_, x)| self.walk(x, locals, diags)),
            ExprKind::Call(f, args) => {
                self.walk(f, locals, diags);
                args.iter().for_each(|a| self.walk(&a.value, locals, diags));
            }
            ExprKind::Compare(first, rest) => {
                self.walk(first, locals, diags);
                rest.iter().for_each(|(_, _, x)| self.walk(x, locals, diags));
            }
        }
    }
}

/// Records declaration `i` in `slot`, or reports it as a second `what`.
fn once(slot: &mut Option<usize>, i: usize, span: Span, what: &str, diags: &mut Vec<Diagnostic>) {
    if slot.is_some() {
        diags.push(Diagnostic::error(span, format!("A second `{what}`: a file has one")));
    } else {
        *slot = Some(i);
    }
}

/// Returns whether `e` names `name` directly.
fn mentions(e: &Expr, name: &str) -> bool {
    let mut found = false;
    visit(e, &mut |x| found |= matches!(&x.kind, ExprKind::Name(n) if n == name));
    found
}

/// Calls `f` on `e` and every expression inside it.
pub fn visit(e: &Expr, f: &mut impl FnMut(&Expr)) {
    f(e);
    match &e.kind {
        ExprKind::Num(..) | ExprKind::Bool(_) | ExprKind::Name(_) => {}
        ExprKind::Str(parts) => {
            for p in parts {
                if let StrPart::Expr(x, _) = p {
                    visit(x, f);
                }
            }
        }
        ExprKind::Comp { item, iter, cond, .. } => {
            visit(item, f);
            visit(iter, f);
            if let Some(c) = cond {
                visit(c, f);
            }
        }
        ExprKind::Field(b, ..) | ExprKind::Neg(b) | ExprKind::Not(b) => visit(b, f),
        ExprKind::Vec2(a, b)
        | ExprKind::Index(a, b)
        | ExprKind::Binary(_, a, b, _)
        | ExprKind::And(a, b)
        | ExprKind::Or(a, b)
        | ExprKind::Range(a, b) => {
            visit(a, f);
            visit(b, f);
        }
        ExprKind::If(a, b, c) => {
            visit(a, f);
            visit(b, f);
            visit(c, f);
        }
        ExprKind::List(items) => items.iter().for_each(|x| visit(x, f)),
        ExprKind::Record(fields) => fields.iter().for_each(|(_, x)| visit(x, f)),
        ExprKind::Call(c, args) => {
            visit(c, f);
            args.iter().for_each(|a| visit(&a.value, f));
        }
        ExprKind::Compare(first, rest) => {
            visit(first, f);
            rest.iter().for_each(|(_, _, x)| visit(x, f));
        }
    }
}

/// Returns ": did you mean `x`?" for the name in `names` closest to `name`, or "" if none is
/// close.
pub fn suggest<'a>(name: &str, names: impl Iterator<Item = &'a str>) -> String {
    let best = names.map(|n| (distance(name, n), n)).filter(|(d, n)| *d <= 2.max(n.len() / 4) && *d > 0).min();
    best.map_or_else(String::new, |(_, n)| format!(": did you mean `{n}`?"))
}

/// Returns the edit distance between `a` and `b`.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for j in 0..b.len() {
            let cur = row[j + 1];
            row[j + 1] = (prev + usize::from(ca != b[j])).min(row[j] + 1).min(cur + 1);
            prev = cur;
        }
    }
    row[b.len()]
}
