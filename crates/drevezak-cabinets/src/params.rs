//! Parameter schemas, and the `parameters!` macro that declares a typed parameter struct
//! and its schema from one list, so the two cannot drift apart.

use std::collections::BTreeMap;

use serde::Serialize;

/// Parameter values, SI, keyed by [`Param::key`].
pub type Values = BTreeMap<String, f64>;

/// One parameter, as the frontend shows it: the value displayed is the SI value × `scale`.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Param {
    pub key: &'static str,
    pub label: &'static str,
    pub group: &'static str,
    pub unit: &'static str,
    pub scale: f64,
    /// Display step: 1 mm, 0.5 L, … Integer parameters (counts) have step 1 and scale 1.
    pub step: f64,
    pub min: f64,
    pub max: f64,
    pub default: f64,
    pub help: &'static str,
}

/// A named parameter set.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Preset {
    pub name: &'static str,
    pub values: Values,
}

/// An enclosure type as the frontend sees it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Schema {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub params: Vec<Param>,
    pub presets: Vec<Preset>,
}

/// Display unit: symbol, scale from SI, step.
#[derive(Clone, Copy, Debug)]
pub enum Unit {
    Mm,
    Litre,
    Hz,
    Deg,
    Percent,
    Ratio,
    Count,
}

impl Unit {
    /// Returns (symbol, scale from SI, display step) of the unit.
    pub const fn display(self) -> (&'static str, f64, f64) {
        match self {
            Self::Mm => ("mm", 1e3, 1.0),
            Self::Litre => ("L", 1e3, 0.5),
            Self::Hz => ("Hz", 1.0, 0.1),
            Self::Deg => ("°", 1.0, 0.1),
            Self::Percent => ("%", 100.0, 1.0),
            Self::Ratio => ("", 1.0, 0.01),
            Self::Count => ("", 1.0, 1.0),
        }
    }
}

/// Declares `struct $name { pub field: f64, … }` with `Default`, `schema()`, `from_values()`
/// and `values()`. Each field reads `field: Unit [min, max] = default, "group", "label", "help";`
/// in SI.
macro_rules! parameters {
    ($(#[$meta:meta])* $name:ident {
        $($field:ident: $unit:ident [$min:expr, $max:expr] = $default:expr, $group:literal, $label:literal, $help:literal;)*
    }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct $name {
            $(pub $field: f64,)*
        }

        impl Default for $name {
            fn default() -> Self {
                Self { $($field: $default,)* }
            }
        }

        #[allow(dead_code)]
        impl $name {
            /// Returns the schema of every field, in declaration order.
            pub fn schema() -> Vec<$crate::params::Param> {
                vec![$({
                    let (unit, scale, step) = $crate::params::Unit::$unit.display();
                    $crate::params::Param {
                        key: stringify!($field), label: $label, group: $group, unit, scale, step,
                        min: $min, max: $max, default: $default, help: $help,
                    }
                },)*]
            }

            /// Reads the fields from `v`; a missing key takes its default.
            pub fn from_values(v: &$crate::params::Values) -> Self {
                let d = Self::default();
                Self { $($field: v.get(stringify!($field)).copied().unwrap_or(d.$field),)* }
            }

            /// Returns the fields as values.
            pub fn values(&self) -> $crate::params::Values {
                $crate::params::Values::from([$((stringify!($field).to_owned(), self.$field),)*])
            }
        }
    };
}

pub(crate) use parameters;

/// Returns a count parameter `x` rounded and kept ≥ 1.
pub fn count(x: f64) -> u32 {
    x.round().max(1.0) as u32
}
