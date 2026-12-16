//! Python bindings of drevezak-core, imported as `drevezak._solver`.
//!
//! Thin wrappers: every computation happens in drevezak-core. Arrays come back as new
//! NumPy arrays on each access; core errors become `ValueError`.

use drevezak_core as core;
use numpy::{Complex64, PyArray1, PyArray2};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;

fn value_error(e: core::Error) -> PyErr {
    PyValueError::new_err(e.to_string())
}

fn matrix<'py>(py: Python<'py>, rows: &[Vec<Complex64>]) -> Bound<'py, PyArray2<Complex64>> {
    PyArray2::from_vec2(py, rows).expect("every row spans all frequencies")
}

/// One driver's electromechanical parameters, in SI: re (Ω), le (H), bl (T·m), mms (kg),
/// cms (m/N), rms (N·s/m), sd (m²), xmax (m, one way), p_rated (W).
#[pyclass(frozen, get_all, eq, module = "drevezak._solver")]
#[derive(Clone, Copy, PartialEq)]
struct Driver {
    re: f64,
    le: f64,
    bl: f64,
    mms: f64,
    cms: f64,
    rms: f64,
    sd: f64,
    xmax: f64,
    p_rated: f64,
}

impl From<core::Driver> for Driver {
    fn from(d: core::Driver) -> Self {
        Self {
            re: d.re,
            le: d.le,
            bl: d.bl,
            mms: d.mms,
            cms: d.cms,
            rms: d.rms,
            sd: d.sd,
            xmax: d.xmax,
            p_rated: d.p_rated,
        }
    }
}

impl From<&Driver> for core::Driver {
    fn from(d: &Driver) -> Self {
        Self {
            re: d.re,
            le: d.le,
            bl: d.bl,
            mms: d.mms,
            cms: d.cms,
            rms: d.rms,
            sd: d.sd,
            xmax: d.xmax,
            p_rated: d.p_rated,
        }
    }
}

#[pymethods]
impl Driver {
    #[new]
    #[pyo3(signature = (*, re, le, bl, mms, cms, rms, sd, xmax, p_rated))]
    #[allow(clippy::too_many_arguments)]
    fn new(re: f64, le: f64, bl: f64, mms: f64, cms: f64, rms: f64, sd: f64, xmax: f64, p_rated: f64) -> Self {
        Self { re, le, bl, mms, cms, rms, sd, xmax, p_rated }
    }

    /// Returns the driver that reproduces datasheet values fs (Hz), re (Ω), le (H), qes,
    /// qms, vas (m³), sd (m²), xmax (m) and p_rated (W) in air of density `rho` and sound
    /// speed `c`.
    #[staticmethod]
    #[pyo3(signature = (*, fs, re, le, qes, qms, vas, sd, xmax, p_rated, rho = 1.205, c = 343.0))]
    #[allow(clippy::too_many_arguments)]
    fn from_thiele_small(
        fs: f64,
        re: f64,
        le: f64,
        qes: f64,
        qms: f64,
        vas: f64,
        sd: f64,
        xmax: f64,
        p_rated: f64,
        rho: f64,
        c: f64,
    ) -> Self {
        core::ThieleSmall { fs, re, le, qes, qms, vas, sd, xmax, p_rated }.to_driver(&core::Air { rho, c }).into()
    }

    fn __repr__(&self) -> String {
        format!(
            "Driver(re={}, le={}, bl={}, mms={}, cms={}, rms={}, sd={}, xmax={}, p_rated={})",
            self.re, self.le, self.bl, self.mms, self.cms, self.rms, self.sd, self.xmax, self.p_rated
        )
    }
}

/// An acoustic network: create nodes with `node()`, join them with elements, then `solve()`.
///
/// Node 0 (`GROUND`) is the ambient air. Each element method returns the element's index,
/// which `Solution.flow`, `current` and `excursion` use. SI units.
#[pyclass(module = "drevezak._solver")]
struct Network(core::Network);

#[pymethods]
impl Network {
    #[new]
    #[pyo3(signature = (*, rho = 1.205, c = 343.0))]
    fn new(rho: f64, c: f64) -> Self {
        Self(core::Network::new(core::Air { rho, c }))
    }

    /// Adds a node and returns its index.
    fn node(&mut self) -> usize {
        self.0.node()
    }

    /// Number of nodes, ground included.
    #[getter]
    fn node_count(&self) -> usize {
        self.0.node_count()
    }

    /// Number of elements.
    fn __len__(&self) -> usize {
        self.0.elements().len()
    }

    /// Closed volume `volume` (m³) at `node`. Flow: into the volume.
    fn chamber(&mut self, node: usize, volume: f64) -> PyResult<usize> {
        self.add(core::Element::Chamber { node, volume })
    }

    /// Series branch from `a` to `b`: resistance (Pa·s/m³) + mass (kg/m⁴) + compliance
    /// (m³/Pa; None for none). Flow: from `a` to `b`.
    #[pyo3(signature = (a, b, *, resistance = 0.0, mass = 0.0, compliance = None))]
    fn branch(&mut self, a: usize, b: usize, resistance: f64, mass: f64, compliance: Option<f64>) -> PyResult<usize> {
        self.add(core::Element::Branch { a, b, resistance, mass, compliance })
    }

    /// Lossless duct from `a` to `b`. Flow: out of end `b`.
    fn duct(&mut self, a: usize, b: usize, area: f64, length: f64) -> PyResult<usize> {
        self.add(core::Element::Duct { a, b, area, length })
    }

    /// Segment whose area goes linearly from `area_a` at `a` to `area_b` at `b` (Par horn).
    /// Flow: out of end `b`.
    fn par(&mut self, a: usize, b: usize, area_a: f64, area_b: f64, length: f64) -> PyResult<usize> {
        self.add(core::Element::Par { a, b, area_a, area_b, length })
    }

    /// `count` identical openings of total area `area` at `node`, radiating into
    /// half-space: flanged circles, or rectangles `side` (m) across if given. `name` (unique,
    /// not "combined") labels its curves. Flow: out of the cabinet.
    #[pyo3(signature = (node, area, name, count = 1, side = None))]
    fn radiator(&mut self, node: usize, area: f64, name: String, count: u32, side: Option<f64>) -> PyResult<usize> {
        if name == "combined" {
            return Err(PyValueError::new_err("\"combined\" is reserved for the sum of all radiators"));
        }
        self.add(core::Element::Radiator { node, area, count, side, name })
    }

    /// `count` drivers `driver` wired in parallel, cone front facing `front`, rear facing
    /// `rear`. Flow: cone volume velocity, into `front`.
    #[pyo3(signature = (driver, front, rear, count = 1))]
    fn driver(&mut self, driver: PyRef<'_, Driver>, front: usize, rear: usize, count: u32) -> PyResult<usize> {
        self.add(core::Element::Driver { front, rear, driver: (&*driver).into(), count })
    }

    /// Solves over `freqs` (Hz: > 0, strictly increasing) with every driver at `eg` volts
    /// rms. Releases the GIL while it runs.
    fn solve(&self, py: Python<'_>, freqs: Vec<f64>, eg: f64) -> PyResult<Solution> {
        let net = &self.0;
        py.detach(|| net.solve(&freqs, eg)).map(Solution).map_err(value_error)
    }
}

impl Network {
    fn add(&mut self, element: core::Element) -> PyResult<usize> {
        self.0.add(element).map_err(value_error)
    }
}

/// Pressures and flows of a solved network (rms, SI).
#[pyclass(frozen, module = "drevezak._solver")]
struct Solution(core::Solution);

#[pymethods]
impl Solution {
    #[getter]
    fn freqs<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<f64>> {
        PyArray1::from_slice(py, &self.0.freqs)
    }

    /// Pressure (Pa) at each node, shape (node_count, len(freqs)). Row 0 is ground.
    #[getter]
    fn pressure<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray2<Complex64>> {
        matrix(py, &self.0.pressure)
    }

    /// Flow (m³/s) of each element, shape (number of elements, len(freqs)), in the
    /// direction the element's method documents.
    #[getter]
    fn flow<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray2<Complex64>> {
        matrix(py, &self.0.flow)
    }

    /// Electrical impedance (Ω) the amplifier sees: drive voltage over the total current.
    #[getter]
    fn impedance<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<Complex64>> {
        PyArray1::from_vec(py, self.0.impedance())
    }

    /// Total voice-coil current (A) of driver element `element`.
    fn current<'py>(&self, py: Python<'py>, element: usize) -> PyResult<Bound<'py, PyArray1<Complex64>>> {
        let c = self
            .0
            .current(element)
            .ok_or_else(|| PyValueError::new_err(format!("element {element} is not a driver")))?;
        Ok(PyArray1::from_vec(py, c))
    }

    /// Peak cone excursion (m) of driver element `element`.
    fn excursion<'py>(&self, py: Python<'py>, element: usize) -> PyResult<Bound<'py, PyArray1<f64>>> {
        let x = self
            .0
            .excursion(element)
            .ok_or_else(|| PyValueError::new_err(format!("element {element} is not a driver")))?;
        Ok(PyArray1::from_vec(py, x))
    }

    /// Returns the display-ready curves (dB, °, ms, Ω, mm, m/s).
    fn charts(&self, py: Python<'_>) -> PyResult<Charts> {
        Charts::new(py, core::Charts::new(&self.0))
    }
}

/// Display-ready curves, laid out like the prototypes' `Charts`.
///
/// spl, power: dB at 1 m in half-space, keyed "combined" then each radiator name.
/// air_velocity: m/s rms per radiator. max_spl: "Xmax limit" and "Thermal limit" (dB).
/// excursion: mm peak, one array per driver element. phase (°), group_delay (ms),
/// impedance (Ω, complex).
#[pyclass(frozen, get_all, module = "drevezak._solver")]
struct Charts {
    spl: Py<PyDict>,
    power: Py<PyDict>,
    phase: Py<PyArray1<f64>>,
    group_delay: Py<PyArray1<f64>>,
    impedance: Py<PyArray1<Complex64>>,
    excursion: Vec<Py<PyArray1<f64>>>,
    air_velocity: Py<PyDict>,
    max_spl: Py<PyDict>,
}

impl Charts {
    fn new(py: Python<'_>, c: core::Charts) -> PyResult<Self> {
        let arr = |v: Vec<f64>| PyArray1::from_vec(py, v).unbind();
        let (spl, power, air_velocity, max_spl) = (PyDict::new(py), PyDict::new(py), PyDict::new(py), PyDict::new(py));
        spl.set_item("combined", arr(c.spl))?;
        power.set_item("combined", arr(c.power))?;
        for o in c.outlets {
            spl.set_item(&o.name, arr(o.spl))?;
            power.set_item(&o.name, arr(o.power))?;
            air_velocity.set_item(&o.name, arr(o.air_velocity))?;
        }
        max_spl.set_item("Xmax limit", arr(c.xmax_limit))?;
        max_spl.set_item("Thermal limit", arr(c.thermal_limit))?;
        Ok(Self {
            spl: spl.unbind(),
            power: power.unbind(),
            phase: arr(c.phase),
            group_delay: arr(c.group_delay),
            impedance: PyArray1::from_vec(py, c.impedance).unbind(),
            excursion: c.excursion.into_iter().map(arr).collect(),
            air_velocity: air_velocity.unbind(),
            max_spl: max_spl.unbind(),
        })
    }
}

#[pymodule]
mod _solver {
    #[pymodule_export]
    use super::{Charts, Driver, Network, Solution};

    #[pymodule_export]
    const GROUND: usize = drevezak_core::GROUND;
}
