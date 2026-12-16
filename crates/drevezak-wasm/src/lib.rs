//! WebAssembly bindings of drevezak-core, drevezak-cabinets and drevezak-lang, for the web /
//! Tauri frontend.
//!
//! The stack view's calls (`stackCabinets`, `stackField`, `stackResponse`) build every
//! design through the language, the built-in types through their ports: only the language
//! places a cabinet's openings.
//!
//! Stateless: the frontend sends plain objects (a `Project`, or a `NetworkSpec` with nodes
//! named by strings, "ground" being the ambient air) and gets plain objects of
//! `Float64Array`s back. Nothing stays allocated on the WASM side between calls, so
//! evaluating on every slider move leaks nothing. The TypeScript types are in `TS_TYPES`
//! and end up in `drevezak_wasm.d.ts`. Errors are thrown as JS `Error`s.

use drevezak_cabinets::stack::{Cabinet, Design, Placement, Reduced, coupled, frame, sources};
use drevezak_cabinets::{
    self as cabinets, AirSpec, Build, Drive, DriverParams, DriverSpec, Losses, NetworkSpec, Values,
};
use drevezak_core::coupling::Around;
use drevezak_core::field::{self, Ground, Source};
use drevezak_core::room::Room;
use drevezak_core::{self as core, Complex64};
use js_sys::{Array, Float64Array, Object, Reflect};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(typescript_custom_section)]
const TS_TYPES: &str = r#"
/** Node name. "ground" is the ambient air (pressure 0). */
export type NodeName = string;

/** How `smooth` averages a curve: N for 1/N octave, or REW's psychoacoustic or ERB smoothing. */
export type Smoothing = number | "psychoacoustic" | "erb";

/** `smoothPhase`'s result: phase in degrees, group delay in ms. */
export interface SmoothedPhase { phase: Float64Array; groupDelay: Float64Array }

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
export type Element = (
  | { type: "chamber"; node: NodeName; volume: number }
  | { type: "branch"; a: NodeName; b: NodeName; resistance?: number; mass?: number; compliance?: number }
  | { type: "duct"; a: NodeName; b: NodeName; area: number; length: number }
  | { type: "par"; a: NodeName; b: NodeName; areaA: number; areaB: number; length: number }
  | { type: "radiator"; node: NodeName; area: number; name: string; count?: number;
      /** Rectangles this high (m), across the way packed cabinets join them; else circles. */
      side?: number;
      /** Its openings, one cabinet's: section x, y and z along the extrusion (m). */
      at?: [number, number, number][] }
  | { type: "driver"; front: NodeName; rear: NodeName; driver: DriverParams; count?: number }
) & {
  /** Names the element in the acoustic diagram; the solver ignores it. */
  label?: string;
  /** The part of the cabinet it models, e.g. "rear_chamber": the shapes and mounts of that part draw it. */
  part?: string;
};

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

/** A driver as datasheets give it; keys and units as in the prototypes' drivers.json. */
export interface DriverSpec {
  name: string;
  /** Hz */ Fs: number; /** Ω */ Re: number; /** mH */ Le: number; Qes: number; Qms: number;
  /** L */ Vas: number; /** cm² */ Sd: number; /** mm, one way */ Xmax: number; /** W */ Pe: number;
  /** mm */ cutout: number; /** mm behind the baffle */ depth: number; /** L */ displacement: number;
  note?: string;
}

/** What is wrong with a driver spec (empty if valid), and values derived from it. */
export interface DriverInfo { problems: string[]; derived: Readout[] }

/** One parameter: the value shown is the SI value × scale, in unit. */
export interface Param {
  key: string; label: string; group: string; unit: string; scale: number; step: number;
  min: number; max: number; default: number; help: string;
}
export type Values = Record<string, number>;
export interface Preset { name: string; values: Values }
export interface Schema { id: string; name: string; description: string; params: Param[]; presets: Preset[] }

export interface Drive { mode: "volts" | "watts"; level: number; cabinets: number }
/** Small's leakage and vent-loss Q; null leaves the loss out. */
export interface Losses { ql: number | null; qp: number | null }
export interface FrequencyRange { min: number; max: number; points: number }

/** What evaluate and drag need. Other fields (snapshots, version, …) are ignored. */
export interface Project {
  enclosure: string;
  /** An enclosure written in the description language: used instead of the built-in type. */
  source?: string;
  values: Values;
  driver: DriverSpec;
  /** Default: 2.83 V into one cabinet. */
  drive?: Drive;
  /** Default: Ql 7, Qp 100. */
  losses?: Losses;
  frequencies: FrequencyRange;
}

export type Point = [number, number];
/**
 * Where the cabinet's front is in its section: right or left (y up), up or down (seen from
 * above, z up), out (seen from the front, y up).
 */
export type Front = "right" | "left" | "up" | "down" | "out";
export type ShapeKind = "front" | "rear" | "port" | "panel" | "wall" | "basket" | "magnet" | "cone";
/** Air and driver parts are polygons; panels and walls are polylines of the section's thickness. */
export interface Shape { kind: ShapeKind; points: Point[]; warn?: boolean; behind?: boolean; z?: Point[]; part?: string }
/** anchor: the point of the text box placed at `at`, [0, 0] top left, [0.5, 1] bottom middle. */
export interface Text { text: string; at: Point; anchor: Point }
export interface Mount { centre: Point; normal: Point; cutout: number; depth: number; z: number[]; part?: string }
/** A cabinet section, SI, y up. The 3D view extrudes it by depth along z. bounds: x0, y0, x1, y1. */
export interface Section {
  view: string; shapes: Shape[]; texts: Text[]; mounts: Mount[];
  thickness: number; depth: number; bounds: [number, number, number, number];
  /** A top view: the extrusion (z) is the height. */
  plan?: boolean;
  front: Front;
}
export interface Handle { id: string; at: Point; axis: "free" | "horizontal" | "vertical"; help: string }
export interface Readout { label: string; value: string }

/**
 * Everything the frontend shows for a project. charts.impedance is per amplifier channel
 * (one cabinet); error is set, and charts null, when the network cannot be solved. A source
 * with errors gives an empty build and its first error in error; analyze locates them all.
 */
export interface Evaluation {
  network: NetworkSpec;
  voltage: number;
  section: Section;
  handles: Handle[];
  readouts: Readout[];
  warnings: string[];
  charts: Charts | null;
  error: string | null;
}

/**
 * A cabinet of a stack: its design (an index into the designs), and where it is, in metres in
 * the stack's frame: X to the right seen from the front, Y up from the ground, Z forward.
 * x, y: the bottom-left corner of its box seen from the front; setback: how far behind Z = 0
 * its frontmost face is; reversed: turned round to face backwards (its back panel then sits at
 * the setback); rotation: quarter turns clockwise seen from the front, after turning round
 * (1 or 3 lay it on its side; 0 when left out); highpass, lowpass: the filters before its
 * amplifier, none when null or left out; muted: undriven, still loaded by other cabinets when coupled.
 */
export interface Placement {
  design: number; x: number; y: number; setback: number; reversed: boolean; rotation?: number;
  highpass?: Filter | null; lowpass?: Filter | null; muted?: boolean;
}
/**
 * A high- or low-pass, as its analog prototype: order 1 to 8 (6 dB per octave each; 2, 4, 6
 * or 8 for a Linkwitz–Riley), corner frequency in Hz.
 */
export interface Filter { kind: "butterworth" | "linkwitz-riley"; order: number; frequency: number }
/**
 * An opening of a cabinet, in the cabinet's frame (m): x from its left edge seen from the
 * front, y up from its bottom, z forward from its front face (≤ 0). placed: false when the
 * enclosure gives no position, and the opening sits at the front face's centre.
 */
export interface CabinetOpening { name: string; at: [number, number, number]; placed: boolean }
/**
 * A design as a stack sees it: outer width, height and depth (m), its openings, and its
 * section; error, and no section, if it does not build. frame: the map from the section's
 * coordinates to the cabinet's frame, three rows of four (across, up, forward), row-major:
 * cabinet coordinate k of section point p is frame[4k]·p[0] + frame[4k+1]·p[1] +
 * frame[4k+2]·p[2] + frame[4k+3], z running along the extrusion.
 */
export interface StackCabinet {
  size: [number, number, number]; openings: CabinetOpening[];
  section: Section | null; frame: Float64Array | null; error: string | null;
}
/** Where the stack plays: over a rigid ground (the plane y = 0), in free field, or in a room. */
export type Ground = "rigid" | "none" | RoomBox;
/**
 * A closed rectangular room (m): from x[0] to x[1] across, z[0] to z[1] forward, 0 to height
 * up, in its own frame: the stack frame turned by rotation (°, clockwise seen from above, 0
 * when left out) about the vertical through the stack frame's origin. absorption: each
 * surface's absorption coefficient, 0 to 1; front is the wall at z[0], left the one at x[0].
 */
export interface RoomBox {
  x: [number, number]; z: [number, number]; height: number; rotation?: number;
  absorption: { floor: number; ceiling: number; left: number; right: number; front: number; back: number };
}
/**
 * What a room does: volume (m³), Sabine's reverberation time (s; Infinity with rigid walls)
 * and the Schroeder frequency (Hz), above which its modes overlap.
 */
export interface RoomAcoustics { volume: number; reverberation: number; schroeder: number }
/**
 * The map's plane: frequency (Hz), height (m), and its grid: nx × nz cells over x[0]..x[1]
 * across and z[0]..z[1] forward (m). In a room, the grid is in the room's own frame, and
 * cells outside it are NaN.
 */
/** coupled: every opening loads every other one, outdoors or in a room (see stackResponse). */
export interface FieldPlane {
  frequency: number; height: number; ground: Ground;
  x: [number, number]; z: [number, number]; nx: number; nz: number; coupled?: boolean;
}
/**
 * The map: spl in dB per cell, nz rows of nx, from (x[0], z[0]); top, the highest level
 * farther than 1 m from every source. sources: each opening in the stack frame, with the
 * index of its placement; footprints: each placement seen from above, X0, Z0, X1, Z1.
 * Cabinets whose design does not build or solve are left out.
 */
export interface FieldMap {
  spl: Float32Array;
  top: number;
  sources: { at: [number, number, number]; cabinet: number }[];
  footprints: [number, number, number, number][];
}
/**
 * The stack heard at one point: SPL (dB), phase (°) and group delay (ms) per frequency. flight
 * (ms): the time sound takes from the nearest opening, taken out of phase and group delay.
 */
export interface PointResponse { unwrapped?: Float64Array; spl: Float64Array; phase: Float64Array; groupDelay: Float64Array; flight: number }
/** The stack heard at several points, over one set of frequencies (Hz). */
export interface StackResponse {
  freqs: Float64Array;
  points: PointResponse[];
  /** Loaded cabinets in coupled mode. Muted placements have no driven impedance. */
  cabinets: { placement: number; impedance: Float64Array | null; excursion: Float64Array[] }[];
}

/** A problem in an enclosure source; from and to are UTF-16 offsets, as editors count. */
export interface Diagnostic { from: number; to: number; severity: "error" | "warning"; message: string }
/** A declaration naming a part of the cabinet (an element, a named wall), from and to as in Diagnostic. */
export interface PartSpan { name: string; from: number; to: number }
/**
 * What analyze finds: the diagnostics, sorted; the schema if the parameters evaluate; the
 * declarations of the parts that elements, shapes and mounts name, in source order.
 */
export interface Analysis { diagnostics: Diagnostic[]; schema: Schema | null; parts: PartSpan[] }
export interface Template { name: string; source: string }

/** A completion. doc is the longer text, shown for the selected item; boost ranks it among equal matches. */
export interface CompletionItem {
  label: string;
  kind: "keyword" | "function" | "param" | "let" | "element" | "field" | "unit" | "argument" | "constant";
  detail: string;
  doc: string;
  boost: number;
}
/** The completions at a position; they replace the text from `from` (UTF-16) to it. */
export interface Completions { from: number; items: CompletionItem[] }
/** The call around a position: its arguments as shown (`per=…`), the one being typed, and docs. */
export interface SignatureHelp { name: string; args: string[]; active: number | null; doc: string; arg_doc: string | null }
/** The docs at a position: title is code (a signature, a declaration's first line); value the current value. */
export interface HoverDoc { from: number; to: number; title: string; doc: string; value: string | null }
"#;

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

fn js_error(e: impl std::fmt::Display) -> JsError {
    JsError::new(&e.to_string())
}

/// Builds the core network `spec` describes. Returns it with its node names, indexed by node.
fn build(spec: JsValue) -> Result<(core::Network, Vec<String>), JsError> {
    let spec: NetworkSpec = serde_wasm_bindgen::from_value(spec).map_err(js_error)?;
    spec.to_network().map_err(|e| JsError::new(&e))
}

/// Returns `value` as plain JS objects and arrays (maps as objects, not `Map`s).
fn to_js<T: Serialize>(value: &T) -> Result<JsValue, JsError> {
    value.serialize(&serde_wasm_bindgen::Serializer::new().serialize_maps_as_objects(true)).map_err(js_error)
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
    to_js(&DriverParams::from(driver))
}

/// Returns `n` frequencies from `lo` to `hi` Hz, both included, evenly spaced on a log scale.
#[wasm_bindgen(js_name = logFrequencies)]
pub fn log_frequencies(lo: f64, hi: f64, n: usize) -> Vec<f64> {
    core::acoustics::log_frequencies(lo, hi, n)
}

/// Returns `smoothing` (N for 1/N octave, N > 0, "psychoacoustic" or "erb") as the core's.
fn smoothing_of(smoothing: &JsValue) -> Result<core::charts::Smoothing, JsError> {
    match (smoothing.as_f64(), smoothing.as_string().as_deref()) {
        (Some(n), _) if n > 0.0 => Ok(core::charts::Smoothing::Octaves(1.0 / n)),
        (_, Some("psychoacoustic")) => Ok(core::charts::Smoothing::Psychoacoustic),
        (_, Some("erb")) => Ok(core::charts::Smoothing::Erb),
        _ => Err(JsError::new("smoothing is N > 0 (1/N octave), \"psychoacoustic\" or \"erb\"")),
    }
}

/// Returns curve `db` (dB of a pressure or a power, over `freqs`: Hz, increasing) smoothed by
/// `smoothing`: N for 1/N octave (N > 0), "psychoacoustic" or "erb". See `charts::smooth`.
#[wasm_bindgen]
pub fn smooth(
    freqs: &[f64],
    db: &[f64],
    #[wasm_bindgen(unchecked_param_type = "Smoothing")] smoothing: JsValue,
) -> Result<Vec<f64>, JsError> {
    Ok(core::charts::smooth(freqs, db, smoothing_of(&smoothing)?))
}

/// Returns phase `phase` (° over `freqs`) smoothed by `smoothing`, as `smooth` takes it, and its
/// group delay (ms): the unwrapped phase, so it keeps its turns. See `charts::smooth_phase`.
#[wasm_bindgen(js_name = smoothPhase, unchecked_return_type = "SmoothedPhase")]
pub fn smooth_phase(
    freqs: &[f64],
    phase: &[f64],
    #[wasm_bindgen(unchecked_param_type = "Smoothing")] smoothing: JsValue,
    unwrapped: Option<bool>,
) -> Result<JsValue, JsError> {
    let (phase, delay) = core::charts::fit_phase(freqs, phase, smoothing_of(&smoothing)?, unwrapped == Some(true));
    let out = Object::new();
    set(&out, "phase", floats(&phase));
    set(&out, "groupDelay", floats(&delay));
    Ok(out.into())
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
    Ok(charts_object(&core::Charts::new(&net.solve(freqs, eg).map_err(js_error)?), freqs, 1.0).into())
}

/// Returns charts `c` over `freqs` as a JS object, the impedance multiplied by `z_scale`.
fn charts_object(c: &core::Charts, freqs: &[f64], z_scale: f64) -> Object {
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
    set(&out, "impedance", floats(&c.impedance.iter().map(|z| z.norm() * z_scale).collect::<Vec<_>>()));
    set(&out, "impedancePhase", floats(&c.impedance.iter().map(|z| z.arg().to_degrees()).collect::<Vec<_>>()));
    set(&out, "outlets", outlets);
    set(&out, "excursion", c.excursion.iter().map(|x| floats(x)).collect::<Array>());
    set(&out, "xmaxLimit", floats(&c.xmax_limit));
    set(&out, "thermalLimit", floats(&c.thermal_limit));
    out
}

#[derive(Deserialize)]
struct FrequencyRange {
    min: f64,
    max: f64,
    points: usize,
}

/// The part of the frontend's project state the bindings need.
#[derive(Deserialize)]
struct Project {
    enclosure: String,
    #[serde(default)]
    source: Option<String>,
    values: Values,
    driver: DriverSpec,
    #[serde(default)]
    drive: Drive,
    #[serde(default)]
    losses: Losses,
    frequencies: FrequencyRange,
}

/// Reads project `p`, with its built-in enclosure type if it has no source.
fn project(p: JsValue) -> Result<(Project, Option<&'static dyn cabinets::Enclosure>), JsError> {
    let p: Project = serde_wasm_bindgen::from_value(p).map_err(js_error)?;
    if p.source.is_some() {
        return Ok((p, None));
    }
    let e = cabinets::find(&p.enclosure)
        .ok_or_else(|| JsError::new(&format!("unknown enclosure type {:?}", p.enclosure)))?;
    Ok((p, Some(e)))
}

/// Returns the UTF-16 offset of byte `byte` of `src`.
fn utf16(src: &str, byte: usize) -> usize {
    src[..byte.min(src.len())].encode_utf16().count()
}

/// Checks enclosure source `source` as it is typed: its diagnostics, located, and its schema.
#[wasm_bindgen(unchecked_return_type = "Analysis")]
pub fn analyze(source: &str) -> Result<JsValue, JsError> {
    let a = drevezak_lang::analyze(source);
    let diagnostics = Array::new();
    for d in &a.diagnostics {
        let o = Object::new();
        set(&o, "from", utf16(source, d.span.start) as f64);
        set(&o, "to", utf16(source, d.span.end) as f64);
        set(&o, "severity", if d.is_error() { "error" } else { "warning" });
        set(&o, "message", d.message.as_str());
        diagnostics.push(&o);
    }
    let parts = Array::new();
    for p in &a.parts {
        let o = Object::new();
        set(&o, "name", p.name.as_str());
        set(&o, "from", utf16(source, p.span.start) as f64);
        set(&o, "to", utf16(source, p.span.end) as f64);
        parts.push(&o);
    }
    let out = Object::new();
    set(&out, "diagnostics", diagnostics);
    set(&out, "parts", parts);
    set(
        &out,
        "schema",
        match &a.schema {
            Some(s) => to_js(s)?,
            None => JsValue::NULL,
        },
    );
    Ok(out.into())
}

/// Returns the byte offset of UTF-16 offset `pos` of `src`.
fn byte(src: &str, pos: f64) -> usize {
    let want = pos.max(0.0) as usize;
    let mut units = 0;
    for (i, c) in src.char_indices() {
        if units >= want {
            return i;
        }
        units += c.len_utf16();
    }
    src.len()
}

/// Reads project `p` for the editor services: it and its source.
fn sourced(p: JsValue) -> Result<(Project, String), JsError> {
    let (p, _) = project(p)?;
    let src = p.source.clone().ok_or_else(|| JsError::new("the editor services need a project with a source"))?;
    Ok((p, src))
}

/// Returns the completions at UTF-16 offset `pos` of `project`'s source, with the values the
/// project's parameters and driver give.
#[wasm_bindgen(unchecked_return_type = "Completions")]
pub fn complete(
    #[wasm_bindgen(unchecked_param_type = "Project")] project_js: JsValue,
    pos: f64,
) -> Result<JsValue, JsError> {
    let (p, src) = sourced(project_js)?;
    let c = drevezak_lang::assist::complete(&src, byte(&src, pos), &p.values, &p.driver);
    let out: Object = to_js(&c)?.into();
    set(&out, "from", utf16(&src, c.from) as f64);
    Ok(out.into())
}

/// Returns the signature of the call around UTF-16 offset `pos` of `source`, or null.
#[wasm_bindgen(js_name = signatureHelp, unchecked_return_type = "SignatureHelp | null")]
pub fn signature_help(source: &str, pos: f64) -> Result<JsValue, JsError> {
    match drevezak_lang::assist::signature(source, byte(source, pos)) {
        Some(s) => to_js(&s),
        None => Ok(JsValue::NULL),
    }
}

/// Returns the docs of what lies at UTF-16 offset `pos` of `project`'s source, or null.
#[wasm_bindgen(unchecked_return_type = "HoverDoc | null")]
pub fn hover(
    #[wasm_bindgen(unchecked_param_type = "Project")] project_js: JsValue,
    pos: f64,
) -> Result<JsValue, JsError> {
    let (p, src) = sourced(project_js)?;
    let Some(h) = drevezak_lang::assist::hover(&src, byte(&src, pos), &p.values, &p.driver) else {
        return Ok(JsValue::NULL);
    };
    let out = Object::new();
    set(&out, "from", utf16(&src, h.span.start) as f64);
    set(&out, "to", utf16(&src, h.span.end) as f64);
    set(&out, "title", h.title.as_str());
    set(&out, "doc", h.doc.as_str());
    set(&out, "value", h.value.map_or(JsValue::NULL, |v| JsValue::from(v.as_str())));
    Ok(out.into())
}

/// Returns the sources the enclosure editor offers to start from: the templates, then the
/// built-in types written in the language, named "Built-in: …".
#[wasm_bindgen(js_name = enclosureTemplates, unchecked_return_type = "Template[]")]
pub fn enclosure_templates() -> Result<JsValue, JsError> {
    let ports = drevezak_lang::ENCLOSURES.iter().map(|(id, source)| {
        let name = drevezak_lang::schema(source).map_or_else(|_| (*id).to_owned(), |s| s.name);
        (format!("Built-in: {name}"), *source)
    });
    let out = Array::new();
    for (name, source) in drevezak_lang::TEMPLATES.iter().map(|(n, s)| ((*n).to_owned(), *s)).chain(ports) {
        let o = Object::new();
        set(&o, "name", name);
        set(&o, "source", source);
        out.push(&o);
    }
    Ok(out.into())
}

/// Returns every enclosure type's schema, in menu order.
#[wasm_bindgen(js_name = enclosureTypes, unchecked_return_type = "Schema[]")]
pub fn enclosure_types() -> Result<JsValue, JsError> {
    to_js(&cabinets::enclosures().map(|e| e.schema()))
}

/// Returns the built-in drivers; the first one is the default.
#[wasm_bindgen(js_name = builtinDrivers, unchecked_return_type = "DriverSpec[]")]
pub fn builtin_drivers() -> Result<JsValue, JsError> {
    to_js(&cabinets::builtin_drivers())
}

/// Returns what is wrong with driver `spec`, and the values derived from it to check
/// against the datasheet. Derived values are empty while the spec has problems.
#[wasm_bindgen(js_name = driverInfo, unchecked_return_type = "DriverInfo")]
pub fn driver_info(#[wasm_bindgen(unchecked_param_type = "DriverSpec")] spec: JsValue) -> Result<JsValue, JsError> {
    let s: DriverSpec = serde_wasm_bindgen::from_value(spec).map_err(js_error)?;
    let problems = s.problems();
    let derived = if problems.is_empty() { s.derived() } else { Vec::new() };
    let out = Object::new();
    set(&out, "problems", to_js(&problems)?);
    set(&out, "derived", to_js(&derived)?);
    Ok(out.into())
}

/// Builds and solves `project`: network, section, handles, read-outs, warnings and charts.
/// A network that cannot be solved gives `error` and null `charts`, not an exception.
#[wasm_bindgen(unchecked_return_type = "Evaluation")]
pub fn evaluate(#[wasm_bindgen(unchecked_param_type = "Project")] project_js: JsValue) -> Result<JsValue, JsError> {
    let (p, e) = project(project_js)?;
    let built = match (e, &p.source) {
        (Some(e), _) => Ok(e.build(&p.values, &p.driver, &p.drive, &p.losses)),
        (None, Some(src)) => drevezak_lang::build(src, &p.values, &p.driver, &p.drive, &p.losses),
        (None, None) => unreachable!("project() gives a type when there is no source"),
    };
    let b = match built {
        Ok(b) => b,
        Err(diags) => {
            let out: Object = to_js(&cabinets::Build::default())?.into();
            let first = diags.first().map_or("Errors in the enclosure source", |d| d.message.as_str());
            set(&out, "charts", JsValue::NULL);
            set(&out, "error", first);
            return Ok(out.into());
        }
    };
    let f = &p.frequencies;
    let freqs = core::acoustics::log_frequencies(f.min, f.max, f.points);
    let solved = b.network.to_network().and_then(|(net, _)| net.solve(&freqs, b.voltage).map_err(|e| e.to_string()));
    let out: Object = to_js(&b)?.into();
    match solved {
        Ok(s) => {
            set(&out, "charts", charts_object(&core::Charts::new(&s), &freqs, f64::from(p.drive.cabinets.max(1))));
            set(&out, "error", JsValue::NULL);
        }
        Err(err) => {
            set(&out, "charts", JsValue::NULL);
            set(&out, "error", err);
        }
    }
    Ok(out.into())
}

/// Returns `project`'s values with handle `handle` dragged to (`x`, `y`), section coordinates.
#[wasm_bindgen(unchecked_return_type = "Values")]
pub fn drag(
    #[wasm_bindgen(unchecked_param_type = "Project")] project_js: JsValue,
    handle: &str,
    x: f64,
    y: f64,
) -> Result<JsValue, JsError> {
    let (p, e) = project(project_js)?;
    match (e, &p.source) {
        (Some(e), _) => to_js(&e.drag(handle, x, y, &p.values, &p.driver)),
        (None, Some(src)) => to_js(&drevezak_lang::drag(src, handle, x, y, &p.values, &p.driver)),
        (None, None) => unreachable!("project() gives a type when there is no source"),
    }
}

/// Builds `p` for one cabinet through the language: its source, or its built-in type's port.
/// Fails with the first error.
fn build_one(p: &Project) -> Result<Build, String> {
    let (src, values) = match &p.source {
        Some(src) => (src.as_str(), p.values.clone()),
        None => drevezak_lang::port(&p.enclosure, &p.values)
            .ok_or_else(|| format!("unknown enclosure type {:?}", p.enclosure))?,
    };
    let drive = Drive { cabinets: 1, ..p.drive };
    drevezak_lang::build(src, &values, &p.driver, &drive, &p.losses)
        .map_err(|d| d.first().map_or_else(|| "Errors in the enclosure source".to_owned(), |d| d.message.clone()))
}

/// Reads the designs of a stack.
fn designs(designs: JsValue) -> Result<Vec<Project>, JsError> {
    serde_wasm_bindgen::from_value(designs).map_err(js_error)
}

/// Solves every design of `ds` over `freqs`; None for one that does not build or solve.
fn solve_all(ds: &[Project], freqs: &[f64]) -> Vec<Option<Design>> {
    ds.iter().map(|p| build_one(p).and_then(|b| Design::solve(&b, freqs)).ok()).collect()
}

/// A stack solved over a frequency list: each design's cabinet (None if it failed), the
/// placement each source comes from, and the sources at each frequency.
struct Solved {
    responses: Vec<(usize, core::coupling::Response)>,
    cabinets: Vec<Option<Cabinet>>,
    owners: Vec<usize>,
    sources: Vec<Vec<Source>>,
}

/// Solves `placed` cabinets of designs `ds` over `freqs` in `space`: all together if
/// `coupled`, every opening loading every other, else each design alone (decoupled).
fn solve_stack(
    ds: &[Project],
    placed: &[Placement],
    freqs: &[f64],
    space: &Space,
    is_coupled: bool,
    details: bool,
) -> Result<Solved, JsError> {
    if is_coupled {
        let reduced: Vec<Option<Reduced>> =
            ds.iter().map(|p| build_one(p).and_then(|b| Reduced::of(&b, freqs)).ok()).collect();
        let around = match space {
            Space::Open(g) => Around::Open(*g),
            Space::Room(room, _) => Around::Room(room),
        };
        let result = coupled(&core::Air::default(), &reduced, placed, around, |p| space.local(p), details)
            .map_err(|e| JsError::new(&e))?;
        let cabinets = reduced.into_iter().map(|r| r.map(|r| r.cabinet)).collect();
        return Ok(Solved { cabinets, owners: result.owners, sources: result.sources, responses: result.responses });
    }
    let solved = solve_all(ds, freqs);
    let sources = (0..freqs.len()).map(|fi| sources(&solved, placed, fi)).collect();
    let owners = owners(placed, &solved);
    Ok(Solved {
        responses: Vec::new(),
        cabinets: solved.into_iter().map(|d| d.map(|d| d.cabinet)).collect(),
        owners,
        sources,
    })
}

/// Where the stack plays, as the frontend sends it: a ground's name, or a room.
#[derive(Deserialize)]
#[serde(untagged)]
enum Surroundings {
    Ground(String),
    Room(RoomBox),
}

#[derive(Deserialize)]
struct RoomBox {
    x: [f64; 2],
    z: [f64; 2],
    height: f64,
    #[serde(default)]
    rotation: f64,
    absorption: Absorption,
}

#[derive(Deserialize)]
struct Absorption {
    floor: f64,
    ceiling: f64,
    left: f64,
    right: f64,
    front: f64,
    back: f64,
}

/// Where the stack plays, read: a room with its rotation's cosine and sine.
enum Space {
    Open(Ground),
    Room(Room, [f64; 2]),
}

impl Surroundings {
    fn space(&self) -> Result<Space, JsError> {
        match self {
            Self::Ground(g) if g == "rigid" => Ok(Space::Open(Ground::Rigid)),
            Self::Ground(g) if g == "none" => Ok(Space::Open(Ground::None)),
            Self::Ground(g) => Err(JsError::new(&format!("unknown ground {g:?}: rigid, none or a room"))),
            Self::Room(r) => {
                let (sin, cos) = r.rotation.to_radians().sin_cos();
                r.room().map(|room| Space::Room(room, [cos, sin]))
            }
        }
    }
}

impl RoomBox {
    fn room(&self) -> Result<Room, JsError> {
        let a = &self.absorption;
        let absorption = [[a.left, a.right], [a.floor, a.ceiling], [a.front, a.back]];
        Room::new([self.x[0], 0.0, self.z[0]], [self.x[1], self.height, self.z[1]], absorption)
            .map_err(|e| JsError::new(&e))
    }
}

impl Space {
    /// Returns point `at` of the stack frame in the room's frame; unchanged in the open.
    fn local(&self, at: [f64; 3]) -> [f64; 3] {
        match self {
            Self::Room(_, [cos, sin]) => [cos * at[0] + sin * at[2], at[1], cos * at[2] - sin * at[0]],
            Self::Open(_) => at,
        }
    }

    /// Returns `sources` moved into the room's frame.
    fn localised(&self, sources: &[Source]) -> Vec<Source> {
        sources.iter().map(|s| Source { at: self.local(s.at), u: s.u }).collect()
    }

    /// Fails unless every source of `local` (in the room's frame, owned by the placements
    /// `owners` give, counted from 1) is in the room.
    fn check(&self, local: &[Source], owners: &[usize]) -> Result<(), JsError> {
        let Self::Room(room, _) = self else { return Ok(()) };
        match local.iter().zip(owners).find(|(s, _)| !room.contains(s.at)) {
            Some((_, k)) => Err(JsError::new(&format!("cabinet {} is not inside the room", k + 1))),
            None => Ok(()),
        }
    }
}

/// Returns the placement each of the sources of `placed` comes from, in the order
/// [`sources`] gives them.
fn owners(placed: &[Placement], solved: &[Option<Design>]) -> Vec<usize> {
    let mut out = Vec::new();
    for (k, q) in placed.iter().enumerate() {
        let d = solved.get(q.design).and_then(Option::as_ref).filter(|_| !q.muted);
        out.extend(std::iter::repeat_n(k, d.map_or(0, |d| d.cabinet.openings.len())));
    }
    out
}

/// Returns the volume, reverberation time and Schroeder frequency of `room`.
#[wasm_bindgen(js_name = roomAcoustics, unchecked_return_type = "RoomAcoustics")]
pub fn room_acoustics(#[wasm_bindgen(unchecked_param_type = "RoomBox")] room: JsValue) -> Result<JsValue, JsError> {
    let r = serde_wasm_bindgen::from_value::<RoomBox>(room).map_err(js_error)?.room()?;
    let air = core::Air::default();
    let out = Object::new();
    set(&out, "volume", r.volume());
    set(&out, "reverberation", r.reverberation(&air));
    set(&out, "schroeder", r.schroeder(&air));
    Ok(out.into())
}

/// Returns each design of a stack as the stack places it: outer size and openings.
#[wasm_bindgen(js_name = stackCabinets, unchecked_return_type = "StackCabinet[]")]
pub fn stack_cabinets(
    #[wasm_bindgen(unchecked_param_type = "Project[]")] designs_js: JsValue,
) -> Result<JsValue, JsError> {
    let out = Array::new();
    for p in designs(designs_js)? {
        let o = Object::new();
        match build_one(&p) {
            Ok(b) => {
                let c = Cabinet::of(&b);
                let openings = Array::new();
                for x in &c.openings {
                    let op = Object::new();
                    set(&op, "name", x.name.as_str());
                    set(&op, "at", floats(&x.at));
                    set(&op, "placed", x.placed);
                    openings.push(&op);
                }
                set(&o, "size", floats(&c.size));
                set(&o, "openings", openings);
                set(&o, "section", to_js(&b.section)?);
                set(&o, "frame", floats(frame(&b.section).as_flattened()));
                set(&o, "error", JsValue::NULL);
            }
            Err(e) => {
                set(&o, "size", floats(&[0.0; 3]));
                set(&o, "openings", Array::new());
                set(&o, "section", JsValue::NULL);
                set(&o, "frame", JsValue::NULL);
                set(&o, "error", e);
            }
        }
        out.push(&o);
    }
    Ok(out.into())
}

#[derive(Deserialize)]
struct Plane {
    frequency: f64,
    height: f64,
    ground: Surroundings,
    x: [f64; 2],
    z: [f64; 2],
    nx: usize,
    nz: usize,
    #[serde(default)]
    coupled: bool,
}

/// Returns the SPL map of `placements` of `designs` on plane `plane`, their openings summed
/// as point sources: solved together if the plane says `coupled`, else each cabinet alone, at
/// the plane's frequency.
#[wasm_bindgen(js_name = stackField, unchecked_return_type = "FieldMap")]
pub fn stack_field(
    #[wasm_bindgen(unchecked_param_type = "Project[]")] designs_js: JsValue,
    #[wasm_bindgen(unchecked_param_type = "Placement[]")] placements: JsValue,
    #[wasm_bindgen(unchecked_param_type = "FieldPlane")] plane: JsValue,
) -> Result<JsValue, JsError> {
    let ds = designs(designs_js)?;
    let placed: Vec<Placement> = serde_wasm_bindgen::from_value(placements).map_err(js_error)?;
    let pl: Plane = serde_wasm_bindgen::from_value(plane).map_err(js_error)?;
    if pl.frequency.is_nan() || pl.frequency <= 0.0 || pl.nx == 0 || pl.nz == 0 {
        return Err(JsError::new("the plane needs a frequency above 0 and at least one cell"));
    }
    let space = pl.ground.space()?;
    let Solved { cabinets, owners, sources: mut by_f, .. } =
        solve_stack(&ds, &placed, &[pl.frequency], &space, pl.coupled, false)?;
    let srcs = by_f.pop().unwrap_or_default();
    let (xs, zs) = (cells(pl.x, pl.nx), cells(pl.z, pl.nz));
    // the sources in the grid's frame: the room's in a room
    let local = space.localised(&srcs);
    space.check(&local, &owners)?;
    let spl = plane_levels(&space, pl.frequency, &srcs, &local, pl.height, &xs, &zs)?;
    let top = far_top(&spl, &local, pl.height, &xs, &zs);

    let footprints = Array::new();
    for q in &placed {
        let c = cabinets.get(q.design).and_then(Option::as_ref);
        footprints.push(&floats(&q.footprint(c.map_or([0.0; 3], |c| c.size))));
    }
    let list = Array::new();
    for (s, k) in srcs.iter().zip(owners) {
        let o = Object::new();
        set(&o, "at", floats(&s.at));
        set(&o, "cabinet", k as f64);
        list.push(&o);
    }
    let out = Object::new();
    set(&out, "spl", js_sys::Float32Array::from(&spl[..]));
    set(&out, "top", top);
    set(&out, "sources", list);
    set(&out, "footprints", footprints);
    Ok(out.into())
}

/// Returns the centres of `n` equal cells over range `r`.
fn cells(r: [f64; 2], n: usize) -> Vec<f64> {
    (0..n).map(|i| r[0] + (r[1] - r[0]) * (i as f64 + 0.5) / n as f64).collect()
}

/// Returns the levels (dB) of sources `srcs` at `frequency` on the horizontal plane at
/// `height`, over the cells `xs` × `zs` (rows of `zs`), in `space`. In a room the grid is in
/// the room's frame, `local` the sources in it, and cells outside the room are NaN.
fn plane_levels(
    space: &Space,
    frequency: f64,
    srcs: &[Source],
    local: &[Source],
    height: f64,
    xs: &[f64],
    zs: &[f64],
) -> Result<Vec<f32>, JsError> {
    let air = core::Air::default();
    Ok(match space {
        Space::Open(g) => field::plane(&air, frequency, srcs, *g, height, xs, zs)
            .iter()
            .map(|&p| core::charts::db(p) as f32)
            .collect(),
        Space::Room(room, _) => {
            if !(room.min()[1]..=room.max()[1]).contains(&height) {
                return Err(JsError::new("the plane is above the ceiling"));
            }
            let p = room.plane(&air, frequency, local, height, xs, zs);
            let inside = |i: usize| room.contains([xs[i % xs.len()], height, zs[i / xs.len()]]);
            p.iter().enumerate().map(|(i, &p)| if inside(i) { core::charts::db(p) as f32 } else { f32::NAN }).collect()
        }
    })
}

/// Returns the highest of levels `spl` (over `xs` × `zs` at `height`, as [`plane_levels`]
/// gives them) farther than 1 m from every source of `local`; the highest of all if no cell
/// is that far.
fn far_top(spl: &[f32], local: &[Source], height: f64, xs: &[f64], zs: &[f64]) -> f64 {
    let mut top = f64::NEG_INFINITY;
    for (j, z) in zs.iter().enumerate() {
        for (i, x) in xs.iter().enumerate() {
            let near =
                local.iter().any(|s| (s.at[0] - x).powi(2) + (s.at[1] - height).powi(2) + (s.at[2] - z).powi(2) < 1.0);
            if !near {
                top = top.max(f64::from(spl[j * xs.len() + i]));
            }
        }
    }
    if top.is_finite() { top } else { spl.iter().copied().fold(f32::NEG_INFINITY, f32::max).into() }
}

/// Returns the top of a colour scale that holds at every frequency of `frequencies` (Hz) and
/// every height of `heights` (m): the highest level farther than 1 m from every source, on
/// `plane`'s grid (its own frequency and height are not used). The designs are solved once
/// for all frequencies. Heights outside a room are skipped. NaN when nothing sounds.
#[wasm_bindgen(js_name = stackScale)]
pub fn stack_scale(
    #[wasm_bindgen(unchecked_param_type = "Project[]")] designs_js: JsValue,
    #[wasm_bindgen(unchecked_param_type = "Placement[]")] placements: JsValue,
    #[wasm_bindgen(unchecked_param_type = "FieldPlane")] plane: JsValue,
    frequencies: &[f64],
    heights: &[f64],
) -> Result<f64, JsError> {
    let ds = designs(designs_js)?;
    let placed: Vec<Placement> = serde_wasm_bindgen::from_value(placements).map_err(js_error)?;
    let pl: Plane = serde_wasm_bindgen::from_value(plane).map_err(js_error)?;
    if frequencies.iter().any(|&f| f.is_nan() || f <= 0.0) || pl.nx == 0 || pl.nz == 0 {
        return Err(JsError::new("the scale needs frequencies above 0 and at least one cell"));
    }
    let space = pl.ground.space()?;
    let Solved { owners, sources, .. } = solve_stack(&ds, &placed, frequencies, &space, pl.coupled, false)?;
    let (xs, zs) = (cells(pl.x, pl.nx), cells(pl.z, pl.nz));
    let heights: Vec<f64> = match &space {
        Space::Room(room, _) => {
            heights.iter().copied().filter(|h| (room.min()[1]..=room.max()[1]).contains(h)).collect()
        }
        Space::Open(_) => heights.to_vec(),
    };
    let mut top = f64::NAN;
    for (&f, srcs) in frequencies.iter().zip(&sources) {
        if srcs.is_empty() {
            continue;
        }
        let local = space.localised(srcs);
        space.check(&local, &owners)?;
        for &h in &heights {
            let spl = plane_levels(&space, f, srcs, &local, h, &xs, &zs)?;
            top = top.max(far_top(&spl, &local, h, &xs, &zs));
        }
    }
    Ok(top)
}

/// Returns what `placements` of `designs` give at each of `points` (stack frame, m) over
/// `ground`, over the frequency range `frequencies`. The designs are solved once for all points:
/// together if `coupled` (see `drevezak_core::coupling`), else each alone.
/// Room sweeps refine phase and delay internally unless `refine` is false.
/// Coupled sweeps include per-placement driver responses even with an empty mic list.
#[wasm_bindgen(js_name = stackResponse, unchecked_return_type = "StackResponse")]
pub fn stack_response(
    #[wasm_bindgen(unchecked_param_type = "Project[]")] designs_js: JsValue,
    #[wasm_bindgen(unchecked_param_type = "Placement[]")] placements: JsValue,
    #[wasm_bindgen(unchecked_param_type = "[number, number, number][]")] points: JsValue,
    #[wasm_bindgen(unchecked_param_type = "Ground")] ground_js: JsValue,
    #[wasm_bindgen(unchecked_param_type = "FrequencyRange")] frequencies: JsValue,
    coupled: Option<bool>,
    refine: Option<bool>,
) -> Result<JsValue, JsError> {
    let ds = designs(designs_js)?;
    let placed: Vec<Placement> = serde_wasm_bindgen::from_value(placements).map_err(js_error)?;
    let points: Vec<[f64; 3]> = serde_wasm_bindgen::from_value(points).map_err(js_error)?;
    let space = serde_wasm_bindgen::from_value::<Surroundings>(ground_js).map_err(js_error)?.space()?;
    let f: FrequencyRange = serde_wasm_bindgen::from_value(frequencies).map_err(js_error)?;
    let freqs = core::acoustics::log_frequencies(f.min, f.max, f.points);
    let display = freqs;
    let (freqs, indices) = if matches!(space, Space::Room(..)) && refine != Some(false) && !points.is_empty() {
        core::charts::room_grid(&display)
    } else {
        (display.clone(), (0..display.len()).collect())
    };
    let samples = |values: &[f64]| floats(&indices.iter().map(|&i| values[i]).collect::<Vec<_>>());
    let Solved { owners, sources: srcs, responses, .. } =
        solve_stack(&ds, &placed, &freqs, &space, coupled == Some(true), true)?;
    let cabinets = Array::new();
    for (k, c) in responses {
        let o = Object::new();
        set(&o, "placement", k as u32);
        set(
            &o,
            "impedance",
            if placed[k].muted {
                JsValue::NULL
            } else {
                samples(&c.impedance.iter().map(|z| z.norm()).collect::<Vec<_>>()).into()
            },
        );
        set(&o, "excursion", c.excursion.iter().map(|x| samples(x)).collect::<Array>());
        cabinets.push(&o);
    }
    let air = core::Air::default();
    if let (Some(s), Space::Room(room, _)) = (srcs.first(), &space) {
        space.check(&space.localised(s), &owners)?;
        if let Some(i) = points.iter().position(|p| !room.contains(space.local(*p))) {
            return Err(JsError::new(&format!("point {} is not inside the room", i + 1)));
        }
    }
    // pressures per point, then per frequency
    let ps: Vec<Vec<Complex64>> = match &space {
        Space::Open(g) => points
            .iter()
            .map(|at| freqs.iter().zip(&srcs).map(|(&fr, s)| field::pressure(&air, fr, s, *g, *at)).collect())
            .collect(),
        Space::Room(room, _) => {
            let here: Vec<[f64; 3]> = points.iter().map(|p| space.local(*p)).collect();
            let by_f: Vec<Vec<Complex64>> =
                freqs.iter().zip(&srcs).map(|(&fr, s)| room.pressure(&air, fr, &space.localised(s), &here)).collect();
            (0..points.len()).map(|i| by_f.iter().map(|p| p[i]).collect()).collect()
        }
    };
    let omega: Vec<f64> = freqs.iter().map(|f| 2.0 * std::f64::consts::PI * f).collect();
    // the time of flight counts the playing cabinets only: coupled, a muted one still moves
    let playing: Vec<Source> = srcs
        .first()
        .map(|s| s.iter().zip(&owners).filter(|(_, k)| !placed[**k].muted).map(|(s, _)| *s).collect())
        .unwrap_or_default();
    let list = Array::new();
    for (at, p) in points.into_iter().zip(ps) {
        let flight = field::flight(&air, &playing, at);
        // the phase with the time of flight taken out, as a measurement's delay compensation does
        let angle: Vec<f64> =
            p.iter().zip(&omega).map(|(p, w)| (p * Complex64::from_polar(1.0, w * flight)).arg()).collect();
        let unwrapped = core::charts::unwrap(&angle);
        let delay = core::charts::gradient(&unwrapped, &omega);
        let o = Object::new();
        if display.len() != freqs.len() {
            set(&o, "unwrapped", samples(&unwrapped.iter().map(|a| a.to_degrees()).collect::<Vec<_>>()));
        }
        set(&o, "spl", samples(&p.iter().map(|&p| core::charts::db(p)).collect::<Vec<_>>()));
        set(&o, "phase", samples(&angle.iter().map(|a| a.to_degrees()).collect::<Vec<_>>()));
        set(&o, "groupDelay", samples(&delay.iter().map(|g| -g * 1e3).collect::<Vec<_>>()));
        set(&o, "flight", flight * 1e3);
        list.push(&o);
    }
    let out = Object::new();
    set(&out, "freqs", floats(&display));
    set(&out, "cabinets", cabinets);
    set(&out, "points", list);
    Ok(out.into())
}
