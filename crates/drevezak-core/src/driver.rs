//! Loudspeaker drivers: electromechanical parameters, conversion from datasheet
//! (Thiele-Small) values, and the driver seen from the air as a pressure source.

use std::f64::consts::PI;

use num_complex::Complex64 as C64;

use crate::acoustics::Air;

/// Electromechanical parameters of one driver, in SI. `le` is a plain inductor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Driver {
    /// Voice-coil resistance (Ω).
    pub re: f64,
    /// Voice-coil inductance (H).
    pub le: f64,
    /// Force factor (T·m).
    pub bl: f64,
    /// Moving mass (kg).
    pub mms: f64,
    /// Suspension compliance (m/N).
    pub cms: f64,
    /// Mechanical resistance (N·s/m).
    pub rms: f64,
    /// Cone area (m²).
    pub sd: f64,
    /// Linear excursion, one way (m).
    pub xmax: f64,
    /// Rated power (W).
    pub p_rated: f64,
}

/// Datasheet (Thiele-Small) parameters, in SI: Vas in m³, Sd in m², Le in H, Xmax in m.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThieleSmall {
    pub fs: f64,
    pub re: f64,
    pub le: f64,
    pub qes: f64,
    pub qms: f64,
    pub vas: f64,
    pub sd: f64,
    pub xmax: f64,
    pub p_rated: f64,
}

impl ThieleSmall {
    /// Returns the driver that reproduces these Fs, Qes, Qms and Vas in air `air`:
    ///
    /// Cms = Vas / (ρc² Sd²), Mms = 1 / ((2π Fs)² Cms), Rms = 2π Fs Mms / Qms,
    /// Bl = √(2π Fs Mms Re / Qes).
    pub fn to_driver(&self, air: &Air) -> Driver {
        let cms = self.vas / (air.rho * air.c * air.c * self.sd * self.sd);
        let w = 2.0 * PI * self.fs;
        let mms = 1.0 / (w * w * cms);
        Driver {
            re: self.re,
            le: self.le,
            bl: (w * mms * self.re / self.qes).sqrt(),
            mms,
            cms,
            rms: w * mms / self.qms,
            sd: self.sd,
            xmax: self.xmax,
            p_rated: self.p_rated,
        }
    }
}

/// A driver seen from the air at one frequency: blocked pressure `p` behind impedance `z`.
#[derive(Clone, Copy, Debug)]
pub struct Source {
    /// Blocked pressure on the cone (Pa).
    pub p: C64,
    /// Electrical and mechanical impedance, referred to the acoustic side (Pa·s/m³).
    pub z: C64,
    /// Blocked electrical impedance Re + jωLe (Ω).
    pub zeb: C64,
}

impl Driver {
    /// Returns `n` copies of this driver, wired in parallel and loading the same air, merged into one.
    ///
    /// Sd, Mms, Rms and the rated power are multiplied by `n`; Re, Le and Cms are
    /// divided by `n`; Bl and Xmax stay those of one driver.
    pub fn parallel(&self, n: u32) -> Self {
        let n = f64::from(n);
        Self {
            re: self.re / n,
            le: self.le / n,
            bl: self.bl,
            mms: self.mms * n,
            cms: self.cms / n,
            rms: self.rms * n,
            sd: self.sd * n,
            xmax: self.xmax,
            p_rated: self.p_rated * n,
        }
    }

    /// Returns this driver, driven at `eg` volts rms, as an acoustic source at frequency `f`.
    pub fn source(&self, eg: f64, f: f64) -> Source {
        let w = 2.0 * PI * f;
        let zeb = C64::new(self.re, w * self.le);
        let zm = C64::new(self.rms, w * self.mms) + 1.0 / C64::new(0.0, w * self.cms);
        Source {
            p: eg * self.bl / (zeb * self.sd),
            z: self.bl * self.bl / (zeb * self.sd * self.sd) + zm / (self.sd * self.sd),
            zeb,
        }
    }

    /// Returns the voice-coil current (A) at drive voltage `eg` when the cone moves air
    /// at volume velocity `u`; `zeb` is the blocked electrical impedance from [`Driver::source`].
    pub fn current(&self, eg: f64, zeb: C64, u: C64) -> C64 {
        (eg - self.bl * u / self.sd) / zeb
    }
}
