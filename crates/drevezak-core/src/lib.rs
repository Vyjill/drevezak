//! Frequency-domain solver for loudspeaker-cabinet acoustic networks.
//!
//! For whoever builds a cabinet on the solver or changes its physics. A cabinet is a
//! [`Network`]: nodes (acoustic pressures) joined by [`Element`]s, which are
//! - lumped: chambers, series R-M-C branches;
//! - distributed, solved exactly: lossless ducts, Par segments (area linear in length);
//! - radiators (flanged pistons into half-space) and drivers (Thiele-Small, `Le` as a
//!   plain inductor).
//!
//! [`Network::solve`] gives every pressure and flow over a frequency list;
//! [`Charts::new`] turns them into the curves the GUI plots; [`field`] adds up the
//! openings of several cabinets as point sources, for the stack view, and [`dsp`] gives
//! the responses of the high- and low-passes before each of them; [`room`] puts them in a
//! closed rectangular room instead. [`coupling`] solves several networks together, their
//! radiators loading each other through the air, from each one's [`Ports`].
//!
//! SI units everywhere except in [`Charts`]. Small-signal and lossless: no damping or
//! leakage unless modelled with a [`Element::Branch`], no port compression, no driver
//! non-linearity.
//!
//! ```
//! use drevezak_core::{Air, Charts, Element, Network, ThieleSmall};
//!
//! let air = Air::default();
//! let driver = ThieleSmall {
//!     fs: 33.0, re: 4.8, le: 1.8e-3, qes: 0.30, qms: 7.6,
//!     vas: 0.268, sd: 0.122, xmax: 9e-3, p_rated: 900.0,
//! }.to_driver(&air);
//!
//! // Sealed box: the cone front radiates, the rear loads 150 L.
//! let mut net = Network::new(air);
//! let (front, rear) = (net.node(), net.node());
//! net.add(Element::Driver { front, rear, driver, count: 1 })?;
//! net.add(Element::Radiator { node: front, area: driver.sd, count: 1, side: None, name: "cone".into() })?;
//! net.add(Element::Chamber { node: rear, volume: 0.150 })?;
//!
//! let freqs = drevezak_core::acoustics::log_frequencies(10.0, 500.0, 200);
//! let charts = Charts::new(&net.solve(&freqs, 2.83)?);
//! assert_eq!(charts.outlets[0].name, "cone");
//! # Ok::<(), drevezak_core::Error>(())
//! ```

pub mod acoustics;
pub mod charts;
pub mod coupling;
pub mod driver;
pub mod dsp;
pub mod field;
mod linalg;
pub mod network;
pub mod room;
pub mod special;

pub use acoustics::Air;
pub use charts::{Charts, OutletCurves};
pub use driver::{Driver, ThieleSmall};
pub use network::{Element, Error, GROUND, Network, Node, Ports, Solution};
pub use num_complex::Complex64;
