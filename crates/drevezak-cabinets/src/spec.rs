//! Networks as plain data: elements joining nodes named by strings ("ground" is the
//! ambient air). Enclosure types emit them, the bindings exchange them with the frontend,
//! and the acoustic diagram is drawn from them. Field names serialize in camelCase.

use std::collections::HashMap;

use drevezak_core as core;
use serde::{Deserialize, Serialize};

/// Air density (kg/m³) and speed of sound (m/s).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AirSpec {
    pub rho: f64,
    pub c: f64,
}

/// One driver, SI: re Ω, le H, bl T·m, mms kg, cms m/N, rms N·s/m, sd m², xmax m, p_rated W.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DriverParams {
    pub re: f64,
    pub le: f64,
    pub bl: f64,
    pub mms: f64,
    pub cms: f64,
    pub rms: f64,
    pub sd: f64,
    pub xmax: f64,
    pub p_rated: f64,
}

/// A network element. `label`, if any, names it in the acoustic diagram; `part`, if any, is the
/// part of the cabinet it models (e.g. `rear_chamber`), shared with the section's shapes and
/// mounts that draw that part, so the app can link them. The solver ignores both.
/// See [`core::Element`] for the physics and the direction of each element's flow.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", rename_all_fields = "camelCase", deny_unknown_fields)]
pub enum ElementSpec {
    Chamber {
        node: String,
        volume: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        part: Option<String>,
    },
    Branch {
        a: String,
        b: String,
        #[serde(default)]
        resistance: f64,
        #[serde(default)]
        mass: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        compliance: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        part: Option<String>,
    },
    Duct {
        a: String,
        b: String,
        area: f64,
        length: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        part: Option<String>,
    },
    Par {
        a: String,
        b: String,
        area_a: f64,
        area_b: f64,
        length: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        part: Option<String>,
    },
    Radiator {
        node: String,
        area: f64,
        name: String,
        #[serde(default = "one")]
        count: u32,
        /// Rectangles' height, across the direction packed cabinets join their openings in
        /// (m); circles if absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        side: Option<f64>,
        /// Where its openings are, one per opening of one cabinet, in section coordinates:
        /// x and y in the section's plane, z along the extrusion. Empty if unknown. The
        /// solver ignores it; the stack view places the cabinet's sources with it.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        at: Vec<[f64; 3]>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        part: Option<String>,
    },
    Driver {
        front: String,
        rear: String,
        driver: DriverParams,
        #[serde(default = "one")]
        count: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        part: Option<String>,
    },
}

fn one() -> u32 {
    1
}

/// A whole network: optional air (default 1.205 kg/m³, 343 m/s) and its elements.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NetworkSpec {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub air: Option<AirSpec>,
    pub elements: Vec<ElementSpec>,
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

impl ElementSpec {
    /// Returns the element's diagram label, if it has one.
    pub fn label(&self) -> Option<&str> {
        match self {
            Self::Chamber { label, .. }
            | Self::Branch { label, .. }
            | Self::Duct { label, .. }
            | Self::Par { label, .. }
            | Self::Radiator { label, .. }
            | Self::Driver { label, .. } => label.as_deref(),
        }
    }

    /// Returns the part of the cabinet the element models, if it has one.
    pub fn part(&self) -> Option<&str> {
        match self {
            Self::Chamber { part, .. }
            | Self::Branch { part, .. }
            | Self::Duct { part, .. }
            | Self::Par { part, .. }
            | Self::Radiator { part, .. }
            | Self::Driver { part, .. } => part.as_deref(),
        }
    }

    /// Sets the part of the cabinet the element models to `part`.
    pub fn set_part(&mut self, part: Option<String>) {
        match self {
            Self::Chamber { part: p, .. }
            | Self::Branch { part: p, .. }
            | Self::Duct { part: p, .. }
            | Self::Par { part: p, .. }
            | Self::Radiator { part: p, .. }
            | Self::Driver { part: p, .. } => *p = part,
        }
    }
}

impl NetworkSpec {
    /// Builds the solver network. Returns it with the node names, indexed by node
    /// (index 0 is "ground"). Nodes are created in order of first use.
    ///
    /// Fails with "element i: …" if element `i` is invalid.
    pub fn to_network(&self) -> Result<(core::Network, Vec<String>), String> {
        let mut net = core::Network::new(self.air.map_or_else(core::Air::default, Into::into));
        let mut index = HashMap::from([("ground".to_owned(), core::GROUND)]);
        let mut names = vec!["ground".to_owned()];
        for (i, e) in self.elements.iter().enumerate() {
            let mut n = |name: &String| {
                *index.entry(name.clone()).or_insert_with(|| {
                    names.push(name.clone());
                    net.node()
                })
            };
            let element = match e {
                ElementSpec::Chamber { node, volume, .. } => core::Element::Chamber { node: n(node), volume: *volume },
                ElementSpec::Branch { a, b, resistance, mass, compliance, .. } => core::Element::Branch {
                    a: n(a),
                    b: n(b),
                    resistance: *resistance,
                    mass: *mass,
                    compliance: *compliance,
                },
                ElementSpec::Duct { a, b, area, length, .. } => {
                    core::Element::Duct { a: n(a), b: n(b), area: *area, length: *length }
                }
                ElementSpec::Par { a, b, area_a, area_b, length, .. } => {
                    core::Element::Par { a: n(a), b: n(b), area_a: *area_a, area_b: *area_b, length: *length }
                }
                ElementSpec::Radiator { node, area, name, count, side, .. } => core::Element::Radiator {
                    node: n(node),
                    area: *area,
                    count: *count,
                    side: *side,
                    name: name.clone(),
                },
                ElementSpec::Driver { front, rear, driver, count, .. } => {
                    core::Element::Driver { front: n(front), rear: n(rear), driver: (*driver).into(), count: *count }
                }
            };
            net.add(element).map_err(|err| format!("element {i}: {err}"))?;
        }
        Ok((net, names))
    }
}
