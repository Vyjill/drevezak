//! WebAssembly bindings of drevezak-core, for the web / Tauri frontend.
//!
//! Stateless: the frontend describes a cabinet as a plain `NetworkSpec` object, with
//! nodes named by strings ("ground" is the ambient air), and gets plain objects of
//! `Float64Array`s back. Nothing stays allocated on the WASM side between calls, so
//! solving on every slider move leaks nothing. The TypeScript types are in `TS_TYPES`
//! and end up in `drevezak_wasm.d.ts`. Errors are thrown as JS `Error`s.

use std::collections::HashMap;

use drevezak_core::{self as core, Complex64};
use js_sys::{Array, Float64Array, Object, Reflect};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(typescript_custom_section)]
const TS_TYPES: &str = r#"
/** Node name. "ground" is the ambient air (pressure 0). */
export type NodeName = string;

/** Air density (kg/m³) and speed of sound (m/s). Default: 1.205, 343. */
export interface Air { rho: number; c: number }

/** One driver, SI: re Ω, le H, bl T·m, mms kg, cms m/N, rms N·s/m, sd m², xmax m (one way), pRated W. */
export interface DriverParams {
  re: number; le: number; bl: number; mms: number; cms: number; rms: number;
  sd: number; xmax: number; pRated: number;
}

/** Datasheet values, SI: fs Hz, re Ω, le H, vas m³, sd m², xmax m, pRated W. */
export interface ThieleSmall {
  fs: number; re: number; le: number; qes: number; qms: number; vas: number;
  sd: number; xmax: number; pRated: number;
}

/**
 * A network element, SI units. Each carries one flow (m³/s):
 * chamber: into the volume; branch: a → b; duct, par: out of b;
 * radiator: out of the cabinet; driver: cone volume velocity, into front.
 */
export type Element =
  | { type: "chamber"; node: NodeName; volume: number }
  | { type: "branch"; a: NodeName; b: NodeName; resistance?: number; mass?: number; compliance?: number }
  | { type: "duct"; a: NodeName; b: NodeName; area: number; length: number }
  | { type: "par"; a: NodeName; b: NodeName; areaA: number; areaB: number; length: number }
  | { type: "radiator"; node: NodeName; area: number; name: string; count?: number }
  | { type: "driver"; front: NodeName; rear: NodeName; driver: DriverParams; count?: number };

export interface NetworkSpec { air?: Air; elements: Element[] }

export interface ComplexArray { re: Float64Array; im: Float64Array }

/** Rms, SI. pressure: Pa per node (ground excluded); flow: m³/s per element, in spec order. */
export interface Solution {
  freqs: Float64Array;
  pressure: Record<NodeName, ComplexArray>;
  flow: ComplexArray[];
}

/** Curves of one radiator: spl and power in dB, airVelocity in m/s rms. */
export interface OutletCurves { name: string; spl: Float64Array; power: Float64Array; airVelocity: Float64Array }

/**
 * Display-ready curves. spl, power, limits: dB at 1 m in half-space. phase, impedancePhase: °.
 * groupDelay: ms. impedance: |Z| in Ω, as the amplifier sees the whole network.
 * excursion: mm peak, one array per driver element, in spec order.
 */
export interface Charts {
  freqs: Float64Array;
  spl: Float64Array;
  power: Float64Array;
  phase: Float64Array;
  groupDelay: Float64Array;
  impedance: Float64Array;
  impedancePhase: Float64Array;
  outlets: OutletCurves[];
  excursion: Float64Array[];
  xmaxLimit: Float64Array;
  thermalLimit: Float64Array;
}
"#;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NetworkSpec {
    #[serde(default)]
    air: Option<AirSpec>,
    elements: Vec<ElementSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AirSpec {
    rho: f64,
    c: f64,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DriverParams {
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

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ThieleSmall {
    fs: f64,
    re: f64,
    le: f64,
    qes: f64,
    qms: f64,
    vas: f64,
    sd: f64,
    xmax: f64,
    p_rated: f64,
}

fn one() -> u32 {
    1
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", rename_all_fields = "camelCase", deny_unknown_fields)]
enum ElementSpec {
    Chamber {
        node: String,
        volume: f64,
    },
    Branch {
        a: String,
        b: String,
        #[serde(default)]
        resistance: f64,
        #[serde(default)]
        mass: f64,
        #[serde(default)]
        compliance: Option<f64>,
    },
    Duct {
        a: String,
        b: String,
        area: f64,
        length: f64,
    },
    Par {
        a: String,
        b: String,
        area_a: f64,
        area_b: f64,
        length: f64,
    },
    Radiator {
        node: String,
        area: f64,
        name: String,
        #[serde(default = "one")]
        count: u32,
    },
    Driver {
        front: String,
        rear: String,
        driver: DriverParams,
        #[serde(default = "one")]
        count: u32,
    },
}

impl From<AirSpec> for core::Air {
    fn from(a: AirSpec) -> Self {
        Self { rho: a.rho, c: a.c }
    }
}

impl From<DriverParams> for core::Driver {
    fn from(d: DriverParams) -> Self {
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

impl From<core::Driver> for DriverParams {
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

fn js_error(e: impl std::fmt::Display) -> JsError {
    JsError::new(&e.to_string())
}

/// Node names in order of first use; index = node in the core network.
struct Nodes(HashMap<String, core::Node>, Vec<String>);

impl Nodes {
    fn new() -> Self {
        Self(HashMap::from([("ground".to_owned(), core::GROUND)]), vec!["ground".to_owned()])
    }

    /// Returns the node named `name`, adding it to `net` on first use.
    fn get(&mut self, net: &mut core::Network, name: String) -> core::Node {
        *self.0.entry(name).or_insert_with_key(|k| {
            self.1.push(k.clone());
            net.node()
        })
    }
}

/// Builds the core network `spec` describes. Returns it with its node names, indexed by node.
fn build(spec: JsValue) -> Result<(core::Network, Vec<String>), JsError> {
    let spec: NetworkSpec = serde_wasm_bindgen::from_value(spec).map_err(js_error)?;
    let mut net = core::Network::new(spec.air.map_or_else(core::Air::default, Into::into));
    let mut nodes = Nodes::new();
    for (i, e) in spec.elements.into_iter().enumerate() {
        let mut n = |name| nodes.get(&mut net, name);
        let element = match e {
            ElementSpec::Chamber { node, volume } => core::Element::Chamber { node: n(node), volume },
            ElementSpec::Branch { a, b, resistance, mass, compliance } => {
                core::Element::Branch { a: n(a), b: n(b), resistance, mass, compliance }
            }
            ElementSpec::Duct { a, b, area, length } => core::Element::Duct { a: n(a), b: n(b), area, length },
            ElementSpec::Par { a, b, area_a, area_b, length } => {
                core::Element::Par { a: n(a), b: n(b), area_a, area_b, length }
            }
            ElementSpec::Radiator { node, area, name, count } => {
                core::Element::Radiator { node: n(node), area, count, name }
            }
            ElementSpec::Driver { front, rear, driver, count } => {
                core::Element::Driver { front: n(front), rear: n(rear), driver: driver.into(), count }
            }
        };
        net.add(element).map_err(|err| JsError::new(&format!("element {i}: {err}")))?;
    }
    Ok((net, nodes.1))
}

fn set(obj: &Object, key: &str, value: impl Into<JsValue>) {
    Reflect::set(obj, &key.into(), &value.into()).expect("a plain object accepts any property");
}

fn complex(v: &[Complex64]) -> Object {
    let obj = Object::new();
    set(&obj, "re", Float64Array::from(&v.iter().map(|z| z.re).collect::<Vec<_>>()[..]));
    set(&obj, "im", Float64Array::from(&v.iter().map(|z| z.im).collect::<Vec<_>>()[..]));
    obj
}

fn floats(v: &[f64]) -> Float64Array {
    Float64Array::from(v)
}

/// Returns the driver that reproduces datasheet values `ts` in `air` (default air if undefined).
#[wasm_bindgen(js_name = driverFromThieleSmall, unchecked_return_type = "DriverParams")]
pub fn driver_from_thiele_small(
    #[wasm_bindgen(unchecked_param_type = "ThieleSmall")] ts: JsValue,
    #[wasm_bindgen(unchecked_param_type = "Air | undefined")] air: JsValue,
) -> Result<JsValue, JsError> {
    let t: ThieleSmall = serde_wasm_bindgen::from_value(ts).map_err(js_error)?;
    let air: Option<AirSpec> = serde_wasm_bindgen::from_value(air).map_err(js_error)?;
    let ts = core::ThieleSmall {
        fs: t.fs,
        re: t.re,
        le: t.le,
        qes: t.qes,
        qms: t.qms,
        vas: t.vas,
        sd: t.sd,
        xmax: t.xmax,
        p_rated: t.p_rated,
    };
    let driver = ts.to_driver(&air.map_or_else(core::Air::default, Into::into));
    serde_wasm_bindgen::to_value(&DriverParams::from(driver)).map_err(js_error)
}

/// Returns `n` frequencies from `lo` to `hi` Hz, both included, evenly spaced on a log scale.
#[wasm_bindgen(js_name = logFrequencies)]
pub fn log_frequencies(lo: f64, hi: f64, n: usize) -> Vec<f64> {
    core::acoustics::log_frequencies(lo, hi, n)
}

/// Solves `spec` over `freqs` (Hz, > 0, strictly increasing) with every driver at `eg`
/// volts rms, and returns pressures and flows.
#[wasm_bindgen(unchecked_return_type = "Solution")]
pub fn solve(
    #[wasm_bindgen(unchecked_param_type = "NetworkSpec")] spec: JsValue,
    freqs: &[f64],
    eg: f64,
) -> Result<JsValue, JsError> {
    let (net, names) = build(spec)?;
    let s = net.solve(freqs, eg).map_err(js_error)?;
    let pressure = Object::new();
    for (name, p) in names.iter().zip(&s.pressure).skip(1) {
        set(&pressure, name, complex(p));
    }
    let out = Object::new();
    set(&out, "freqs", floats(freqs));
    set(&out, "pressure", pressure);
    set(&out, "flow", s.flow.iter().map(|f| complex(f)).collect::<Array>());
    Ok(out.into())
}

/// Solves `spec` over `freqs` (Hz, > 0, strictly increasing) with every driver at `eg`
/// volts rms, and returns the display-ready curves.
#[wasm_bindgen(unchecked_return_type = "Charts")]
pub fn charts(
    #[wasm_bindgen(unchecked_param_type = "NetworkSpec")] spec: JsValue,
    freqs: &[f64],
    eg: f64,
) -> Result<JsValue, JsError> {
    let (net, _) = build(spec)?;
    let c = core::Charts::new(&net.solve(freqs, eg).map_err(js_error)?);
    let outlets: Array = c
        .outlets
        .iter()
        .map(|o| {
            let obj = Object::new();
            set(&obj, "name", o.name.as_str());
            set(&obj, "spl", floats(&o.spl));
            set(&obj, "power", floats(&o.power));
            set(&obj, "airVelocity", floats(&o.air_velocity));
            obj
        })
        .collect();
    let out = Object::new();
    set(&out, "freqs", floats(freqs));
    set(&out, "spl", floats(&c.spl));
    set(&out, "power", floats(&c.power));
    set(&out, "phase", floats(&c.phase));
    set(&out, "groupDelay", floats(&c.group_delay));
    set(&out, "impedance", floats(&c.impedance.iter().map(|z| z.norm()).collect::<Vec<_>>()));
    set(&out, "impedancePhase", floats(&c.impedance.iter().map(|z| z.arg().to_degrees()).collect::<Vec<_>>()));
    set(&out, "outlets", outlets);
    set(&out, "excursion", c.excursion.iter().map(|x| floats(x)).collect::<Array>());
    set(&out, "xmaxLimit", floats(&c.xmax_limit));
    set(&out, "thermalLimit", floats(&c.thermal_limit));
    Ok(out.into())
}
