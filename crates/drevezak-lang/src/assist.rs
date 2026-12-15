//! Editor services on a source as it is typed: completions at the cursor, the signature of
//! the call around it, and the docs of the name under the pointer. Each call reads the whole
//! source again, so the editor keeps no state. Positions are byte offsets.

use drevezak_cabinets::{DriverSpec, Values};
use serde::Serialize;

use crate::ast::{DeclKind, ElemKind, ExprKind};
use crate::docs::{self, Word};
use crate::eval::Eval;
use crate::lexer::{self, Tok, Token};
use crate::parser;
use crate::program::{FUNCTIONS, Global, Program};
use crate::units::{self, Format, UNITS};
use crate::value::{Geom, Value};
use crate::{Span, builtins, program};

/// What a completion is, for its icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Keyword,
    Function,
    Param,
    Let,
    Element,
    Field,
    Unit,
    Argument,
    Constant,
}

/// One completion.
#[derive(Clone, Debug, Serialize)]
pub struct Item {
    pub label: String,
    pub kind: Kind,
    /// Shown beside the label: a value, a signature, an element's kind.
    pub detail: String,
    /// Shown beside the list for the selected item.
    pub doc: String,
    /// Ranks it above other matches: the words that fit best where the cursor is.
    pub boost: i32,
}

/// The completions at a position: they replace the source from `from` to the position.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Completions {
    pub from: usize,
    pub items: Vec<Item>,
}

/// The call around a position: its arguments as shown, and the one being typed.
#[derive(Clone, Debug, Serialize)]
pub struct Signature {
    pub name: String,
    pub args: Vec<String>,
    pub active: Option<usize>,
    pub doc: String,
    pub arg_doc: Option<String>,
}

/// The docs of what lies at a position: `title` is code (a signature, a declaration's first
/// line), `value` the current value, if it has one.
#[derive(Clone, Debug, Serialize)]
pub struct Hover {
    pub span: Span,
    pub title: String,
    pub doc: String,
    pub value: Option<String>,
}

/// Where a position is, as the services see it.
struct Site {
    /// Start of the word being typed; the position if there is none.
    from: usize,
    /// The tokens up to the word: from the declaration's start, or from the `{` of the string
    /// interpolation the position is in.
    before: Vec<Token>,
    /// The declaration's keyword; None in an interpolation.
    keyword: Option<String>,
    /// The word is at column 0: a declaration keyword.
    column0: bool,
    /// The word is the first thing on an indented line.
    line_first: bool,
}

fn is_word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

/// Returns `pos` moved back to a char boundary of `src`, within it.
fn boundary(src: &str, pos: usize) -> usize {
    let mut p = pos.min(src.len());
    while !src.is_char_boundary(p) {
        p -= 1;
    }
    p
}

/// Returns the line of `src` holding `pos`: its start, and its text up to `pos`.
fn line_before(src: &str, pos: usize) -> (usize, &str) {
    let start = src[..pos].rfind('\n').map_or(0, |i| i + 1);
    (start, &src[start..pos])
}

/// Returns where the code part of `text` (a line up to the position) leaves off: Ok(None)
/// in code, Ok(Some(i)) inside a string interpolation opened at byte `i`, Err in a comment
/// or the plain part of a string.
fn code_state(text: &str) -> Result<Option<usize>, ()> {
    let b = text.as_bytes();
    let (mut string, mut brace) = (false, None);
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'\\' if string => i += 1,
            b'"' if brace.is_none() => string = !string,
            b'{' if string => brace = Some(i),
            b'}' if string => brace = None,
            b'#' if !string => return Err(()),
            _ => {}
        }
        i += 1;
    }
    match (string, brace) {
        (false, _) => Ok(None),
        (true, Some(i)) => Ok(Some(i)),
        (true, None) => Err(()),
    }
}

/// Returns the declarations' tokens of `src`, each list from a column-0 line.
fn declarations(src: &str) -> Vec<Vec<Token>> {
    lexer::split(src, &mut Vec::new()).into_iter().map(|d| d.tokens).collect()
}

/// Returns the site at `pos`, or None where nothing completes: a comment, a string, a number.
fn site(src: &str, pos: usize) -> Option<Site> {
    let pos = boundary(src, pos);
    let mut from = pos;
    while from > 0 && is_word(src.as_bytes()[from - 1]) {
        from -= 1;
    }
    if src.as_bytes().get(from).is_some_and(u8::is_ascii_digit) && from < pos {
        return None;
    }
    let (start, line) = line_before(src, from);
    if line.is_empty() {
        return Some(Site { from, before: Vec::new(), keyword: None, column0: true, line_first: false });
    }
    if let Some(brace) = code_state(line).ok()? {
        let at = start + brace + 1;
        let before = lexer::tokens(&src[at..from], at, &mut Vec::new());
        return Some(Site { from, before, keyword: None, column0: false, line_first: false });
    }
    let decl = declarations(src).into_iter().rfind(|t| t[0].span.start <= from)?;
    let keyword = match &decl[0].tok {
        Tok::Ident(k) => Some(k.clone()),
        _ => None,
    };
    let before: Vec<Token> = decl.into_iter().filter(|t| t.span.end <= from).collect();
    let line_first = line.trim().is_empty();
    Some(Site { from, before, keyword, column0: false, line_first })
}

/// Returns the element kind declared by keyword `kw`.
fn elem_kind(kw: &str) -> Option<ElemKind> {
    use ElemKind::*;
    [Node, Chamber, Duct, Par, Branch, Radiator, Driver, Vent, Line].into_iter().find(|k| k.keyword() == kw)
}

/// Returns the bracket depth after `toks`.
fn depth(toks: &[Token]) -> i32 {
    toks.iter().fold(0, |d, t| match t.tok {
        Tok::Sym("(" | "[" | "{") => d + 1,
        Tok::Sym(")" | "]" | "}") => d - 1,
        _ => d,
    })
}

/// Returns the words that continue a declaration of keyword `kw` after an expression.
fn continuation(kw: &str) -> Vec<&'static Word> {
    if let Some(kind) = elem_kind(kw) {
        return docs::CLAUSES.iter().filter(|(k, _)| *k == kind.keyword()).map(|(_, w)| w).collect();
    }
    let words: &[&str] = match kw {
        "param" => &["in", "step"],
        "box" => &["panels"],
        "view" => &["plan", "front"],
        "text" => &["at", "anchor"],
        "handle" => &["at", "along", "moves", "keeping"],
        "warn" => &["on", "else"],
        _ => &[],
    };
    words.iter().filter_map(|w| docs::find(docs::WORDS, w)).collect()
}

fn word_item(w: &Word, kind: Kind, boost: i32) -> Item {
    Item { label: w.word.to_owned(), kind, detail: w.syntax.to_owned(), doc: w.doc.to_owned(), boost }
}

/// Returns `v` as text, if it reads as one: numbers, points, truth values, strings.
fn shown(ev: &Eval, v: &Value, unit: Option<&'static units::Unit>) -> Option<String> {
    match v {
        Value::Num(..) | Value::Vec2(..) | Value::Bool(_) | Value::Str(_) => {
            ev.show(v, Format { unit, ..Format::default() }, Span::at(0)).ok()
        }
        _ => None,
    }
}

/// Returns what `v` is, as text: its value, or its type.
fn about(ev: &Eval, v: &Value) -> String {
    shown(ev, v, None).unwrap_or_else(|| v.type_name())
}

/// Returns the first line of declaration `i`, shortened to fit a tooltip.
fn first_line(src: &str, prog: &Program, i: usize) -> String {
    let s = prog.decls[i].span;
    let text = src[s.start..s.end.min(src.len())].lines().next().unwrap_or_default().trim_end();
    match text.char_indices().nth(100) {
        Some((cut, _)) => format!("{}…", &text[..cut]),
        None => text.to_owned(),
    }
}

/// Returns the value of global `i` as text, with a parameter in its own unit.
fn global_value(ev: &Eval, g: Global) -> Option<String> {
    match g {
        Global::Param(i) => {
            let unit = ev.param_unit(i).ok().flatten();
            shown(ev, &ev.param(i).ok()?, unit)
        }
        Global::Let(i) => {
            let DeclKind::Let { name, .. } = &ev.prog.decls[i].kind else { return None };
            let v =
                ev.expr(&crate::ast::Expr { kind: ExprKind::Name(name.text.clone()), span: name.span }, None).ok()?;
            Some(about(ev, &v))
        }
        _ => None,
    }
}

/// The fields an element's hover sums it up with.
fn summary_fields(kind: ElemKind) -> &'static [&'static str] {
    match kind {
        ElemKind::Chamber => &["volume"],
        ElemKind::Duct => &["area", "length"],
        ElemKind::Par => &["area_from", "area_to", "length"],
        ElemKind::Radiator => &["area", "count"],
        ElemKind::Driver => &["count", "displacement"],
        ElemKind::Vent => &["tuning", "area", "length"],
        ElemKind::Line => &["tuning", "length"],
        ElemKind::Node | ElemKind::Branch => &[],
    }
}

/// Returns element `i`'s key fields as text: "volume 118 L · tuning 41.5 Hz".
fn element_summary(ev: &Eval, i: usize) -> Option<String> {
    let kind = ev.prog.element(i).kind;
    let parts: Vec<String> = summary_fields(kind)
        .iter()
        .filter_map(|f| Some(format!("{f} {}", about(ev, &ev.elem_field(i, f, Span::at(0)).ok()?))))
        .collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// Returns the items for the global names, the built-ins and the inputs.
fn names(ev: &Eval) -> Vec<Item> {
    let prog = ev.prog;
    let mut out = Vec::new();
    let mut globals: Vec<(&String, &Global)> = prog.globals.iter().collect();
    globals.sort_by_key(|(n, _)| n.as_str());
    for (name, &g) in globals {
        let (kind, detail) = match g {
            Global::Param(i) => {
                let DeclKind::Param { label, .. } = &prog.decls[i].kind else { continue };
                (Kind::Param, format!("{label} · {}", global_value(ev, g).unwrap_or_default()))
            }
            Global::Let(_) => (Kind::Let, global_value(ev, g).unwrap_or_default()),
            Global::Fn(i) => {
                let DeclKind::Fn { params, .. } = &prog.decls[i].kind else { continue };
                (Kind::Function, format!("fn {name}({})", params.join(", ")))
            }
            Global::Elem(i) => (Kind::Element, prog.element(i).kind.keyword().to_owned()),
            Global::Wall(_) => (Kind::Element, "wall".to_owned()),
        };
        let i = match g {
            Global::Param(i) | Global::Let(i) | Global::Fn(i) | Global::Elem(i) | Global::Wall(i) => i,
        };
        out.push(Item { label: name.clone(), kind, detail, doc: prog.decls[i].doc.clone(), boost: 1 });
    }
    for name in FUNCTIONS {
        let all: Vec<&docs::Function> = docs::functions(name).collect();
        let detail = all.iter().map(|f| f.signature()).collect::<Vec<_>>().join(" · ");
        let doc = all.iter().map(|f| f.doc).collect::<Vec<_>>().join("\n\n");
        out.push(Item { label: name.to_owned(), kind: Kind::Function, detail, doc, boost: 0 });
    }
    for w in docs::INPUTS {
        let detail = match w.word {
            "driver" => ev.driver.name.clone(),
            "air" => String::new(),
            n => global_input(ev, n).unwrap_or_default(),
        };
        out.push(Item { label: w.word.to_owned(), kind: Kind::Constant, detail, doc: w.doc.to_owned(), boost: 0 });
    }
    for w in ["if", "else", "for", "in", "and", "or", "not", "true", "false"] {
        if let Some(d) = docs::find(docs::WORDS, w) {
            out.push(word_item(d, Kind::Keyword, -1));
        }
    }
    out
}

/// Returns input `name` (pi, extrusion) as text.
fn global_input(ev: &Eval, name: &str) -> Option<String> {
    let v = ev.expr(&crate::ast::Expr { kind: ExprKind::Name(name.to_owned()), span: Span::at(0) }, None).ok()?;
    Some(about(ev, &v))
}

/// Returns the index of the token that starts the postfix chain ending `toks` (`a.b(c)[0]`),
/// if it ends with one.
fn chain_start(toks: &[Token]) -> Option<usize> {
    let mut i = toks.len();
    loop {
        let t = toks.get(i.checked_sub(1)?)?;
        i = match t.tok {
            Tok::Sym(")" | "]") => {
                let mut d = 0;
                let mut j = i;
                loop {
                    j = j.checked_sub(1)?;
                    match toks[j].tok {
                        Tok::Sym(")" | "]") => d += 1,
                        Tok::Sym("(" | "[") => {
                            d -= 1;
                            if d == 0 {
                                break j;
                            }
                        }
                        _ => {}
                    }
                }
            }
            Tok::Ident(_) | Tok::Num(_) | Tok::Str(_) => i - 1,
            _ => return None,
        };
        let opens = matches!(toks[i].tok, Tok::Sym("(" | "["));
        match i.checked_sub(1).map(|p| &toks[p].tok) {
            Some(Tok::Sym(".")) => i -= 1,
            Some(Tok::Ident(_) | Tok::Sym(")" | "]")) if opens => {}
            _ => return Some(i),
        }
    }
}

/// What the expression in `toks` (before a `.`) is: an element, or a value.
enum Base {
    Element(usize),
    Value(Value, Option<String>),
}

fn base(ev: &Eval, toks: &[Token]) -> Option<Base> {
    let start = chain_start(toks)?;
    let e = parser::parse_expr(&toks[start..])?;
    if let ExprKind::Name(n) = &e.kind {
        if let Some(Global::Elem(i)) = ev.prog.globals.get(n) {
            return Some(Base::Element(*i));
        }
        return Some(Base::Value(ev.expr(&e, None).ok()?, Some(n.clone())));
    }
    Some(Base::Value(ev.expr(&e, None).ok()?, None))
}

/// Returns the fields of value `v`.
fn value_fields(v: &Value) -> Vec<String> {
    let list: &[&str] = match v {
        Value::Vec2(..) => &["x", "y", "length"],
        Value::Record(fields) => return fields.iter().map(|(k, _)| k.clone()).collect(),
        Value::Shape(g) => match **g {
            Geom::Rect(_) | Geom::Vent(_) => &["area", "points", "x0", "y0", "x1", "y1", "width", "height", "centre"],
            Geom::Poly(_) => &["area", "points"],
            Geom::Multi(_) => &["area", "length", "points"],
            Geom::Path(_) => &["length", "points", "start", "end", "at"],
            Geom::Segment(..) => &["length", "points", "start", "end", "dir", "normal", "at"],
        },
        _ => &[],
    };
    list.iter().map(|s| (*s).to_owned()).collect()
}

/// Returns the doc of field `f` of a value named `name` (driver, air), if any.
fn value_field_doc(name: Option<&str>, f: &str) -> &'static str {
    let list = match name {
        Some("driver") => docs::DRIVER_FIELDS,
        Some("air") => docs::AIR_FIELDS,
        _ => docs::VALUE_FIELDS,
    };
    docs::lookup(list, f).unwrap_or_default()
}

fn field_items(ev: &Eval, toks: &[Token]) -> Vec<Item> {
    match base(ev, toks) {
        Some(Base::Element(i)) => {
            let kind = ev.prog.element(i).kind;
            kind.fields()
                .iter()
                .map(|f| Item {
                    label: (*f).to_owned(),
                    kind: Kind::Field,
                    detail: ev.elem_field(i, f, Span::at(0)).map(|v| about(ev, &v)).unwrap_or_default(),
                    doc: docs::element_field(kind, f).unwrap_or_default().to_owned(),
                    boost: 0,
                })
                .collect()
        }
        Some(Base::Value(v, name)) => value_fields(&v)
            .into_iter()
            .map(|f| {
                let detail = if f == "at" {
                    "at(t)".to_owned()
                } else {
                    builtins::field(ev, &v, &f, Span::at(0)).map(|x| about(ev, &x)).unwrap_or_default()
                };
                let doc = value_field_doc(name.as_deref(), &f).to_owned();
                Item { kind: if f == "at" { Kind::Function } else { Kind::Field }, label: f, detail, doc, boost: 0 }
            })
            .collect(),
        None => Vec::new(),
    }
}

fn unit_items(boost: i32) -> Vec<Item> {
    UNITS
        .iter()
        .map(|u| Item {
            label: u.name.to_owned(),
            kind: Kind::Unit,
            detail: u.dim.name(),
            doc: docs::lookup(docs::UNIT_NAMES, u.name).unwrap_or_default().to_owned(),
            boost,
        })
        .collect()
}

/// Returns the node names an element can connect to: nodes and chambers.
fn node_items(ev: &Eval, extra: &[&str]) -> Vec<Item> {
    let prog = ev.prog;
    let mut out: Vec<Item> = prog
        .elements
        .iter()
        .map(|&i| prog.element(i))
        .filter(|e| matches!(e.kind, ElemKind::Node | ElemKind::Chamber))
        .map(|e| Item {
            label: e.name.text.clone(),
            kind: Kind::Element,
            detail: e.kind.keyword().to_owned(),
            doc: String::new(),
            boost: 2,
        })
        .collect();
    for w in extra {
        if let Some(d) = docs::find(docs::WORDS, w) {
            out.push(word_item(d, Kind::Keyword, 1));
        }
    }
    out
}

/// Returns the innermost call the end of `toks` is in: the callee's token index and the
/// index of its `(`.
fn open_call(toks: &[Token]) -> Option<(usize, usize)> {
    let mut d = 0;
    for j in (0..toks.len()).rev() {
        match toks[j].tok {
            Tok::Sym(")" | "]" | "}") => d += 1,
            Tok::Sym("(" | "[" | "{") if d > 0 => d -= 1,
            Tok::Sym("(") if j > 0 && matches!(toks[j - 1].tok, Tok::Ident(_)) => return Some((j - 1, j)),
            Tok::Sym("(" | "[" | "{") => {}
            _ => {}
        }
    }
    None
}

/// Returns the arguments of the call opened at `open` up to the end of `toks`: the index of
/// the one being typed, the name it is given by (`per=`), and the names already given.
fn call_args(toks: &[Token], open: usize) -> (usize, Option<String>, Vec<String>) {
    let mut index = 0;
    let mut start = open + 1;
    let mut named = Vec::new();
    let mut d = 0;
    for (j, t) in toks.iter().enumerate().skip(open + 1) {
        match t.tok {
            Tok::Sym("(" | "[" | "{") => d += 1,
            Tok::Sym(")" | "]" | "}") => d -= 1,
            Tok::Sym(",") if d == 0 => {
                index += 1;
                start = j + 1;
            }
            Tok::Sym("=") if d == 0 && j > 0 => {
                if let Tok::Ident(n) = &toks[j - 1].tok {
                    named.push(n.clone());
                }
            }
            _ => {}
        }
    }
    let current = match toks.get(start..start + 2) {
        Some([Token { tok: Tok::Ident(n), .. }, Token { tok: Tok::Sym("="), .. }]) => Some(n.clone()),
        _ => None,
    };
    (index, current, named)
}

/// Returns the built-in function the callee `name` names, given the declaration it is in.
fn function(name: &str, keyword: Option<&str>) -> Option<&'static docs::Function> {
    let mut all = docs::functions(name);
    let first = all.next()?;
    Some(if keyword == Some("vent") { all.next().unwrap_or(first) } else { first })
}

/// Returns the completions at `pos` in `src`, with parameter `values` and the project's
/// `driver` giving the values shown beside them.
pub fn complete(src: &str, pos: usize, values: &Values, driver: &DriverSpec) -> Completions {
    let Some(site) = site(src, pos) else { return Completions { from: pos, items: Vec::new() } };
    let mut diags = Vec::new();
    let prog = program(src, &mut diags);
    let ev = Eval::new(&prog, values, driver);
    let from = site.from;
    let done = |items| Completions { from, items };
    if site.column0 {
        return done(docs::DECLARATIONS.iter().map(|w| word_item(w, Kind::Keyword, 0)).collect());
    }
    let b = &site.before;
    let kw = site.keyword.as_deref().unwrap_or_default();
    let top = depth(b) == 0 && site.keyword.is_some();
    let mut items = Vec::new();
    let continuing = |boost| continuation(kw).into_iter().map(move |w| word_item(w, Kind::Keyword, boost));

    match b.last().map(|t| &t.tok) {
        Some(Tok::Sym(".")) => return done(field_items(&ev, &b[..b.len() - 1])),
        Some(Tok::Sym(":")) if site.keyword.is_none() => return done(unit_items(0)),
        Some(Tok::Num(_)) => {
            items.extend(unit_items(2));
            if top {
                items.extend(continuing(1));
            }
            return done(items);
        }
        Some(Tok::Ident(w)) if kw == "view" && w == "front" => {
            let directions = ["right", "left", "up", "down", "out"].iter().filter_map(|w| docs::find(docs::WORDS, w));
            return done(directions.map(|d| word_item(d, Kind::Keyword, 1)).collect());
        }
        Some(Tok::Ident(w)) if top && matches!(w.as_str(), "from" | "to" | "front" | "rear" | "at") => {
            let node = match (kw, w.as_str()) {
                ("duct" | "par", "from" | "to") => Some(&["air", "open"][..]),
                ("branch", "from" | "to") => Some(&["air"][..]),
                ("vent", "from") => Some(&[][..]),
                ("driver", "front") => Some(&["open", "air"][..]),
                ("driver", "rear") => Some(&["air"][..]),
                ("radiator", "at") => Some(&[][..]),
                _ => None,
            };
            if let Some(extra) = node {
                return done(node_items(&ev, extra));
            }
        }
        Some(Tok::Ident(w)) if kw == "warn" && w == "on" => {
            let mut out = node_items(&ev, &[]);
            for (name, g) in &prog.globals {
                if matches!(g, Global::Elem(_) | Global::Wall(_)) && !out.iter().any(|x| &x.label == name) {
                    let detail = match g {
                        Global::Elem(i) => prog.element(*i).kind.keyword().to_owned(),
                        _ => "wall".to_owned(),
                    };
                    out.push(Item { label: name.clone(), kind: Kind::Element, detail, doc: String::new(), boost: 2 });
                }
            }
            return done(out);
        }
        Some(Tok::Sym("->")) if kw == "line" => items.extend(node_items(&ev, &["closed", "open"])),
        Some(Tok::Sym("=")) if kw == "line" && b.len() == 3 => return done(node_items(&ev, &["closed"])),
        _ => {}
    }

    // parameter names: what a handle moves, what a preset sets
    let last = b.last().map(|t| &t.tok);
    let is = |t: &Token, w: &str| matches!(&t.tok, Tok::Ident(x) if x == w);
    let after_comma = matches!(last, Some(Tok::Sym(",")));
    let in_moves = kw == "handle"
        && b.iter()
            .position(|t| is(t, "moves"))
            .is_some_and(|m| !b[m..].iter().any(|t| is(t, "keeping")) && (m == b.len() - 1 || after_comma));
    let in_preset = kw == "preset" && top && (b.len() == 2 && matches!(b[1].tok, Tok::Str(_)) || after_comma);
    if in_moves || in_preset {
        let mut out: Vec<Item> = names(&ev).into_iter().filter(|i| i.kind == Kind::Param).collect();
        out.iter_mut().for_each(|i| i.boost = 2);
        return done(out);
    }

    // named arguments of the call the cursor is in, at an argument's start
    if matches!(b.last().map(|t| &t.tok), Some(Tok::Sym("(" | ",")))
        && let Some((callee, open)) = open_call(b)
        && let Tok::Ident(f) = &b[callee].tok
        && let Some(func) = function(f, site.keyword.as_deref())
    {
        let (_, _, given) = call_args(b, open);
        for a in func.args.iter().filter(|a| !given.iter().any(|g| g == a.name)) {
            items.push(Item {
                label: format!("{}=", a.name),
                kind: Kind::Argument,
                detail: if a.optional { "optional".to_owned() } else { String::new() },
                doc: a.doc.to_owned(),
                boost: 3,
            });
        }
    }
    if kw == "line" && matches!(b.last().map(|t| &t.tok), Some(Tok::Sym("->"))) {
        for f in ["duct", "par", "channel"] {
            if let Some(func) = function(f, None) {
                items.push(Item {
                    label: f.to_owned(),
                    kind: Kind::Function,
                    detail: func.signature(),
                    doc: func.doc.to_owned(),
                    boost: 3,
                });
            }
        }
    }
    items.extend(names(&ev));
    if top && !(kw == "line" && b.len() <= 3) {
        items.extend(continuing(if site.line_first { 3 } else { 1 }));
    }
    done(items)
}

/// Returns the signature of the call around `pos` in `src`, if the cursor is in one.
pub fn signature(src: &str, pos: usize) -> Option<Signature> {
    let site = site(src, pos)?;
    let b = &site.before;
    let (callee, open) = open_call(b)?;
    let Tok::Ident(name) = &b[callee].tok else { return None };
    let (index, named, _) = call_args(b, open);
    let method = callee > 0 && b[callee - 1].tok == Tok::Sym(".");
    if method {
        if name != "at" {
            return None;
        }
        return Some(Signature {
            name: "at".to_owned(),
            args: vec!["t".to_owned()],
            active: Some(0),
            doc: "The point a fraction `t` along the segment or path: 0 its start, 1 its end.".to_owned(),
            arg_doc: Some("A fraction, 0 to 1: write `50 %` or `0.5`.".to_owned()),
        });
    }
    if let Some(f) = function(name, site.keyword.as_deref()) {
        let args = f.shown_args();
        let active = match &named {
            Some(n) => f.args.iter().position(|a| a.name == n),
            None if f.variadic => Some(index.min(args.len() - 1)),
            None => (index < f.args.len()).then_some(index),
        };
        let arg_doc = active.and_then(|k| f.args.get(k)).map(|a| a.doc.to_owned());
        return Some(Signature { name: name.clone(), args, active, doc: f.doc.to_owned(), arg_doc });
    }
    let mut diags = Vec::new();
    let prog = program(src, &mut diags);
    let Some(&Global::Fn(i)) = prog.globals.get(name) else { return None };
    let DeclKind::Fn { params, .. } = &prog.decls[i].kind else { return None };
    Some(Signature {
        name: name.clone(),
        args: params.clone(),
        active: (index < params.len()).then_some(index),
        doc: prog.decls[i].doc.clone(),
        arg_doc: None,
    })
}

/// Returns the tokens around `pos` (a declaration's, or a string interpolation's) and the
/// index of the one at `pos`, with the declaration's keyword.
fn token_at(src: &str, pos: usize) -> Option<(Vec<Token>, usize, Option<String>)> {
    let decl = declarations(src).into_iter().rfind(|t| t[0].span.start <= pos)?;
    let j = decl.iter().position(|t| t.span.start <= pos && pos < t.span.end)?;
    let keyword = match &decl[0].tok {
        Tok::Ident(k) => Some(k.clone()),
        _ => None,
    };
    if !matches!(decl[j].tok, Tok::Str(_)) {
        return Some((decl, j, keyword));
    }
    // a string: the `{…}` holding pos
    let s = decl[j].span;
    let raw = &src[s.start..s.end];
    let rel = pos - s.start;
    let open = raw[..rel].rfind('{')?;
    if raw[open..rel].contains('}') {
        return None;
    }
    let close = raw[rel..].find(['}', ':']).map_or(raw.len(), |k| rel + k);
    let at = s.start + open + 1;
    let toks = lexer::tokens(&src[at..s.start + close], at, &mut Vec::new());
    let j = toks.iter().position(|t| t.span.start <= pos && pos < t.span.end)?;
    Some((toks, j, None))
}

/// Returns the docs of what lies at `pos` in `src`: a keyword, a built-in, a name, a field
/// or a unit. Values come from `values` and `driver`.
pub fn hover(src: &str, pos: usize, values: &Values, driver: &DriverSpec) -> Option<Hover> {
    let pos = boundary(src, pos);
    let (toks, j, keyword) = token_at(src, pos)?;
    let t = &toks[j];
    let Tok::Ident(name) = &t.tok else { return None };
    let span = t.span;
    let doc = |title: &str, doc: &str, value: Option<String>| {
        Some(Hover { span, title: title.to_owned(), doc: doc.to_owned(), value })
    };
    let word = |w: &Word| doc(w.syntax, w.doc, None);
    let kw = keyword.as_deref();
    if j == 0 && kw.is_some() {
        return docs::find(docs::DECLARATIONS, name).and_then(word);
    }
    let prev = j.checked_sub(1).map(|p| &toks[p].tok);
    let next = toks.get(j + 1).map(|t| &t.tok);

    if let Some(Tok::Num(_)) = prev
        && let Some(u) = units::find(name)
    {
        return doc(u.name, docs::lookup(docs::UNIT_NAMES, name).unwrap_or_default(), None);
    }

    let mut diags = Vec::new();
    let prog = program(src, &mut diags);
    let ev = Eval::new(&prog, values, driver);

    if let Some(Tok::Sym(".")) = prev {
        return match base(&ev, &toks[..j - 1])? {
            Base::Element(i) => {
                let kind = prog.element(i).kind;
                let value = ev.elem_field(i, name, Span::at(0)).ok().map(|v| about(&ev, &v));
                let title = format!("{}.{name}", prog.element(i).name.text);
                doc(&title, docs::element_field(kind, name)?, value)
            }
            Base::Value(v, base_name) => {
                let value = builtins::field(&ev, &v, name, Span::at(0)).ok().map(|x| about(&ev, &x));
                let title = format!("{}.{name}", base_name.as_deref().unwrap_or(""));
                doc(&title, value_field_doc(base_name.as_deref(), name), value)
            }
        };
    }
    if next == Some(&Tok::Sym("(")) || !prog.globals.contains_key(name) {
        let all: Vec<&docs::Function> = docs::functions(name).collect();
        let clause = kw.and_then(elem_kind).and_then(|k| docs::clause(k, name));
        if !all.is_empty() && (next == Some(&Tok::Sym("(")) || clause.is_none()) {
            let title = all.iter().map(|f| f.signature()).collect::<Vec<_>>().join("\n");
            let body = all.iter().map(|f| f.doc).collect::<Vec<_>>().join("\n\n");
            return doc(&title, &body, None);
        }
        if let Some(w) = clause {
            return word(w);
        }
    }
    if let Some(&g) = prog.globals.get(name) {
        let i = match g {
            Global::Param(i) | Global::Let(i) | Global::Fn(i) | Global::Elem(i) | Global::Wall(i) => i,
        };
        let value = match g {
            Global::Elem(e) => element_summary(&ev, e),
            _ => global_value(&ev, g),
        };
        return doc(&first_line(src, &prog, i), &prog.decls[i].doc, value);
    }
    if let Some(w) = docs::find(docs::INPUTS, name) {
        let value = match name.as_str() {
            "driver" => Some(driver.name.clone()),
            "air" => None,
            n => global_input(&ev, n),
        };
        return doc(w.syntax, w.doc, value);
    }
    docs::find(docs::WORDS, name).and_then(word)
}

/// Returns the names the language knows that have no docs: keywords, functions, clauses,
/// fields, units, inputs.
#[cfg(test)]
pub(crate) fn undocumented() -> Vec<String> {
    let mut out = Vec::new();
    for k in parser::KEYWORDS {
        if docs::find(docs::DECLARATIONS, k).is_none() {
            out.push(format!("declaration {k}"));
        }
    }
    for f in FUNCTIONS {
        if docs::functions(f).next().is_none() {
            out.push(format!("function {f}"));
        }
    }
    use ElemKind::*;
    for kind in [Node, Chamber, Duct, Par, Branch, Radiator, Driver, Vent, Line] {
        for c in kind.clauses() {
            if docs::clause(kind, c).is_none() {
                out.push(format!("{} clause {c}", kind.keyword()));
            }
        }
        for f in kind.fields() {
            if docs::element_field(kind, f).is_none() {
                out.push(format!("{} field {f}", kind.keyword()));
            }
        }
    }
    for u in &UNITS {
        if docs::lookup(docs::UNIT_NAMES, u.name).is_none() {
            out.push(format!("unit {}", u.name));
        }
    }
    for i in crate::program::INPUTS {
        if docs::find(docs::INPUTS, i).is_none() {
            out.push(format!("input {i}"));
        }
    }
    out
}
