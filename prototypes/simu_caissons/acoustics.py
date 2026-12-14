r"""
Acoustic building blocks shared by every cabinet model: the driver, lumped
and distributed elements, the driver seen as a source, and the chart set
every model returns.

Conventions:
  - SI units (m, m², m³, kg, s, Pa, Ω); `f` is an array of frequencies in Hz.
  - Acoustic impedance = p / U, with U the volume velocity (m³/s).
  - Two-ports are ABCD matrices of shape (len(f), 2, 2) mapping (p, U) at the
    output to (p, U) at the input.
  - Every function is pure.
"""
from __future__ import annotations

from dataclasses import dataclass
from typing import Any, NamedTuple

import numpy as np
from scipy.special import j0, j1, struve, y0, y1

Array = np.ndarray
RHO, C = 1.205, 343.0   # air density (kg/m³), speed of sound (m/s)


# ---------------------------------------------------------------------------
# driver
# ---------------------------------------------------------------------------
@dataclass(frozen=True)
class Driver:
    """Electromechanical driver parameters. Defaults: RCF LF18G401."""
    Re: float = 4.8               # voice-coil resistance (Ω)
    Le: float = 1.8e-3            # voice-coil inductance (H)
    Bl: float = 24.6              # force factor (T·m)
    Mms: float = 0.182            # moving mass (kg)
    Cms: float = 1.28e-4          # suspension compliance (m/N)
    Rms: float = 4.97             # mechanical resistance (N·s/m)
    Sd: float = 0.122             # cone area (m²)
    xmax: float = 9e-3            # linear excursion, one way (m)
    displacement: float = 0.007   # volume taken up behind the baffle (m³)
    cutout: float = 0.424         # front-mount cutout diameter (m)
    depth: float = 0.205          # mounting depth (m)
    p_rated: float = 900.0        # rated power, AES (W)


LF18G401 = Driver()


def equivalent_driver(d: Driver, n: int) -> Driver:
    """Merges `n` copies of `d`, wired in parallel and loading the same air, into one driver.

    Sd, Mms, Rms, displacement and rated power are multiplied by `n`; Re, Le
    and Cms are divided by `n`; Bl, xmax and the mounting sizes stay those of
    one driver.
    """
    return Driver(Re=d.Re / n, Le=d.Le / n, Bl=d.Bl, Mms=d.Mms * n, Cms=d.Cms / n,
                  Rms=d.Rms * n, Sd=d.Sd * n, xmax=d.xmax, displacement=d.displacement * n,
                  cutout=d.cutout, depth=d.depth, p_rated=d.p_rated * n)


class Source(NamedTuple):
    """A driver seen from the air: pressure `p` behind impedance `Z`."""
    p: Array        # blocked pressure on the cone (Pa)
    Z: Array        # electrical and mechanical impedance referred to the acoustic side
    Zeb: Array      # blocked electrical impedance Re + jωLe (Ω)
    Eg: float       # drive voltage (V rms)
    driver: Driver

    def current(self, U: Array) -> Array:
        """Returns the voice-coil current when the cone moves air at volume velocity `U`."""
        d = self.driver
        return (self.Eg - d.Bl * U / d.Sd) / self.Zeb


def source(e: Driver, Eg: float, f: Array) -> Source:
    """Returns driver `e`, driven at `Eg` volts rms, as an acoustic source over `f`."""
    w = 2 * np.pi * f
    Zeb = e.Re + 1j * w * e.Le
    p = Eg * e.Bl / (Zeb * e.Sd)
    Z = e.Bl ** 2 / (Zeb * e.Sd ** 2) + (e.Rms + 1j * w * e.Mms + 1 / (1j * w * e.Cms)) / e.Sd ** 2
    return Source(p, Z, Zeb, Eg, e)


# ---------------------------------------------------------------------------
# acoustic elements
# ---------------------------------------------------------------------------
def frequencies(lo: float = 10, hi: float = 500, n: int = 500) -> Array:
    """Returns `n` log-spaced frequencies from `lo` to `hi` Hz, both included."""
    return np.logspace(np.log10(lo), np.log10(hi), n)


def parallel(a: Array, b: Array) -> Array:
    """Returns impedances `a` and `b` in parallel."""
    return a * b / (a + b)


def z_rad(S: float, f: Array) -> Array:
    """Radiation impedance of an opening of area `S` into half-space (flanged circular piston of that area)."""
    k = 2 * np.pi * f / C
    a = np.sqrt(S / np.pi)
    x = 2 * k * a
    return RHO * C / S * ((1 - 2 * j1(x) / x) + 1j * 2 * struve(1, x) / x)


def z_box(V: float, f: Array) -> Array:
    """Impedance of a closed, lossless volume `V`."""
    return 1 / (1j * 2 * np.pi * f * V / (RHO * C ** 2))


def tube_abcd(S: float, L: float, f: Array) -> Array:
    """ABCD matrix of a lossless straight tube of area `S` and length `L`."""
    k = 2 * np.pi * f / C
    Zc = RHO * C / S
    return np.stack([np.stack([np.cos(k * L), 1j * Zc * np.sin(k * L)], -1),
                     np.stack([1j * np.sin(k * L) / Zc, np.cos(k * L)], -1)], -2)


def reverse_abcd(T: Array) -> Array:
    """Returns two-port `T` traversed backwards: its output becomes the input."""
    A, B, Cc, D = T[..., 0, 0], T[..., 0, 1], T[..., 1, 0], T[..., 1, 1]
    det = A * D - B * Cc
    return np.stack([np.stack([D, B], -1), np.stack([Cc, A], -1)], -2) / det[..., None, None]


def par_abcd(S_in: float, S_out: float, L: float, f: Array) -> Array:
    """Exact ABCD matrix of a segment of length `L` whose area goes linearly from `S_in` to `S_out`.

    That is a 2D wedge of fixed depth (a parabolic horn), solved with Bessel
    functions of order 0 and 1. If `S_in` and `S_out` match within 0.01 %, it
    is a plain tube. If `S_out < S_in`, the expanding segment is solved and reversed.
    """
    if np.isclose(S_in, S_out, rtol=1e-4):
        return tube_abcd(S_in, L, f)
    if S_out < S_in:
        return reverse_abcd(par_abcd(S_out, S_in, L, f))
    k = 2 * np.pi * f / C
    x_in = L * S_in / (S_out - S_in)

    def M(x, S):
        z, gg = k * x, S / (1j * RHO * C)
        return np.stack([np.stack([j0(z), y0(z)], -1), np.stack([gg * j1(z), gg * y1(z)], -1)], -2)

    return M(x_in, S_in) @ np.linalg.inv(M(x_in + L, S_out))


def input_impedance(T: Array, Z_load: Array) -> Array:
    """Impedance seen at the input of `T` when its output is loaded by `Z_load`."""
    return (T[..., 0, 0] * Z_load + T[..., 0, 1]) / (T[..., 1, 0] * Z_load + T[..., 1, 1])


def closed_end_impedance(T: Array) -> Array:
    """Impedance seen at the input of `T` when its far end is closed (U = 0)."""
    return T[..., 0, 0] / T[..., 1, 0]


def propagate(T: Array, p_in: Array, U_in: Array) -> tuple[Array, Array]:
    """Returns (p, U) at the output of `T`, given `p_in` and `U_in` at its input."""
    out = np.linalg.solve(T, np.stack([p_in, U_in], -1)[..., None])[..., 0]
    return out[..., 0], out[..., 1]


class Port(NamedTuple):
    Z_in: Array        # impedance seen from the chamber
    transfer: Array    # U_exit / U_in


def port(S_one: float, n: int, L: float, f: Array, end_corr: float = 1.46,
         group: int = 1) -> Port:
    """Models `n` identical slot ports of area `S_one` and length `L` in parallel as one tube.

    The tube is lengthened by `end_corr` × the equivalent radius of ONE slot.
    For radiation, the slots form n / `group` separate openings, each of
    `group` joined slots (packed cabinets); with `group` = 1 every slot
    radiates on its own.
    """
    a = np.sqrt(S_one / np.pi)
    T = tube_abcd(n * S_one, L + end_corr * a, f)
    Zr = z_rad(group * S_one, f) / (n / group)
    return Port(input_impedance(T, Zr), 1 / (T[..., 1, 0] * Zr + T[..., 1, 1]))


def helmholtz(V: float, S_one: float, n: int, L: float, end_corr: float = 1.46) -> float:
    """Helmholtz tuning (Hz) of volume `V` vented by `n` slots of area `S_one` and length `L`.

    Uses the same end correction as `port`.
    """
    a = np.sqrt(S_one / np.pi)
    return C / (2 * np.pi) * np.sqrt(n * S_one / (V * (L + end_corr * a)))


# ---------------------------------------------------------------------------
# charts
# ---------------------------------------------------------------------------
def p_1m(U: Array, f: Array) -> Array:
    """Pressure at 1 m in half-space from a small source of volume velocity `U`."""
    return 1j * 2 * np.pi * f * RHO * U / (2 * np.pi)


def db(x: Array) -> Array:
    """SPL in dB re 20 µPa of pressure `x`; a zero pressure gives -inf."""
    with np.errstate(divide="ignore"):
        return 20 * np.log10(np.abs(x) / 2e-5)


def power_db(W: Array) -> Array:
    """Acoustic power `W` (W) as the SPL it would give at 1 m in half-space; floors `W` at 1e-30 W."""
    return 10 * np.log10(np.maximum(W, 1e-30) * RHO * C / (2 * np.pi) / 4e-10)


class Outlet(NamedTuple):
    """An opening the cabinet radiates from, or a group of identical ones sharing the flow."""
    U: Array          # total volume velocity out of the group (m³/s)
    S: float          # total open area of the group (m²)
    n: int = 1        # separate openings in the group, each radiating on its own


class Charts(NamedTuple):
    """What every model returns for the chart grid. Outlet curves are keyed by outlet name."""
    spl: dict[str, Array]           # SPL at 1 m (dB): "combined" plus each outlet
    power: dict[str, Array]         # radiated power as SPL-equivalent (dB): same keys
    phase: Array                    # phase of the combined pressure (°)
    group_delay: Array              # (ms)
    Ze: Array                       # electrical impedance seen by one cabinet's amplifier channel (Ω)
    excursion: Array                # cone excursion (mm peak)
    air_velocity: dict[str, Array]  # air velocity in each outlet (m/s rms)
    max_spl: dict[str, Array]       # SPL at Xmax ("Xmax limit") and at rated power ("Thermal limit")
    tuning: dict[str, float]        # chamber tunings (Hz)
    volumes: Any                    # the model's volume summary, with its `warnings`


def charts_from_flows(f: Array, outlets: dict[str, Outlet], U_cone: Array, I: Array, d: Driver,
                      n_drivers: int, Eg: float, n_cabinets: int,
                      tuning: dict[str, float], volumes: Any) -> Charts:
    """Builds the chart set from the flows a model solved for.

    `outlets` gives each radiating opening; their pressures add as if they
    were at the same point (path differences are ignored). `U_cone` is the
    total volume velocity of the `n_drivers` cones of type `d`, `I` the
    current of the whole array at `Eg` volts per cabinet. Ze is scaled by
    `n_cabinets` so it is the load of one cabinet's amplifier channel.
    Xmax and thermal limits are those of one driver, which is also the
    limit of `n_drivers` in parallel on the same voltage.
    """
    p = {name: p_1m(o.U, f) for name, o in outlets.items()}
    W = {name: (z_rad(o.S / o.n, f) / o.n).real * abs(o.U) ** 2 for name, o in outlets.items()}
    p_all = sum(p.values())
    spl = db(p_all)
    exc = np.sqrt(2) * abs(U_cone / (n_drivers * d.Sd)) / (2 * np.pi * f) * 1e3
    return Charts(
        spl={"combined": spl, **{k: db(v) for k, v in p.items()}},
        power={"combined": power_db(sum(W.values())), **{k: power_db(v) for k, v in W.items()}},
        phase=np.degrees(np.angle(p_all)),
        group_delay=-np.gradient(np.unwrap(np.angle(p_all)), 2 * np.pi * f) * 1e3,
        Ze=Eg / I * n_cabinets,
        excursion=exc,
        air_velocity={k: abs(o.U) / o.S for k, o in outlets.items()},
        max_spl={"Xmax limit": spl + 20 * np.log10(d.xmax * 1e3 / exc),
                 "Thermal limit": spl + 20 * np.log10(np.sqrt(d.p_rated * d.Re) / Eg) * np.ones_like(f)},
        tuning=tuning,
        volumes=volumes,
    )
