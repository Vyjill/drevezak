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
//! - [`Rlh`], the folded rear-loaded horn, [`Tapped`], the folded tapped horn, and
//!   [`Paraflex`], the split-path paraflex, are dimension-first too, with no prototype behind
//!   them.

mod build;
mod classic;
mod driver;
pub mod geometry;
mod paraflex;
mod params;
mod rlh;
pub mod spec;
pub mod stack;
mod tapped;
mod wedge;
mod x1;

#[cfg(test)]
mod reference;
#[cfg(test)]
mod tests;

pub use build::{
    Build, Drive, DriveMode, Front, Handle, HandleAxis, Losses, Mount, Net, Readout, Section, Shape, ShapeKind, Text,
    Vent,
};
pub use build::{INNER_END, OUTER_END, drive_readout, line_tuning, vent_length};
pub use classic::{Bandpass4, Bandpass6, Sealed, Vented};
pub use driver::{DriverSpec, Mounting, builtin_drivers};
pub use paraflex::Paraflex;
pub use params::{Param, Preset, Schema, Values};
pub use rlh::Rlh;
pub use spec::{AirSpec, DriverParams, ElementSpec, NetworkSpec};
pub use tapped::Tapped;
pub use wedge::{F1, Mirrored, Mtb, sealed_resonance};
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
pub fn enclosures() -> [&'static dyn Enclosure; 11] {
    [&Sealed, &Vented, &Bandpass4, &Bandpass6, &Rlh, &Tapped, &Paraflex, &X1, &Mirrored, &Mtb, &F1]
}

/// Returns the enclosure type whose schema id is `id`, if any.
pub fn find(id: &str) -> Option<&'static dyn Enclosure> {
    enclosures().into_iter().find(|e| e.schema().id == id)
}
