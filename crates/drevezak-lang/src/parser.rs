//! Parses declarations from the lexer's tokens. Each declaration is parsed on its own: an
//! error drops that declaration only, with a diagnostic, and the others still evaluate.

use drevezak_cabinets::Front;

use crate::ast::{
    Arg, Axis, BinOp, CmpOp, Decl, DeclKind, ElemKind, Element, End, Expr, ExprKind, LinePath, Name, StrPart,
    WarnBranch,
};
use crate::lexer::{self, RawDecl, Tok, Token};
use crate::units::{self, Format};
use crate::{Diagnostic, Span};

/// Words that cannot name anything.
const RESERVED: [&str; 9] = ["if", "else", "for", "in", "and", "or", "not", "true", "false"];

/// The declaration keywords, for messages.
pub const KEYWORDS: [&str; 27] = [
    "drevezak",
    "enclosure",
    "view",
    "group",
    "param",
    "let",
    "fn",
    "extrude",
    "box",
    "panel",
    "panels",
    "wall",
    "text",
    "bounds",
    "node",
    "chamber",
    "duct",
    "par",
    "branch",
    "radiator",
    "driver",
    "vent",
    "line",
    "handle",
    "readout",
    "warn",
    "preset",
];

/// The directions a view's `front` takes, for messages.
const FRONT_WANTED: &str =
    "where the front is: right, left, up (seen from above), down (seen from above) or out (towards you)";

/// Keywords whose second word names what they declare.
const NAMING: [&str; 13] =
    ["param", "let", "fn", "wall", "node", "chamber", "duct", "par", "branch", "radiator", "driver", "vent", "line"];

/// Parses `src` into declarations; problems go to `diags`. Also returns the names of the
/// declarations that did not parse, so their uses are not reported as unknown.
pub fn parse(src: &str, diags: &mut Vec<Diagnostic>) -> (Vec<Decl>, Vec<String>) {
    let mut decls = Vec::new();
    let mut broken = Vec::new();
    for RawDecl { doc, tokens } in lexer::split(src, diags) {
        let span = tokens[0].span.join(tokens[tokens.len() - 1].span);
        let mut p = Parser { toks: &tokens, pos: 0, diags };
        match p.decl() {
            Ok(kind) => decls.push(Decl { doc, span, kind }),
            Err(Reported) => {
                if let [Token { tok: Tok::Ident(kw), .. }, Token { tok: Tok::Ident(name), .. }, ..] = tokens.as_slice()
                    && NAMING.contains(&kw.as_str())
                {
                    broken.push(name.clone());
                }
            }
        }
    }
    (decls, broken)
}

/// Parses `tokens` as one expression: the editor's view of what precedes a `.`. None if they
/// are not exactly one expression.
pub fn parse_expr(tokens: &[Token]) -> Option<Expr> {
    let mut diags = Vec::new();
    let mut p = Parser { toks: tokens, pos: 0, diags: &mut diags };
    let e = p.expr().ok()?;
    p.at_end().then_some(e)
}

/// An error, already reported.
struct Reported;
type PR<T> = Result<T, Reported>;

struct Parser<'a> {
    toks: &'a [Token],
    pos: usize,
    diags: &'a mut Vec<Diagnostic>,
}

fn describe(t: &Tok) -> String {
    match t {
        Tok::Ident(s) => format!("`{s}`"),
        Tok::Num(n) => format!("`{n}`"),
        Tok::Str(_) => "a string".to_owned(),
        Tok::Sym(s) => format!("`{s}`"),
    }
}

/// Decodes the escapes of a string with no interpolation (labels, names).
fn plain(raw: &str) -> String {
    let mut out = String::new();
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some(e) => out.push(e),
            None => out.push('\\'),
        }
    }
    out
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos).map(|t| &t.tok)
    }

    fn peek_at(&self, n: usize) -> Option<&Tok> {
        self.toks.get(self.pos + n).map(|t| &t.tok)
    }

    /// The current token's span, or an empty span after the last token.
    fn span(&self) -> Span {
        self.toks.get(self.pos).map_or_else(|| Span::at(self.toks.last().map_or(0, |t| t.span.end)), |t| t.span)
    }

    fn prev_span(&self) -> Span {
        self.toks[self.pos.saturating_sub(1)].span
    }

    fn at_end(&self) -> bool {
        self.pos >= self.toks.len()
    }

    fn is_word(&self, w: &str) -> bool {
        matches!(self.peek(), Some(Tok::Ident(s)) if s == w)
    }

    fn is_sym(&self, s: &str) -> bool {
        matches!(self.peek(), Some(Tok::Sym(x)) if *x == s)
    }

    fn eat_word(&mut self, w: &str) -> bool {
        let yes = self.is_word(w);
        self.pos += usize::from(yes);
        yes
    }

    fn eat_sym(&mut self, s: &str) -> bool {
        let yes = self.is_sym(s);
        self.pos += usize::from(yes);
        yes
    }

    fn err<T>(&mut self, span: Span, msg: impl Into<String>) -> PR<T> {
        self.diags.push(Diagnostic::error(span, msg));
        Err(Reported)
    }

    /// Reports the current token as unexpected, saying what was `wanted`.
    fn unexpected<T>(&mut self, wanted: &str) -> PR<T> {
        let found = self.peek().map_or_else(|| "the end of the declaration".to_owned(), describe);
        let span = self.span();
        self.err(span, format!("Expected {wanted}, found {found}"))
    }

    fn expect_sym(&mut self, s: &str) -> PR<Span> {
        if self.eat_sym(s) { Ok(self.prev_span()) } else { self.unexpected(&format!("`{s}`")) }
    }

    fn expect_word(&mut self, w: &str) -> PR<Span> {
        if self.eat_word(w) { Ok(self.prev_span()) } else { self.unexpected(&format!("`{w}`")) }
    }

    fn name(&mut self) -> PR<Name> {
        match self.peek() {
            Some(Tok::Ident(s)) if !RESERVED.contains(&s.as_str()) && s != "%" => {
                let text = s.clone();
                self.pos += 1;
                Ok(Name { text, span: self.prev_span() })
            }
            _ => self.unexpected("a name"),
        }
    }

    /// Parses where a view puts the cabinet's front: right, left, up, down or out.
    fn front(&mut self) -> PR<Front> {
        let front = match self.peek() {
            Some(Tok::Ident(w)) => match w.as_str() {
                "right" => Front::Right,
                "left" => Front::Left,
                "up" => Front::Up,
                "down" => Front::Down,
                "out" => Front::Out,
                _ => return self.unexpected(FRONT_WANTED),
            },
            _ => return self.unexpected(FRONT_WANTED),
        };
        self.pos += 1;
        Ok(front)
    }

    fn string(&mut self) -> PR<String> {
        match self.peek() {
            Some(Tok::Str(s)) => {
                let s = plain(s);
                self.pos += 1;
                Ok(s)
            }
            _ => self.unexpected("a string in quotes"),
        }
    }

    /// Fails if tokens are left over.
    fn done(&mut self) -> PR<()> {
        match self.peek() {
            None => Ok(()),
            Some(Tok::Ident(w)) if KEYWORDS.contains(&w.as_str()) => {
                let (w, span) = (w.clone(), self.span());
                self.err(span, format!("`{w}` starts a declaration: write it at column 0"))
            }
            Some(_) => self.unexpected("the end of the declaration"),
        }
    }

    fn decl(&mut self) -> PR<DeclKind> {
        let Some(Tok::Ident(kw)) = self.peek().cloned() else {
            return self.unexpected("a declaration keyword (param, let, chamber, …)");
        };
        let kw_span = self.span();
        self.pos += 1;
        let kind = match kw.as_str() {
            "drevezak" => match self.peek() {
                Some(Tok::Num(v)) => {
                    let v = *v;
                    self.pos += 1;
                    DeclKind::Version(v)
                }
                _ => return self.unexpected("the language version, 1"),
            },
            "enclosure" => DeclKind::Enclosure { id: self.name()?, name: self.string()? },
            "view" => {
                let caption = self.string()?;
                let plan = self.eat_word("plan");
                let front = if self.eat_word("front") { self.front()? } else { Front::Right };
                DeclKind::View { caption, plan, front }
            }
            "group" => DeclKind::Group(self.string()?),
            "param" => {
                let name = self.name()?;
                let label = self.string()?;
                self.expect_sym("=")?;
                let default = self.expr()?;
                self.expect_word("in")?;
                let range = self.expr()?;
                let ExprKind::Range(lo, hi) = range.kind else {
                    return self.err(range.span, "Expected a range: LOW..HIGH");
                };
                let step = if self.eat_word("step") { Some(self.expr()?) } else { None };
                DeclKind::Param { name, label, default, lo: *lo, hi: *hi, step }
            }
            "let" => {
                let name = self.name()?;
                self.expect_sym("=")?;
                DeclKind::Let { name, value: self.expr()? }
            }
            "fn" => {
                let name = self.name()?;
                self.expect_sym("(")?;
                let mut params = Vec::new();
                while !self.eat_sym(")") {
                    params.push(self.name()?.text);
                    if !self.is_sym(")") {
                        self.expect_sym(",")?;
                    }
                }
                self.expect_sym("=")?;
                DeclKind::Fn { name, params, body: self.expr()? }
            }
            "extrude" => DeclKind::Extrude(self.expr()?),
            "box" => {
                let shape = self.expr()?;
                self.expect_word("panels")?;
                DeclKind::Box { shape, panels: self.expr()? }
            }
            "panel" => DeclKind::Panel(self.expr()?),
            "panels" => DeclKind::Panels(self.expr()?),
            "wall" => {
                let named =
                    matches!(self.peek(), Some(Tok::Ident(_))) && matches!(self.peek_at(1), Some(Tok::Sym("=")));
                let name = if named {
                    let n = self.name()?;
                    self.expect_sym("=")?;
                    Some(n)
                } else {
                    None
                };
                DeclKind::Wall { name, shape: self.expr()? }
            }
            "text" => {
                let text = self.expr()?;
                self.expect_word("at")?;
                let at = self.expr()?;
                let anchor = if self.eat_word("anchor") { Some(self.expr()?) } else { None };
                DeclKind::Text { text, at, anchor }
            }
            "bounds" => DeclKind::Bounds(self.expr()?),
            "node" => DeclKind::Element(self.element(ElemKind::Node)?),
            "chamber" => DeclKind::Element(self.element(ElemKind::Chamber)?),
            "duct" => DeclKind::Element(self.element(ElemKind::Duct)?),
            "par" => DeclKind::Element(self.element(ElemKind::Par)?),
            "line" => DeclKind::Element(self.element(ElemKind::Line)?),
            "branch" => DeclKind::Element(self.element(ElemKind::Branch)?),
            "radiator" => DeclKind::Element(self.element(ElemKind::Radiator)?),
            "driver" => DeclKind::Element(self.element(ElemKind::Driver)?),
            "vent" => DeclKind::Element(self.element(ElemKind::Vent)?),
            "handle" => {
                let name = self.name()?;
                self.expect_word("at")?;
                let at = self.expr()?;
                let axis = if self.eat_word("along") {
                    match self.peek() {
                        Some(Tok::Ident(a)) if a == "x" || a == "y" => {
                            let axis = if a == "x" { Axis::X } else { Axis::Y };
                            self.pos += 1;
                            Some(axis)
                        }
                        _ => return self.unexpected("`x` or `y`"),
                    }
                } else {
                    None
                };
                self.expect_word("moves")?;
                let mut moves = vec![self.name()?];
                while self.eat_sym(",") {
                    moves.push(self.name()?);
                }
                let mut keeping = Vec::new();
                if self.eat_word("keeping") {
                    keeping.push(self.expr()?);
                    while self.eat_sym(",") {
                        keeping.push(self.expr()?);
                    }
                }
                DeclKind::Handle { name, at, axis, moves, keeping }
            }
            "readout" => {
                let label = self.expr()?;
                self.expect_sym("=")?;
                DeclKind::Readout { label, value: self.expr()? }
            }
            "warn" => {
                let mut branches = vec![self.warn_branch()?];
                while self.eat_word("else") {
                    branches.push(self.warn_branch()?);
                }
                DeclKind::Warn(branches)
            }
            "preset" => {
                let name = self.string()?;
                let mut values = Vec::new();
                while !self.at_end() {
                    let n = self.name()?;
                    self.expect_sym("=")?;
                    values.push((n, self.expr()?));
                    if !self.at_end() {
                        self.expect_sym(",")?;
                    }
                }
                DeclKind::Preset { name, values }
            }
            _ => {
                return self
                    .err(kw_span, format!("Unknown declaration `{kw}`: expected one of {}", KEYWORDS.join(", ")));
            }
        };
        self.done()?;
        Ok(kind)
    }

    fn warn_branch(&mut self) -> PR<WarnBranch> {
        let cond = self.expr()?;
        let on = if self.eat_word("on") { Some(self.name()?) } else { None };
        self.expect_sym(":")?;
        Ok(WarnBranch { cond, on, message: self.expr()? })
    }

    fn element(&mut self, kind: ElemKind) -> PR<Element> {
        let name = self.name()?;
        let words: &[&str] = match kind {
            ElemKind::Duct | ElemKind::Par | ElemKind::Branch => &["from", "to"],
            ElemKind::Vent => &["from"],
            ElemKind::Radiator => &["at"],
            ElemKind::Driver => &["front", "rear"],
            ElemKind::Node | ElemKind::Chamber | ElemKind::Line => &[],
        };
        let mut nodes = Vec::new();
        for w in words {
            self.expect_word(w)?;
            nodes.push(self.name()?);
        }
        let path = if kind == ElemKind::Line {
            self.expect_sym("=")?;
            let p = self.line_path()?;
            nodes.extend([&p.start, &p.end].into_iter().filter_map(End::node).cloned());
            Some(p)
        } else {
            None
        };
        let shape = if kind != ElemKind::Line && self.is_sym("=") {
            if !matches!(kind, ElemKind::Chamber | ElemKind::Duct | ElemKind::Vent) {
                let s = self.span();
                return self.err(s, format!("A {} has no shape: remove `= …`", kind.keyword()));
            }
            self.pos += 1;
            Some(self.expr()?)
        } else {
            None
        };
        if shape.is_none() && matches!(kind, ElemKind::Chamber | ElemKind::Vent) {
            let example =
                if kind == ElemKind::Vent { "slot(rect(…)) or round(rect(…), count=2)" } else { "rect(…)" };
            return self.unexpected(&format!("`= SHAPE`, e.g. = {example}"));
        }
        let mut clauses: Vec<(Name, Expr)> = Vec::new();
        while !self.at_end() {
            let word = match self.peek() {
                Some(Tok::Ident(_)) => self.name()?,
                _ => return self.unexpected(&format!("a clause ({})", kind.clauses().join(", "))),
            };
            if !kind.clauses().contains(&word.text.as_str()) {
                if KEYWORDS.contains(&word.text.as_str()) {
                    return self.err(word.span, format!("`{}` starts a declaration: write it at column 0", word.text));
                }
                return self.err(
                    word.span,
                    format!("`{}` is not a clause of a {}: {}", word.text, kind.keyword(), kind.clauses().join(", ")),
                );
            }
            if clauses.iter().any(|(n, _)| n.text == word.text) {
                return self.err(word.span, format!("`{}` is given twice", word.text));
            }
            let value = self.expr()?;
            clauses.push((word, value));
        }
        Ok(Element { kind, name, nodes, shape, path, clauses })
    }

    /// Parses a line's path after `=`: `START -> SEGMENTS -> … -> END`, each end `closed`,
    /// `open "name"` or a node.
    fn line_path(&mut self) -> PR<LinePath> {
        let start = self.line_end()?;
        let mut segs = Vec::new();
        loop {
            if !self.eat_sym("->") {
                return self.unexpected("`->` and the line's next segment, or its end");
            }
            if self.is_word("closed") || self.is_word("open") {
                let at = self.span();
                let end = self.line_end()?;
                if segs.is_empty() {
                    return self.err(
                        at,
                        "A line needs segments between its ends, e.g. cavity -> duct(S, L) -> open \"mouth\"",
                    );
                }
                return Ok(LinePath { start, segs, end });
            }
            let e = self.expr()?;
            if self.is_sym("->") {
                segs.push(e);
                continue;
            }
            // the last item is the end: a node name
            let end = match e.kind {
                ExprKind::Name(text) => End::Node(Name { text, span: e.span }),
                _ => return self.err(e.span, "A line ends at `closed`, `open \"name\"` or a node"),
            };
            if segs.is_empty() {
                return self.err(
                    e.span,
                    "A line needs segments between its ends, e.g. cavity -> duct(S, L) -> open \"mouth\"",
                );
            }
            return Ok(LinePath { start, segs, end });
        }
    }

    fn line_end(&mut self) -> PR<End> {
        if self.eat_word("closed") {
            return Ok(End::Closed);
        }
        if self.eat_word("open") {
            return Ok(End::Open(self.string()?));
        }
        Ok(End::Node(self.name()?))
    }

    // Expressions, loosest first.

    fn expr(&mut self) -> PR<Expr> {
        let e = self.or()?;
        if !self.eat_word("if") {
            return Ok(e);
        }
        let cond = self.or()?;
        self.expect_word("else")?;
        let other = self.expr()?;
        let span = e.span.join(other.span);
        Ok(Expr { kind: ExprKind::If(Box::new(e), Box::new(cond), Box::new(other)), span })
    }

    fn or(&mut self) -> PR<Expr> {
        let mut e = self.and()?;
        while self.eat_word("or") {
            let r = self.and()?;
            let span = e.span.join(r.span);
            e = Expr { kind: ExprKind::Or(Box::new(e), Box::new(r)), span };
        }
        Ok(e)
    }

    fn and(&mut self) -> PR<Expr> {
        let mut e = self.not()?;
        while self.eat_word("and") {
            let r = self.not()?;
            let span = e.span.join(r.span);
            e = Expr { kind: ExprKind::And(Box::new(e), Box::new(r)), span };
        }
        Ok(e)
    }

    fn not(&mut self) -> PR<Expr> {
        if self.is_word("not") {
            let start = self.span();
            self.pos += 1;
            let e = self.not()?;
            let span = start.join(e.span);
            return Ok(Expr { kind: ExprKind::Not(Box::new(e)), span });
        }
        self.compare()
    }

    fn compare(&mut self) -> PR<Expr> {
        let first = self.range()?;
        let mut ops = Vec::new();
        loop {
            let op = match self.peek() {
                Some(Tok::Sym("<")) => CmpOp::Lt,
                Some(Tok::Sym("<=")) => CmpOp::Le,
                Some(Tok::Sym(">")) => CmpOp::Gt,
                Some(Tok::Sym(">=")) => CmpOp::Ge,
                Some(Tok::Sym("==")) => CmpOp::Eq,
                Some(Tok::Sym("!=")) => CmpOp::Ne,
                _ => break,
            };
            let op_span = self.span();
            self.pos += 1;
            ops.push((op, op_span, self.range()?));
        }
        if ops.is_empty() {
            return Ok(first);
        }
        let span = first.span.join(ops.last().unwrap().2.span);
        Ok(Expr { kind: ExprKind::Compare(Box::new(first), ops), span })
    }

    fn range(&mut self) -> PR<Expr> {
        let lo = self.additive()?;
        if !self.eat_sym("..") {
            return Ok(lo);
        }
        let hi = self.additive()?;
        let span = lo.span.join(hi.span);
        Ok(Expr { kind: ExprKind::Range(Box::new(lo), Box::new(hi)), span })
    }

    fn binary(&mut self, ops: &[(&str, BinOp)], next: fn(&mut Self) -> PR<Expr>) -> PR<Expr> {
        let mut e = next(self)?;
        while let Some(&(_, op)) = ops.iter().find(|(s, _)| self.is_sym(s)) {
            let op_span = self.span();
            self.pos += 1;
            let r = next(self)?;
            let span = e.span.join(r.span);
            e = Expr { kind: ExprKind::Binary(op, Box::new(e), Box::new(r), op_span), span };
        }
        Ok(e)
    }

    fn additive(&mut self) -> PR<Expr> {
        self.binary(&[("+", BinOp::Add), ("-", BinOp::Sub)], Self::multiplicative)
    }

    fn multiplicative(&mut self) -> PR<Expr> {
        self.binary(&[("*", BinOp::Mul), ("/", BinOp::Div)], Self::unary)
    }

    fn unary(&mut self) -> PR<Expr> {
        if self.is_sym("-") {
            let start = self.span();
            self.pos += 1;
            let e = self.unary()?;
            let span = start.join(e.span);
            return Ok(Expr { kind: ExprKind::Neg(Box::new(e)), span });
        }
        let base = self.postfix()?;
        if !self.is_sym("**") {
            return Ok(base);
        }
        let op_span = self.span();
        self.pos += 1;
        let exp = self.unary()?;
        let span = base.span.join(exp.span);
        Ok(Expr { kind: ExprKind::Binary(BinOp::Pow, Box::new(base), Box::new(exp), op_span), span })
    }

    fn postfix(&mut self) -> PR<Expr> {
        let mut e = self.primary()?;
        loop {
            if self.eat_sym(".") {
                let n = self.name()?;
                let span = e.span.join(n.span);
                e = Expr { kind: ExprKind::Field(Box::new(e), n.text, n.span), span };
            } else if self.eat_sym("(") {
                let args = self.args()?;
                let span = e.span.join(self.prev_span());
                e = Expr { kind: ExprKind::Call(Box::new(e), args), span };
            } else if self.eat_sym("[") {
                let i = self.expr()?;
                self.expect_sym("]")?;
                let span = e.span.join(self.prev_span());
                e = Expr { kind: ExprKind::Index(Box::new(e), Box::new(i)), span };
            } else {
                return Ok(e);
            }
        }
    }

    /// Parses call arguments after `(`, up to and including `)`.
    fn args(&mut self) -> PR<Vec<Arg>> {
        let mut args = Vec::new();
        while !self.eat_sym(")") {
            let named = matches!(self.peek(), Some(Tok::Ident(_))) && matches!(self.peek_at(1), Some(Tok::Sym("=")));
            let name = if named {
                let n = self.name()?.text;
                self.pos += 1;
                Some(n)
            } else {
                None
            };
            let mut value = self.expr()?;
            if args.is_empty() && name.is_none() && self.is_word("for") {
                value = self.comprehension(value)?;
            }
            args.push(Arg { name, value });
            if !self.is_sym(")") {
                self.expect_sym(",")?;
            }
        }
        Ok(args)
    }

    /// Parses `for var in iter [if cond]` after `item`.
    fn comprehension(&mut self, item: Expr) -> PR<Expr> {
        self.expect_word("for")?;
        let var = self.name()?.text;
        self.expect_word("in")?;
        let iter = self.or()?;
        let cond = if self.eat_word("if") { Some(Box::new(self.or()?)) } else { None };
        let span = item.span.join(self.prev_span());
        Ok(Expr { kind: ExprKind::Comp { item: Box::new(item), var, iter: Box::new(iter), cond }, span })
    }

    fn primary(&mut self) -> PR<Expr> {
        let start = self.span();
        let Some(tok) = self.peek().cloned() else { return self.unexpected("a value") };
        self.pos += 1;
        let kind = match tok {
            Tok::Num(v) => {
                let unit = match self.peek() {
                    Some(Tok::Ident(u)) => units::find(u),
                    _ => None,
                };
                self.pos += usize::from(unit.is_some());
                ExprKind::Num(v, unit)
            }
            Tok::Str(raw) => ExprKind::Str(self.string_parts(&raw, start.start + 1)?),
            Tok::Ident(w) if w == "true" || w == "false" => ExprKind::Bool(w == "true"),
            Tok::Ident(w) if !RESERVED.contains(&w.as_str()) && w != "%" => ExprKind::Name(w),
            Tok::Sym("(") => {
                let first = self.expr()?;
                if self.eat_sym(",") {
                    let second = self.expr()?;
                    self.expect_sym(")")?;
                    ExprKind::Vec2(Box::new(first), Box::new(second))
                } else {
                    self.expect_sym(")")?;
                    return Ok(Expr { kind: first.kind, span: start.join(self.prev_span()) });
                }
            }
            Tok::Sym("[") => {
                let mut items = Vec::new();
                while !self.eat_sym("]") {
                    let item = self.expr()?;
                    if items.is_empty() && self.is_word("for") {
                        let c = self.comprehension(item)?;
                        self.expect_sym("]")?;
                        return Ok(Expr { kind: c.kind, span: start.join(self.prev_span()) });
                    }
                    items.push(item);
                    if !self.is_sym("]") {
                        self.expect_sym(",")?;
                    }
                }
                ExprKind::List(items)
            }
            Tok::Sym("{") => {
                let mut fields = Vec::new();
                while !self.eat_sym("}") {
                    let n = self.name()?.text;
                    self.expect_sym(":")?;
                    fields.push((n, self.expr()?));
                    if !self.is_sym("}") {
                        self.expect_sym(",")?;
                    }
                }
                ExprKind::Record(fields)
            }
            _ => {
                self.pos -= 1;
                return self.unexpected("a value");
            }
        };
        Ok(Expr { kind, span: start.join(self.prev_span()) })
    }

    /// Splits a string's raw content (starting at byte `at` of the source) into text and
    /// `{expr:format}` interpolations.
    fn string_parts(&mut self, raw: &str, at: usize) -> PR<Vec<StrPart>> {
        let mut parts = Vec::new();
        let mut text = String::new();
        let mut it = raw.char_indices().peekable();
        while let Some((i, c)) = it.next() {
            match c {
                '\\' => match it.next() {
                    Some((_, 'n')) => text.push('\n'),
                    Some((_, e)) => text.push(e),
                    None => text.push('\\'),
                },
                '{' => {
                    let mut depth = 1;
                    let mut end = None;
                    for (j, d) in it.by_ref() {
                        depth += i32::from(d == '{') - i32::from(d == '}');
                        if depth == 0 {
                            end = Some(j);
                            break;
                        }
                    }
                    let Some(end) = end else {
                        return self
                            .err(Span::new(at + i, at + raw.len()), "Unclosed `{` in the string: use \\{ for a brace");
                    };
                    if !text.is_empty() {
                        parts.push(StrPart::Lit(std::mem::take(&mut text)));
                    }
                    parts.push(self.interpolation(&raw[i + 1..end], at + i + 1)?);
                }
                _ => text.push(c),
            }
        }
        if !text.is_empty() || parts.is_empty() {
            parts.push(StrPart::Lit(text));
        }
        Ok(parts)
    }

    /// Parses `expr[:format]`, the inside of braces at byte `at`.
    fn interpolation(&mut self, inner: &str, at: usize) -> PR<StrPart> {
        let mut depth = 0;
        let mut colon = None;
        for (i, c) in inner.char_indices() {
            match c {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                ':' if depth == 0 => colon = Some(i),
                _ => {}
            }
        }
        let (code, spec) = colon.map_or((inner, None), |k| (&inner[..k], Some((&inner[k + 1..], at + k + 1))));
        let toks = lexer::tokens(code, at, self.diags);
        if toks.is_empty() {
            return self.err(Span::new(at - 1, at + inner.len() + 1), "Empty `{}`: put a value inside");
        }
        let mut sub = Parser { toks: &toks, pos: 0, diags: self.diags };
        let e = sub.expr()?;
        sub.done()?;
        let mut format = Format::default();
        if let Some((spec, spec_at)) = spec {
            let mut s = spec.trim();
            if let Some(unsigned) = s.strip_prefix('+') {
                format.sign = true;
                s = unsigned;
            }
            let mut rest = s;
            if let Some(p) = s.strip_prefix('.') {
                let digits = p.chars().take_while(char::is_ascii_digit).count();
                format.precision = p[..digits].parse().ok();
                if format.precision.is_none() {
                    return self
                        .err(Span::new(spec_at, spec_at + spec.len()), "Expected digits after `.`, as in {x:.2 Hz}");
                }
                rest = p[digits..].trim();
            }
            if !rest.is_empty() {
                format.unit = units::find(rest);
                if format.unit.is_none() {
                    let known: Vec<&str> = units::UNITS.iter().map(|u| u.name).collect();
                    return self.err(
                        Span::new(spec_at, spec_at + spec.len()),
                        format!("Unknown unit `{rest}`: one of {}", known.join(", ")),
                    );
                }
            }
        }
        Ok(StrPart::Expr(e, format))
    }
}
