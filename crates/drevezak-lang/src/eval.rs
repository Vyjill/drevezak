//! Evaluates expressions lazily: a global name is computed when first used, then memoised, so
//! declarations work in any order. A cycle is an error. An error is reported once, where it
//! happens; whatever depends on it fails without a message of its own.

use std::cell::RefCell;
use std::collections::HashMap;
use std::f64::consts::PI;
use std::rc::Rc;

use drevezak_cabinets::{DriverSpec, Values};
use drevezak_core::Air;

use crate::ast::{Arg, BinOp, CmpOp, DeclKind, Expr, ExprKind, StrPart};
use crate::program::{FUNCTIONS, Global, Program};
use crate::units::{self, Dim, Format, Unit};
use crate::value::{Geom, P, Value};
use crate::{Diagnostic, Span, builtins};

/// An error, already reported.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Failed;
pub type R<T> = Result<T, Failed>;

/// Comprehensions stop past this many items.
const MAX_ITEMS: usize = 10_000;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Key {
    Global(String),
    Default(usize),
    Field(usize, &'static str),
    Extrusion,
}

/// Local names: a comprehension's variable, a function's parameters.
pub struct Scope<'a> {
    pub vars: Vec<(&'a str, Value)>,
    pub up: Option<&'a Scope<'a>>,
}

impl Scope<'_> {
    fn get(&self, name: &str) -> Option<&Value> {
        self.vars.iter().find(|(n, _)| *n == name).map(|(_, v)| v).or_else(|| self.up?.get(name))
    }
}

/// Evaluated call arguments.
pub struct Args {
    pub pos: Vec<(Value, Span)>,
    pub named: Vec<(String, Value, Span)>,
    /// The whole call.
    pub span: Span,
}

pub struct Eval<'p> {
    pub prog: &'p Program,
    values: &'p Values,
    pub driver: &'p DriverSpec,
    pub air: Air,
    /// Cabinets packed together: tunings are those of the whole array, as in v1, since
    /// joined openings tune lower as they grow. Volumes and areas stay per cabinet.
    pub cabinets: u32,
    driver_record: Value,
    cache: RefCell<HashMap<Key, Option<R<Value>>>>,
    calls: RefCell<Vec<usize>>,
    pub diags: RefCell<Vec<Diagnostic>>,
}

impl<'p> Eval<'p> {
    /// Prepares to evaluate `prog` with parameter values `values` (SI; a missing one takes its
    /// default) and driver `driver`, for one cabinet: see [`Eval::with_cabinets`].
    pub fn new(prog: &'p Program, values: &'p Values, driver: &'p DriverSpec) -> Self {
        Self::with_cabinets(prog, values, driver, 1)
    }

    /// Like [`Eval::new`], for an array of `cabinets` cabinets.
    pub fn with_cabinets(prog: &'p Program, values: &'p Values, driver: &'p DriverSpec, cabinets: u32) -> Self {
        let m = driver.mounting();
        let n = |v: f64| Value::Num(v, Dim::NONE);
        let driver_record = Value::record(vec![
            ("name", Value::str(&driver.name)),
            ("fs", Value::Num(driver.fs, Dim::FREQUENCY)),
            ("re", n(driver.re)),
            ("le", n(driver.le * 1e-3)),
            ("qes", n(driver.qes)),
            ("qms", n(driver.qms)),
            ("qts", n(driver.qts())),
            ("vas", Value::Num(driver.vas * 1e-3, Dim::VOLUME)),
            ("sd", Value::Num(driver.sd * 1e-4, Dim::AREA)),
            ("xmax", Value::Num(driver.xmax * 1e-3, Dim::LENGTH)),
            ("pe", n(driver.pe)),
            ("cutout", Value::Num(m.cutout, Dim::LENGTH)),
            ("depth", Value::Num(m.depth, Dim::LENGTH)),
            ("displacement", Value::Num(m.displacement, Dim::VOLUME)),
        ]);
        Self {
            prog,
            values,
            driver,
            air: Air::default(),
            cabinets: cabinets.max(1),
            driver_record,
            cache: RefCell::default(),
            calls: RefCell::default(),
            diags: RefCell::default(),
        }
    }

    /// Reports an error at `span`.
    pub fn report(&self, span: Span, msg: impl Into<String>) -> Failed {
        self.diags.borrow_mut().push(Diagnostic::error(span, msg));
        Failed
    }

    pub fn fail<T>(&self, span: Span, msg: impl Into<String>) -> R<T> {
        Err(self.report(span, msg))
    }

    /// Returns the memoised value of `key`, computing it with `f` the first time. `what` names
    /// it if it turns out to depend on itself, reported at `span`.
    fn memo(&self, key: Key, span: Span, what: &str, f: impl FnOnce() -> R<Value>) -> R<Value> {
        if let Some(slot) = self.cache.borrow().get(&key) {
            return match slot {
                Some(r) => r.clone(),
                None => self.fail(span, format!("Circular definition: {what} depends on itself")),
            };
        }
        self.cache.borrow_mut().insert(key.clone(), None);
        let r = f();
        self.cache.borrow_mut().insert(key, Some(r.clone()));
        r
    }

    // Parameters

    /// Returns the value of parameter `i`: the one given, else its default. Counts are
    /// rounded and kept ≥ 1.
    pub fn param(&self, i: usize) -> R<Value> {
        let DeclKind::Param { name, .. } = &self.prog.decls[i].kind else { unreachable!() };
        let default = self.param_default(i)?;
        let Value::Num(_, dim) = default else { unreachable!() };
        Ok(match self.values.get(&name.text) {
            Some(&v) if self.prog.is_count(i) => Value::Num(count(v), dim),
            Some(&v) => Value::Num(v, dim),
            None => default,
        })
    }

    /// Returns the default of parameter `i`, a number.
    pub fn param_default(&self, i: usize) -> R<Value> {
        let DeclKind::Param { name, default, .. } = &self.prog.decls[i].kind else { unreachable!() };
        self.memo(Key::Default(i), name.span, &format!("`{}`", name.text), || match self.expr(default, None)? {
            Value::Num(v, d) if self.prog.is_count(i) => Ok(Value::Num(count(v), d.concrete())),
            Value::Num(v, d) => Ok(Value::Num(v, d.concrete())),
            other => {
                self.fail(default.span, format!("A default must be a number, e.g. 450 mm; found {}", other.type_name()))
            }
        })
    }

    /// Returns the unit parameter `i` is shown in: its default's, else its dimension's.
    pub fn param_unit(&self, i: usize) -> R<Option<&'static Unit>> {
        if self.prog.is_count(i) {
            return Ok(None);
        }
        let DeclKind::Param { default, .. } = &self.prog.decls[i].kind else { unreachable!() };
        if let Some(u) = literal_unit(default) {
            return Ok(Some(u));
        }
        let Value::Num(_, dim) = self.param_default(i)? else { unreachable!() };
        Ok(units::default_unit(dim))
    }

    /// Returns the bounds of parameter `i` (SI), evaluated with the current values.
    pub fn bounds(&self, i: usize) -> R<(f64, f64)> {
        let DeclKind::Param { lo, hi, .. } = &self.prog.decls[i].kind else { unreachable!() };
        Ok((self.in_param_unit(i, lo, "bound")?, self.in_param_unit(i, hi, "bound")?))
    }

    /// Evaluates `e`, a value for parameter `i` (a bound, a step, a preset value): a bare
    /// number takes the parameter's unit, anything else must have its dimension.
    pub fn in_param_unit(&self, i: usize, e: &Expr, what: &str) -> R<f64> {
        let Value::Num(_, dim) = self.param_default(i)? else { unreachable!() };
        if let Some(v) = bare(e) {
            return Ok(v * self.param_unit(i)?.map_or(1.0, |u| u.factor));
        }
        let (v, d) = self.num_of(e, None)?;
        if d.unify(dim).is_none() {
            return self.fail(e.span, format!("This {what} is {}, the parameter {}", d.name(), dim.name()));
        }
        Ok(v)
    }

    /// Returns the cabinet's extent along z.
    pub fn extrusion(&self, span: Span) -> R<f64> {
        let Some(i) = self.prog.extrude else {
            return self.fail(span, "No `extrude` declaration: add one, e.g. extrude width");
        };
        let DeclKind::Extrude(e) = &self.prog.decls[i].kind else { unreachable!() };
        let v = self.memo(Key::Extrusion, span, "`extrusion`", || {
            let (v, d) = self.num_of(e, None)?;
            self.expect_dim(d, Dim::LENGTH, e.span, "The extrusion")?;
            Ok(Value::Num(v, Dim::LENGTH))
        })?;
        let Value::Num(v, _) = v else { unreachable!() };
        Ok(v)
    }

    // Names

    fn name(&self, n: &str, span: Span, env: Option<&Scope>) -> R<Value> {
        if let Some(v) = env.and_then(|s| s.get(n)) {
            return Ok(v.clone());
        }
        if let Some(&g) = self.prog.globals.get(n) {
            return self.global(n, g, span);
        }
        match n {
            "pi" => Ok(Value::Num(PI, Dim::NONE)),
            "driver" => Ok(self.driver_record.clone()),
            "air" => Ok(Value::record(vec![
                ("rho", Value::Num(self.air.rho, Dim::DENSITY)),
                ("c", Value::Num(self.air.c, Dim::SPEED)),
            ])),
            "extrusion" => Ok(Value::Num(self.extrusion(span)?, Dim::LENGTH)),
            _ if FUNCTIONS.contains(&n) => self.fail(span, format!("`{n}` is a function: call it, {n}(…)")),
            // reported by the program's check, or part of a broken declaration
            _ => Err(Failed),
        }
    }

    fn global(&self, n: &str, g: Global, span: Span) -> R<Value> {
        let what = format!("`{n}`");
        match g {
            Global::Param(i) => self.memo(Key::Global(n.into()), span, &what, || self.param(i)),
            Global::Let(i) => {
                let DeclKind::Let { value, .. } = &self.prog.decls[i].kind else { unreachable!() };
                self.memo(Key::Global(n.into()), span, &what, || self.expr(value, None))
            }
            Global::Wall(i) => {
                let DeclKind::Wall { shape, .. } = &self.prog.decls[i].kind else { unreachable!() };
                self.memo(Key::Global(n.into()), span, &what, || {
                    let v = self.expr(shape, None)?;
                    Ok(Value::Shape(self.shape(&v, shape.span)?))
                })
            }
            Global::Fn(_) => self.fail(span, format!("`{n}` is a function: call it, {n}(…)")),
            Global::Elem(i) => {
                let el = self.prog.element(i);
                let fields = el.kind.fields();
                let hint = if fields.is_empty() {
                    "it has no value".to_owned()
                } else {
                    format!("use one of its fields, e.g. {n}.{}", fields[0])
                };
                self.fail(span, format!("`{n}` is a {}: {hint}", el.kind.keyword()))
            }
        }
    }

    /// Returns field `field` of element `i`, memoised; `span` locates errors.
    pub fn elem_field(&self, i: usize, field: &str, span: Span) -> R<Value> {
        let el = self.prog.element(i);
        let Some(&f) = el.kind.fields().iter().find(|f| **f == field) else {
            let fields = el.kind.fields();
            let list = if fields.is_empty() { "none".to_owned() } else { fields.join(", ") };
            return self.fail(span, format!("A {} has no field `{field}`; its fields: {list}", el.kind.keyword()));
        };
        self.memo(Key::Field(i, f), span, &format!("`{}.{f}`", el.name.text), || self.compute_field(i, f))
    }

    // Expressions

    pub fn expr(&self, e: &Expr, env: Option<&Scope>) -> R<Value> {
        match &e.kind {
            ExprKind::Num(v, Some(u)) => Ok(Value::Num(v * u.factor, u.dim)),
            ExprKind::Num(v, None) => Ok(Value::Num(*v, if *v == 0.0 { Dim::ANY } else { Dim::NONE })),
            ExprKind::Bool(b) => Ok(Value::Bool(*b)),
            ExprKind::Str(parts) => Ok(Value::Str(self.string(parts, env)?.into())),
            ExprKind::Name(n) => self.name(n, e.span, env),
            ExprKind::Vec2(a, b) => {
                let (x, dx) = self.num_of(a, env)?;
                let (y, dy) = self.num_of(b, env)?;
                let Some(dim) = dx.unify(dy) else {
                    return self.fail(
                        e.span,
                        format!("A point's coordinates must match: x is {}, y {}", dx.name(), dy.name()),
                    );
                };
                Ok(Value::Vec2([x, y], dim))
            }
            ExprKind::List(items) => {
                Ok(Value::List(Rc::new(items.iter().map(|x| self.expr(x, env)).collect::<R<Vec<_>>>()?)))
            }
            ExprKind::Comp { item, var, iter, cond } => {
                let items: Vec<Value> = match self.expr(iter, env)? {
                    Value::Range(lo, hi, dim) => {
                        if dim.concrete() != Dim::NONE {
                            return self.fail(iter.span, "A range to iterate over takes plain numbers, e.g. 0..n");
                        }
                        let start = lo.ceil();
                        let n = (hi - start).ceil().max(0.0);
                        if n > MAX_ITEMS as f64 {
                            return self.fail(iter.span, format!("Too many items: at most {MAX_ITEMS}"));
                        }
                        (0..n as usize).map(|k| Value::Num(start + k as f64, Dim::NONE)).collect()
                    }
                    Value::List(l) => l.as_ref().clone(),
                    other => {
                        return self.fail(
                            iter.span,
                            format!("Cannot iterate over {}: use a range a..b or a list", other.type_name()),
                        );
                    }
                };
                let mut out = Vec::new();
                for v in items {
                    let scope = Scope { vars: vec![(var.as_str(), v)], up: env };
                    if let Some(c) = cond
                        && !self.truth(c, Some(&scope))?
                    {
                        continue;
                    }
                    out.push(self.expr(item, Some(&scope))?);
                }
                Ok(Value::List(Rc::new(out)))
            }
            ExprKind::Record(fields) => Ok(Value::Record(Rc::new(
                fields.iter().map(|(k, x)| Ok((k.clone(), self.expr(x, env)?))).collect::<R<Vec<_>>>()?,
            ))),
            ExprKind::Field(base, name, span) => {
                if let ExprKind::Name(n) = &base.kind
                    && env.and_then(|s| s.get(n)).is_none()
                    && let Some((i, _)) = self.prog.element_named(n)
                {
                    return self.elem_field(i, name, *span);
                }
                let b = self.expr(base, env)?;
                builtins::field(self, &b, name, *span)
            }
            ExprKind::Index(base, index) => {
                let b = self.expr(base, env)?;
                let k = self.int_of(index, env)?;
                let Value::List(items) = &b else {
                    return self.fail(base.span, format!("Only lists take an index, not {}", b.type_name()));
                };
                let n = items.len() as i64;
                let at = if k < 0 { k + n } else { k };
                match usize::try_from(at).ok().and_then(|a| items.get(a)) {
                    Some(v) => Ok(v.clone()),
                    None => self.fail(index.span, format!("Index {k} is out of range: the list has {n} items")),
                }
            }
            ExprKind::Call(f, args) => self.call(f, args, e.span, env),
            ExprKind::Neg(x) => match self.expr(x, env)? {
                Value::Num(v, d) => Ok(Value::Num(-v, d)),
                Value::Vec2(p, d) => Ok(Value::Vec2([-p[0], -p[1]], d)),
                other => self.fail(e.span, format!("Cannot negate {}", other.type_name())),
            },
            ExprKind::Not(x) => Ok(Value::Bool(!self.truth(x, env)?)),
            ExprKind::Binary(op, a, b, span) => {
                let l = self.expr(a, env)?;
                let r = self.expr(b, env)?;
                self.binary(*op, &l, &r, *span)
            }
            ExprKind::Compare(first, rest) => {
                let mut l = self.expr(first, env)?;
                for (op, span, x) in rest {
                    let r = self.expr(x, env)?;
                    if !self.compare(*op, &l, &r, *span)? {
                        return Ok(Value::Bool(false));
                    }
                    l = r;
                }
                Ok(Value::Bool(true))
            }
            ExprKind::And(a, b) => Ok(Value::Bool(self.truth(a, env)? && self.truth(b, env)?)),
            ExprKind::Or(a, b) => Ok(Value::Bool(self.truth(a, env)? || self.truth(b, env)?)),
            ExprKind::If(then, cond, other) => {
                if self.truth(cond, env)? {
                    self.expr(then, env)
                } else {
                    self.expr(other, env)
                }
            }
            ExprKind::Range(a, b) => {
                let (lo, dl) = self.num_of(a, env)?;
                let (hi, dh) = self.num_of(b, env)?;
                let Some(dim) = dl.unify(dh) else {
                    return self.fail(e.span, format!("A range's ends must match: {} and {}", dl.name(), dh.name()));
                };
                Ok(Value::Range(lo, hi, dim))
            }
        }
    }

    fn binary(&self, op: BinOp, l: &Value, r: &Value, span: Span) -> R<Value> {
        use Value::{Num, Vec2};
        let verb = match op {
            BinOp::Add => "add",
            BinOp::Sub => "subtract",
            BinOp::Mul => "multiply",
            BinOp::Div => "divide",
            BinOp::Pow => "raise",
        };
        let mismatch = |a: Dim, b: Dim| {
            let (a, b) = (a.name(), b.name());
            match op {
                BinOp::Add => format!("Cannot add {a} and {b}"),
                _ => format!("Cannot subtract {b} from {a}"),
            }
        };
        let v = match (op, l, r) {
            (BinOp::Add | BinOp::Sub, Num(a, da), Num(b, db)) => {
                let Some(d) = da.unify(*db) else { return self.fail(span, mismatch(*da, *db)) };
                Num(if op == BinOp::Add { a + b } else { a - b }, d)
            }
            (BinOp::Add | BinOp::Sub, Vec2(a, da), Vec2(b, db)) => {
                let Some(d) = da.unify(*db) else { return self.fail(span, mismatch(*da, *db)) };
                let s = if op == BinOp::Add { 1.0 } else { -1.0 };
                Vec2([a[0] + s * b[0], a[1] + s * b[1]], d)
            }
            (BinOp::Add, Value::Str(a), Value::Str(b)) => Value::Str(format!("{a}{b}").into()),
            (BinOp::Mul, Num(a, da), Num(b, db)) => Num(a * b, da.mul(*db)),
            (BinOp::Mul, Vec2(p, dp), Num(k, dk)) | (BinOp::Mul, Num(k, dk), Vec2(p, dp)) => {
                Vec2([p[0] * k, p[1] * k], dp.mul(*dk))
            }
            (BinOp::Div, Num(_, _), Num(b, _)) | (BinOp::Div, Vec2(..), Num(b, _)) if *b == 0.0 => {
                return self.fail(span, "Division by zero");
            }
            (BinOp::Div, Num(a, da), Num(b, db)) => Num(a / b, da.div(*db)),
            (BinOp::Div, Vec2(p, dp), Num(k, dk)) => Vec2([p[0] / k, p[1] / k], dp.div(*dk)),
            (BinOp::Pow, Num(a, da), Num(b, db)) => {
                if db.concrete() != Dim::NONE {
                    return self.fail(span, format!("An exponent must be a plain number, not {}", db.name()));
                }
                let Some(d) = da.pow(*b) else {
                    return self.fail(span, format!("Cannot raise {} to {b}: its unit would not be whole", da.name()));
                };
                let v = a.powf(*b);
                if !v.is_finite() {
                    return self.fail(span, format!("{a} ** {b} is not a number"));
                }
                Num(v, d)
            }
            _ => return self.fail(span, format!("Cannot {verb} {} and {}", l.type_name(), r.type_name())),
        };
        Ok(v)
    }

    fn compare(&self, op: CmpOp, l: &Value, r: &Value, span: Span) -> R<bool> {
        let ord = match (l, r) {
            (Value::Num(a, da), Value::Num(b, db)) => {
                if da.unify(*db).is_none() {
                    return self.fail(span, format!("Cannot compare {} with {}", da.name(), db.name()));
                }
                a.partial_cmp(b)
            }
            (Value::Str(a), Value::Str(b)) if matches!(op, CmpOp::Eq | CmpOp::Ne) => Some(a.cmp(b)),
            (Value::Bool(a), Value::Bool(b)) if matches!(op, CmpOp::Eq | CmpOp::Ne) => Some(a.cmp(b)),
            _ => return self.fail(span, format!("Cannot compare {} with {}", l.type_name(), r.type_name())),
        };
        let Some(o) = ord else { return Ok(false) };
        Ok(match op {
            CmpOp::Lt => o.is_lt(),
            CmpOp::Le => o.is_le(),
            CmpOp::Gt => o.is_gt(),
            CmpOp::Ge => o.is_ge(),
            CmpOp::Eq => o.is_eq(),
            CmpOp::Ne => o.is_ne(),
        })
    }

    fn call(&self, f: &Expr, args: &[Arg], span: Span, env: Option<&Scope>) -> R<Value> {
        if let ExprKind::Field(base, method, mspan) = &f.kind {
            let b = self.expr(base, env)?;
            let a = self.args(args, span, env)?;
            return builtins::method(self, &b, method, a, *mspan);
        }
        let ExprKind::Name(n) = &f.kind else { return self.fail(f.span, "Only functions can be called") };
        if env.and_then(|s| s.get(n)).is_some() {
            return self.fail(f.span, format!("`{n}` is not a function"));
        }
        match self.prog.globals.get(n) {
            Some(Global::Fn(i)) => self.call_fn(*i, args, span, env),
            Some(_) => self.fail(f.span, format!("`{n}` is not a function")),
            None if FUNCTIONS.contains(&n.as_str()) => builtins::call(self, n, self.args(args, span, env)?),
            None => Err(Failed),
        }
    }

    fn args(&self, args: &[Arg], span: Span, env: Option<&Scope>) -> R<Args> {
        let mut out = Args { pos: Vec::new(), named: Vec::new(), span };
        for a in args {
            let v = self.expr(&a.value, env)?;
            match &a.name {
                Some(n) => out.named.push((n.clone(), v, a.value.span)),
                None => out.pos.push((v, a.value.span)),
            }
        }
        Ok(out)
    }

    fn call_fn(&self, i: usize, args: &[Arg], span: Span, env: Option<&Scope>) -> R<Value> {
        let DeclKind::Fn { name, params, body } = &self.prog.decls[i].kind else { unreachable!() };
        if self.calls.borrow().contains(&i) {
            return self.fail(span, format!("`{}` calls itself: recursion is not allowed", name.text));
        }
        if args.len() != params.len() {
            let s = if params.len() == 1 { "" } else { "s" };
            return self.fail(span, format!("`{}` takes {} argument{s}, not {}", name.text, params.len(), args.len()));
        }
        let mut vars: Vec<(&str, Value)> = Vec::new();
        for (k, a) in args.iter().enumerate() {
            let p = match &a.name {
                Some(n) => match params.iter().find(|p| *p == n) {
                    Some(p) => p,
                    None => return self.fail(a.value.span, format!("`{}` has no parameter `{n}`", name.text)),
                },
                None => &params[k],
            };
            vars.push((p.as_str(), self.expr(&a.value, env)?));
        }
        let scope = Scope { vars, up: None };
        self.calls.borrow_mut().push(i);
        let r = self.expr(body, Some(&scope));
        self.calls.borrow_mut().pop();
        r
    }

    fn string(&self, parts: &[StrPart], env: Option<&Scope>) -> R<String> {
        let mut out = String::new();
        for p in parts {
            match p {
                StrPart::Lit(s) => out.push_str(s),
                StrPart::Expr(x, f) => {
                    let v = self.expr(x, env)?;
                    out.push_str(&self.show(&v, *f, x.span)?);
                }
            }
        }
        Ok(out)
    }

    /// Formats `v` as `f` asks; `span` locates errors.
    pub fn show(&self, v: &Value, f: Format, span: Span) -> R<String> {
        match v {
            Value::Num(x, d) => units::format(*x, *d, f).map_err(|m| self.report(span, m)),
            Value::Str(s) => Ok(s.to_string()),
            Value::Bool(b) => Ok(b.to_string()),
            Value::Vec2(p, d) => {
                Ok(format!("({}, {})", self.show_num(p[0], *d, f, span)?, self.show_num(p[1], *d, f, span)?))
            }
            Value::List(items) => {
                let parts: Vec<String> = items.iter().map(|x| self.show(x, f, span)).collect::<R<_>>()?;
                Ok(format!("[{}]", parts.join(", ")))
            }
            other => self.fail(span, format!("Cannot show {} as text", other.type_name())),
        }
    }

    fn show_num(&self, x: f64, d: Dim, f: Format, span: Span) -> R<String> {
        units::format(x, d, f).map_err(|m| self.report(span, m))
    }

    // Typed helpers

    pub fn truth(&self, e: &Expr, env: Option<&Scope>) -> R<bool> {
        match self.expr(e, env)? {
            Value::Bool(b) => Ok(b),
            other => self.fail(e.span, format!("Expected true or false, found {}", other.type_name())),
        }
    }

    pub fn num(&self, v: &Value, span: Span) -> R<(f64, Dim)> {
        match v {
            Value::Num(x, d) => Ok((*x, *d)),
            other => self.fail(span, format!("Expected a number, found {}", other.type_name())),
        }
    }

    pub fn num_of(&self, e: &Expr, env: Option<&Scope>) -> R<(f64, Dim)> {
        let v = self.expr(e, env)?;
        self.num(&v, e.span)
    }

    /// Returns `v`, a whole plain number.
    pub fn int(&self, v: &Value, span: Span) -> R<i64> {
        let (x, d) = self.num(v, span)?;
        if d.concrete() != Dim::NONE || (x - x.round()).abs() > 1e-9 {
            return self.fail(span, format!("Expected a whole number, found {}", v.type_name()));
        }
        Ok(x.round() as i64)
    }

    fn int_of(&self, e: &Expr, env: Option<&Scope>) -> R<i64> {
        let v = self.expr(e, env)?;
        self.int(&v, e.span)
    }

    /// Fails unless `d` fits `want`; `what` names the value, e.g. "The extrusion".
    pub fn expect_dim(&self, d: Dim, want: Dim, span: Span, what: &str) -> R<()> {
        if d.unify(want).is_some() {
            Ok(())
        } else {
            self.fail(span, format!("{what} must be {}, not {}", want.name(), d.name()))
        }
    }

    /// Returns `v` as a point: a pair of lengths.
    pub fn point(&self, v: &Value, span: Span) -> R<P> {
        match v {
            Value::Vec2(p, d) if d.unify(Dim::LENGTH).is_some() => Ok(*p),
            other => self.fail(span, format!("Expected a point (x, y) in lengths, found {}", other.type_name())),
        }
    }

    /// Returns `v` as a direction: a pair of plain numbers, normalised.
    pub fn direction(&self, v: &Value, span: Span) -> R<P> {
        match v {
            Value::Vec2(p, d) if d.concrete() == Dim::NONE || d.is_any() => {
                let n = p[0].hypot(p[1]);
                if n == 0.0 {
                    return self.fail(span, "A direction cannot be (0, 0)");
                }
                Ok([p[0] / n, p[1] / n])
            }
            other => self.fail(span, format!("Expected a direction like (0, 1), found {}", other.type_name())),
        }
    }

    /// Returns `v` as a shape: a shape, or a list of shapes, which makes a group.
    pub fn shape(&self, v: &Value, span: Span) -> R<Rc<Geom>> {
        match v {
            Value::Shape(g) => Ok(g.clone()),
            Value::List(items) if !items.is_empty() => {
                let parts = items.iter().map(|x| self.shape(x, span).map(|g| (*g).clone())).collect::<R<Vec<_>>>()?;
                Ok(Rc::new(Geom::Multi(parts)))
            }
            other => self.fail(span, format!("Expected a shape, or a list of shapes, found {}", other.type_name())),
        }
    }
}

/// Returns `x` rounded and kept ≥ 1, as v1 reads counts.
pub fn count(x: f64) -> f64 {
    x.round().max(1.0)
}

/// Returns the value of `e` if it is a number written without a unit, possibly negated.
fn bare(e: &Expr) -> Option<f64> {
    match &e.kind {
        ExprKind::Num(v, None) => Some(*v),
        ExprKind::Neg(x) => bare(x).map(|v| -v),
        _ => None,
    }
}

/// Returns the unit of `e` if it is a number written with one, possibly negated.
fn literal_unit(e: &Expr) -> Option<&'static Unit> {
    match &e.kind {
        ExprKind::Num(_, u) => *u,
        ExprKind::Neg(x) => literal_unit(x),
        _ => None,
    }
}
