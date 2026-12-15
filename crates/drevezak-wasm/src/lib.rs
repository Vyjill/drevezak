//! WebAssembly bindings of drevezak-core, drevezak-cabinets and drevezak-lang, for the web /
//! Tauri frontend.
//!
//! Stateless: the frontend sends plain objects (a `Project`, or a `NetworkSpec` with nodes
//! named by strings, "ground" being the ambient air) and gets plain objects of
//! `Float64Array`s back. Nothing stays allocated on the WASM side between calls, so
//! evaluating on every slider move leaks nothing. The TypeScript types are in `TS_TYPES`
//! and end up in `drevezak_wasm.d.ts`. Errors are thrown as JS `Error`s.

use drevezak_cabinets::{self as cabinets, AirSpec, Drive, DriverParams, DriverSpec, Losses, NetworkSpec, Values};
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
export type Element = (
  | { type: "chamber"; node: NodeName; volume: number }
  | { type: "branch"; a: NodeName; b: NodeName; resistance?: number; mass?: number; compliance?: number }
  | { type: "duct"; a: NodeName; b: NodeName; area: number; length: number }
  | { type: "par"; a: NodeName; b: NodeName; areaA: number; areaB: number; length: number }
  | { type: "radiator"; node: NodeName; area: number; name: string; count?: number }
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
