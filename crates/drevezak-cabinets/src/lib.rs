//! Enclosure types for drevezak: everything between "the user set these dimensions" and
//! "the solver gets this network".
//!
//! For the GUI and its bindings. Each [`Enclosure`] turns a parameter set, a driver, a drive
//! and losses into a [`Build`]: the network spec to solve, the section to draw, the drag
//! handles, read-outs and warnings. [`Enclosure::drag`] maps a handle move back onto the
//! parameters. All values are SI; [`Param::scale`] converts to the unit shown.
//!
//! - Classic types ([`Sealed`], [`Vented`], [`Bandpass4`], [`Bandpass6`]) are volume-first:
//!   net litres and tunings in, dimensions out of adjustable proportions.
//! - Custom types ([`X1`], [`Mirrored`], [`Mtb`], [`F1`]) are dimension-first, ported from the
//!   numpy prototypes in `prototypes/` and tested against them.

mod build;
mod classic;
mod driver;
mod geometry;
mod params;
pub mod spec;
mod wedge;
mod x1;

#[cfg(test)]
mod tests;

pub use build::{Build, Drive, DriveMode, Handle, HandleAxis, Losses, Mount, Readout, Section, Shape, ShapeKind, Text};
pub use classic::{Bandpass4, Bandpass6, Sealed, Vented};
pub use driver::{DriverSpec, builtin_drivers};
pub use params::{Param, Preset, Schema, Values};
pub use spec::{AirSpec, DriverParams, ElementSpec, NetworkSpec};
pub use wedge::{F1, Mirrored, Mtb};
pub use x1::X1;

/// An enclosure type: its parameters, how to build it, and how its drag handles move it.
pub trait Enclosure: Sync {
    /// Returns the type's id, name, description, parameters and presets.
    fn schema(&self) -> Schema;

    /// Builds the enclosure from `values` (SI, keyed like the schema; missing keys take their
    /// defaults) holding `driver`, for the whole array of `drive.cabinets` cabinets.
    /// `losses` adds leakage and vent-loss resistances. Never fails: a part that does not fit
    /// gives a warning, and volumes and areas are floored so the network stays solvable.
    fn build(&self, values: &Values, driver: &DriverSpec, drive: &Drive, losses: &Losses) -> Build;

    /// Returns `values` with handle `handle` moved to (`x`, `y`) in section coordinates.
    /// Moves every parameter the handle controls, clamped to keep the geometry valid.
    /// An unknown `handle` returns `values` unchanged.
    fn drag(&self, handle: &str, x: f64, y: f64, values: &Values, driver: &DriverSpec) -> Values;
}

/// Every enclosure type, in menu order.
pub fn enclosures() -> [&'static dyn Enclosure; 8] {
    [&Sealed, &Vented, &Bandpass4, &Bandpass6, &X1, &Mirrored, &Mtb, &F1]
}

/// Returns the enclosure type whose schema id is `id`, if any.
pub fn find(id: &str) -> Option<&'static dyn Enclosure> {
    enclosures().into_iter().find(|e| e.schema().id == id)
}
