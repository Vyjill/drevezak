//! Drivers as datasheets give them: Thiele-Small parameters plus the mounting data the
//! cabinet needs. Keys and units match the prototypes' `drivers.json`, so that file loads as is.

use drevezak_core::{self as core, ThieleSmall};
use serde::{Deserialize, Serialize};

use crate::build::Readout;

/// A driver in datasheet units: Fs Hz, Re Ω, Le mH, Vas L, Sd cm², Xmax mm (one way), Pe W,
/// cutout and depth mm, displacement L (volume taken behind the baffle).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DriverSpec {
    pub name: String,
    #[serde(rename = "Fs")]
    pub fs: f64,
    #[serde(rename = "Re")]
    pub re: f64,
    #[serde(rename = "Le")]
    pub le: f64,
    #[serde(rename = "Qes")]
    pub qes: f64,
    #[serde(rename = "Qms")]
    pub qms: f64,
    #[serde(rename = "Vas")]
    pub vas: f64,
    #[serde(rename = "Sd")]
    pub sd: f64,
    #[serde(rename = "Xmax")]
    pub xmax: f64,
    #[serde(rename = "Pe")]
    pub pe: f64,
    pub cutout: f64,
    pub depth: f64,
    pub displacement: f64,
    #[serde(default)]
    pub note: String,
}

/// Mounting data in SI: cutout diameter and depth behind the baffle (m), displacement (m³).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mounting {
    pub cutout: f64,
    pub depth: f64,
    pub displacement: f64,
}

impl DriverSpec {
    /// Returns the electromechanical driver for air `air`. It reproduces the datasheet's Fs,
    /// Qes, Qms and Vas exactly (see [`ThieleSmall`]).
    pub fn to_driver(&self, air: &core::Air) -> core::Driver {
        ThieleSmall {
            fs: self.fs,
            re: self.re,
            le: self.le * 1e-3,
            qes: self.qes,
            qms: self.qms,
            vas: self.vas * 1e-3,
            sd: self.sd * 1e-4,
            xmax: self.xmax * 1e-3,
            p_rated: self.pe,
        }
        .to_driver(air)
    }

    /// Returns the mounting data in SI.
    pub fn mounting(&self) -> Mounting {
        Mounting { cutout: self.cutout * 1e-3, depth: self.depth * 1e-3, displacement: self.displacement * 1e-3 }
    }

    /// Returns the values derived from the spec in default air, formatted, to check against
    /// the datasheet: Mms, Bl, Cms, Rms, Qts, Vd and EBP.
    pub fn derived(&self) -> Vec<Readout> {
        let d = self.to_driver(&core::Air::default());
        [
            ("Mms", format!("{:.1} g", d.mms * 1e3)),
            ("Bl", format!("{:.2} T·m", d.bl)),
            ("Cms", format!("{:.1} µm/N", d.cms * 1e6)),
            ("Rms", format!("{:.2} N·s/m", d.rms)),
            ("Qts", format!("{:.3}", self.qts())),
            ("Vd", format!("{:.2} L", self.sd * self.xmax * 1e-4)),
            ("EBP", format!("{:.0} Hz", self.fs / self.qes)),
        ]
        .into_iter()
        .map(|(label, value)| Readout { label: label.to_owned(), value })
        .collect()
    }

    /// Returns the total Q, Qes·Qms / (Qes + Qms).
    pub fn qts(&self) -> f64 {
        self.qes * self.qms / (self.qes + self.qms)
    }

    /// Lists what is wrong with the spec: an empty name or a value that is not > 0. Empty if valid.
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.name.trim().is_empty() {
            out.push("Give the driver a name".to_owned());
        }
        let values = [
            ("Fs", self.fs),
            ("Re", self.re),
            ("Le", self.le),
            ("Qes", self.qes),
            ("Qms", self.qms),
            ("Vas", self.vas),
            ("Sd", self.sd),
            ("Xmax", self.xmax),
            ("Pe", self.pe),
            ("cutout", self.cutout),
            ("depth", self.depth),
            ("displacement", self.displacement),
        ];
        out.extend(
            values.iter().filter(|(_, v)| v.is_nan() || *v <= 0.0).map(|(k, _)| format!("{k} must be greater than 0")),
        );
        out
    }
}

/// The built-in drivers: manufacturer datasheets, or a published measurement where there is
/// none; estimated values flagged in `note`. Same list as the prototypes' `BUILTIN`; the first
/// one is the default.
pub fn builtin_drivers() -> Vec<DriverSpec> {
    #[rustfmt::skip]
    let rows: [(&str, [f64; 12], &str); 12] = [
        ("RCF LF18G401", [33.0, 4.8, 1.8, 0.30, 7.6, 268.0, 1220.0, 9.0, 900.0, 424.0, 205.0, 7.0],
         "RCF datasheet"),
        ("B&C 18SW115-8", [32.0, 5.3, 1.9, 0.32, 5.6, 187.0, 1210.0, 14.0, 1700.0, 422.0, 242.0, 6.0],
         "B&C datasheet; displacement estimated"),
        ("Faital Pro 18XL1800", [29.0, 5.35, 2.04, 0.42, 9.9, 215.5, 1187.0, 20.17, 1600.0, 422.0, 230.0, 7.0],
         "Faital datasheet; cutout, depth and displacement estimated"),
        ("18 Sound 21NLW9601 (8 Ω)", [37.0, 5.9, 3.1, 0.31, 5.5, 175.0, 1662.0, 14.0, 1800.0, 492.0, 232.0, 9.2],
         "18 Sound datasheet"),
        ("B&C 21SW152-8", [32.0, 6.0, 2.2, 0.38, 6.4, 200.0, 1680.0, 15.0, 2000.0, 508.0, 261.0, 16.0],
         "B&C datasheet"),
        ("Faital Pro 21XL3000", [30.0, 5.9, 1.25, 0.25, 8.8, 284.6, 1744.0, 17.67, 3000.0, 508.0, 270.0, 12.0],
         "Faital datasheet (Xmax includes fringe field); cutout, depth, displacement estimated"),
        ("Eminence NSW6021-6", [29.35, 3.8, 1.38, 0.31, 15.35, 224.6, 1642.0, 21.0, 2500.0, 495.0, 264.0, 10.7],
         "Eminence datasheet; cutout estimated"),
        ("Dayton Audio UMII18-22 (coils in series)", [22.0, 4.2, 1.15, 0.67, 2.53, 248.2, 1184.0, 28.0, 1200.0, 427.0, 258.0, 6.9],
         "Dayton datasheet (series wiring); cutout/depth from retailer listings, displacement estimated"),
        ("B&C 21DS115-8", [30.0, 5.1, 4.6, 0.24, 10.0, 269.0, 1680.0, 15.0, 1700.0, 508.0, 255.0, 15.0],
         "B&C datasheet"),
        ("LaVoce SAN214.50", [33.0, 5.2, 4.7, 0.29, 6.14, 218.0, 1690.0, 15.4, 1700.0, 495.0, 259.0, 10.3],
         "LaVoce datasheet; cutout estimated"),
        ("18 Sound 15NMB1000 (8 Ω)", [46.0, 5.3, 0.89, 0.24, 8.3, 124.0, 855.0, 6.5, 900.0, 357.0, 174.0, 4.0],
         "18 Sound datasheet; displacement estimated"),
        ("the box 15LB100-8W", [40.9, 5.5, 1.4, 0.35, 7.13, 113.5, 895.0, 6.0, 500.0, 355.0, 170.0, 5.0],
         "No datasheet: T/S from a 2012 paforum.de measurement, Sd derived from Vas and Cms; Xmax, cutout, depth and displacement estimated"),
    ];
    rows.iter()
        .map(|&(name, [fs, re, le, qes, qms, vas, sd, xmax, pe, cutout, depth, displacement], note)| DriverSpec {
            name: name.to_owned(),
            fs,
            re,
            le,
            qes,
            qms,
            vas,
            sd,
            xmax,
            pe,
            cutout,
            depth,
            displacement,
            note: note.to_owned(),
        })
        .collect()
}
