//! Physical dimensions and the units a source may write. Values are SI inside; a unit only
//! scales a literal and chooses how a value is shown.

use std::f64::consts::PI;

/// A physical dimension, as exponents of metre, kilogram and second. Angles and ratios are
/// dimensionless. [`Dim::ANY`] is the dimension of a literal `0`, which fits any other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dim {
    pub m: i8,
    pub kg: i8,
    pub s: i8,
}

impl Dim {
    pub const NONE: Self = Self::new(0, 0, 0);
    pub const ANY: Self = Self::new(i8::MIN, 0, 0);
    pub const LENGTH: Self = Self::new(1, 0, 0);
    pub const AREA: Self = Self::new(2, 0, 0);
    pub const VOLUME: Self = Self::new(3, 0, 0);
    pub const FREQUENCY: Self = Self::new(0, 0, -1);
    pub const TIME: Self = Self::new(0, 0, 1);
    pub const MASS: Self = Self::new(0, 1, 0);
    pub const PRESSURE: Self = Self::new(-1, 1, -2);
    pub const DENSITY: Self = Self::new(-3, 1, 0);
    pub const SPEED: Self = Self::new(1, 0, -1);

    pub const fn new(m: i8, kg: i8, s: i8) -> Self {
        Self { m, kg, s }
    }

    pub fn is_any(self) -> bool {
        self == Self::ANY
    }

    /// Returns the dimension of a product; a literal zero stays one.
    pub fn mul(self, o: Self) -> Self {
        if self.is_any() || o.is_any() { Self::ANY } else { Self::new(self.m + o.m, self.kg + o.kg, self.s + o.s) }
    }

    /// Returns the dimension of a quotient; a literal zero stays one.
    pub fn div(self, o: Self) -> Self {
        if self.is_any() { Self::ANY } else { self.mul(o.inv()) }
    }

    fn inv(self) -> Self {
        if self.is_any() { self } else { Self::new(-self.m, -self.kg, -self.s) }
    }

    /// Returns this dimension raised to `p`, or None if an exponent would not be an integer.
    pub fn pow(self, p: f64) -> Option<Self> {
        if self.is_any() || self == Self::NONE {
            return Some(self);
        }
        let e = |x: i8| {
            let v = f64::from(x) * p;
            ((v - v.round()).abs() < 1e-9 && v.abs() < 120.0).then(|| v.round() as i8)
        };
        Some(Self::new(e(self.m)?, e(self.kg)?, e(self.s)?))
    }

    /// Returns the dimension both `self` and `o` fit, if any: equal ones, or the other one
    /// when either is a literal zero.
    pub fn unify(self, o: Self) -> Option<Self> {
        if self == o || o.is_any() {
            Some(self)
        } else if self.is_any() {
            Some(o)
        } else {
            None
        }
    }

    /// Returns the dimension as the rest of the language sees it: a literal zero is a number.
    pub fn concrete(self) -> Self {
        if self.is_any() { Self::NONE } else { self }
    }

    /// Returns a name for messages: "a length", "a volume", "a number", "m^-4 kg s^-1"...
    pub fn name(self) -> String {
        let named = [
            (Self::NONE, "a number"),
            (Self::LENGTH, "a length"),
            (Self::AREA, "an area"),
            (Self::VOLUME, "a volume"),
            (Self::FREQUENCY, "a frequency"),
            (Self::TIME, "a time"),
            (Self::MASS, "a mass"),
            (Self::PRESSURE, "a pressure"),
            (Self::DENSITY, "a density"),
            (Self::SPEED, "a speed"),
        ];
        let d = self.concrete();
        if let Some((_, n)) = named.iter().find(|(x, _)| *x == d) {
            return (*n).to_owned();
        }
        let part = |sym: &str, e: i8| match e {
            0 => None,
            1 => Some(sym.to_owned()),
            _ => Some(format!("{sym}^{e}")),
        };
        let parts: Vec<String> = [part("m", d.m), part("kg", d.kg), part("s", d.s)].into_iter().flatten().collect();
        format!("a value in {}", parts.join(" "))
    }
}

/// A unit a literal may carry: `764 mm`, `150 L`, `50 %`.
#[derive(Debug, PartialEq)]
pub struct Unit {
    /// As written in a source.
    pub name: &'static str,
    /// As shown: "cm²", "°".
    pub symbol: &'static str,
    /// SI value of one unit.
    pub factor: f64,
    pub dim: Dim,
    /// Slider step, in this unit.
    pub step: f64,
    /// Decimals shown by default.
    pub decimals: usize,
}

const fn unit(name: &'static str, symbol: &'static str, factor: f64, dim: Dim, step: f64, decimals: usize) -> Unit {
    Unit { name, symbol, factor, dim, step, decimals }
}

pub static UNITS: [Unit; 17] = [
    unit("mm", "mm", 1e-3, Dim::LENGTH, 1.0, 0),
    unit("cm", "cm", 1e-2, Dim::LENGTH, 0.1, 1),
    unit("m", "m", 1.0, Dim::LENGTH, 0.001, 3),
    unit("cm2", "cm²", 1e-4, Dim::AREA, 1.0, 0),
    unit("m2", "m²", 1.0, Dim::AREA, 0.001, 3),
    unit("L", "L", 1e-3, Dim::VOLUME, 0.5, 0),
    unit("m3", "m³", 1.0, Dim::VOLUME, 0.001, 3),
    unit("Hz", "Hz", 1.0, Dim::FREQUENCY, 0.1, 1),
    unit("kHz", "kHz", 1e3, Dim::FREQUENCY, 0.01, 2),
    unit("ms", "ms", 1e-3, Dim::TIME, 0.1, 1),
    unit("s", "s", 1.0, Dim::TIME, 0.01, 2),
    unit("deg", "°", PI / 180.0, Dim::NONE, 0.1, 1),
    unit("rad", "rad", 1.0, Dim::NONE, 0.01, 2),
    unit("%", "%", 0.01, Dim::NONE, 1.0, 0),
    unit("g", "g", 1e-3, Dim::MASS, 0.1, 1),
    unit("kg", "kg", 1.0, Dim::MASS, 0.01, 2),
    unit("Pa", "Pa", 1.0, Dim::PRESSURE, 0.1, 1),
];

/// Returns the unit written `name`, if it is one.
pub fn find(name: &str) -> Option<&'static Unit> {
    UNITS.iter().find(|u| u.name == name)
}

/// Returns the unit a value of dimension `dim` is shown in by default, if it has one.
pub fn default_unit(dim: Dim) -> Option<&'static Unit> {
    let name = match dim.concrete() {
        Dim::LENGTH => "mm",
        Dim::AREA => "cm2",
        Dim::VOLUME => "L",
        Dim::FREQUENCY => "Hz",
        Dim::TIME => "ms",
        Dim::MASS => "g",
        Dim::PRESSURE => "Pa",
        _ => return None,
    };
    find(name)
}

/// How an interpolated value is shown: `{x:+.2 Hz}` sets all three, `{x}` none.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Format {
    /// Show the sign of positive values too: `+5.0°`.
    pub sign: bool,
    pub precision: Option<usize>,
    pub unit: Option<&'static Unit>,
}

/// Formats `value` of dimension `dim` as `format` asks: in its unit, or the dimension's
/// default unit. Litres take one decimal below 10 L, as in v1. A plain number shows as an
/// integer when it is one. If `format.sign`, positive values show their `+`. Errors if the
/// unit does not fit the dimension.
pub fn format(value: f64, dim: Dim, format: Format) -> Result<String, String> {
    let number = |v: f64, p: usize| if format.sign { format!("{v:+.p$}") } else { format!("{v:.p$}") };
    let unit = format.unit.or_else(|| default_unit(dim));
    let Some(u) = unit else {
        let p = format.precision.unwrap_or(if (value - value.round()).abs() < 1e-9 { 0 } else { 2 });
        return Ok(number(value, p));
    };
    if dim.unify(u.dim).is_none() {
        return Err(format!("cannot show {} in {}", dim.name(), u.symbol));
    }
    let v = value / u.factor;
    let p = format.precision.unwrap_or(if u.name == "L" && v.abs() < 10.0 { 1 } else { u.decimals });
    let space = if u.symbol == "°" { "" } else { " " };
    Ok(format!("{}{space}{}", number(v, p), u.symbol))
}
