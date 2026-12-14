r"""
f1_model.py — pure-function model of the "F1 InfraBass": a 4th-order
bandpass with two drivers on facing baffles.

Plan view (front at the top, as on the drawing; height H_box into the page):

    +-------------------------+ slot +-------------------------+   front
    |                         | lip  |                         |
    |  sealed      ________/           \________      sealed   |
    |  magnet     /  cone chamber (both cones)  \     magnet   |
    |  chamber  (D        tapered wedge          D)   chamber  |
    |  (side,   /                                 \   (side,   |
    |  access  /                                   \  access   |
    |  panel) /                                     \ panel)   |
    +---------------------------------------------------------+   back

  - Each baffle runs from the back panel to the inner end of a lip wall.
    The two lip walls form the front slot: the only opening.
  - Cone chamber: a 2D wedge (area linear front-to-back) solved exactly
    with Par (Bessel) segments: closed stub from the back panel to the
    drivers, taper from the drivers to the lip, then the slot duct
    (lip length + front panel) radiating from the front face.
  - Magnet chambers: sealed (the side strips on the plan are access panels).
  - N cabinets stacked = one cabinet N times taller with N times the
    drivers; the slot's end correction stays that of one cabinet's slot.

Re-uses mtbx1_model.py / x1_model.py. SI units, pure functions.
Coordinates: y = 0 at the inside of the front panel, y = L at the inside of
the back panel; x measured from the centre line (right-hand half).
"""
from __future__ import annotations

from dataclasses import dataclass, replace
from typing import NamedTuple

import numpy as np

import x1_model as base
from x1_model import LF18G401, Driver

Array = np.ndarray


@dataclass(frozen=True)
class F1Geometry:
    """Internal dimensions; defaults read off the F1 plan (18 mm panels)."""
    W: float = 1.290          # internal width   (1326 outside)
    L: float = 0.687          # internal depth, front to back (723 outside)
    D: float = 0.460          # internal height  (496 outside)
    t: float = 0.018
    back_x: float = 0.432     # baffle centre-line from the centre line, at the back panel (856 / 2 at the feet)
    driver_pos: float = 0.47  # driver centre along the baffle, 0 = lip end, 1 = back panel
    slot_w: float = 0.233     # front slot width (gap between the lip walls)
    lip: float = 0.058        # lip walls inside the box (76 mm from the outer face, minus the front panel)


@dataclass(frozen=True)
class F1Drive:
    Eg: float = 2.83
    n_cabinets: int = 1       # each cabinet holds 2 drivers, wired in parallel


class ConeChamber(NamedTuple):
    S_back: float
    S_driver: float
    S_inlet: float
    L_stub: float
    L_taper: float
    volume: float


class F1Volumes(NamedTuple):
    cone: ConeChamber
    magnet_each: float
    baffle_len: float
    baffle_angle: float   # degrees from the front-back axis; + = widening towards the back
    warnings: tuple[str, ...]


# ---------------------------------------------------------------------------
# geometry
# ---------------------------------------------------------------------------
def front_x(g: F1Geometry) -> float:
    """Baffle centre-line where it lands on the lip wall."""
    return g.slot_w / 2 + g.t / 2


def baffle_angle(g: F1Geometry) -> float:
    return float(np.arctan2(g.back_x - front_x(g), g.L - g.lip))


def t_h(g: F1Geometry) -> float:
    return g.t / np.cos(baffle_angle(g))


def baffle_x(g: F1Geometry, y: float) -> float:
    return front_x(g) + (g.back_x - front_x(g)) * (y - g.lip) / (g.L - g.lip)


def free_width(g: F1Geometry, y: float) -> float:
    return 2 * (baffle_x(g, y) - t_h(g) / 2)


def driver_frame(g: F1Geometry):
    """Driver centre, unit vector along the baffle (towards the back), outward normal, baffle length."""
    p0 = np.array([front_x(g), g.lip])
    p1 = np.array([g.back_x, g.L])
    Lb = float(np.linalg.norm(p1 - p0))
    u = (p1 - p0) / Lb
    n = np.array([u[1], -u[0]])            # +x: into the magnet chamber
    return p0 + u * g.driver_pos * Lb, u, n, Lb


def driver_points(g: F1Geometry, d: Driver = LF18G401):
    c, u, n, _ = driver_frame(g)
    pts = [(0.15, d.depth * 0.6), (-0.15, d.depth * 0.6), (0.1, d.depth), (-0.1, d.depth)]
    return [tuple(c + u * a + n * (k + g.t / 2)) for a, k in pts]


def cone_chamber(g: F1Geometry) -> ConeChamber:
    c, _, _, _ = driver_frame(g)
    yd = float(c[1])
    S = lambda y: free_width(g, y) * g.D
    vol = 0.5 * (free_width(g, g.lip) + free_width(g, g.L)) * (g.L - g.lip) * g.D
    return ConeChamber(S(g.L), S(yd), S(g.lip), g.L - yd, yd - g.lip, vol)


def volumes(g: F1Geometry, d: Driver = LF18G401, n_cab: int = 1) -> F1Volumes:
    th = t_h(g)
    mean_x = 0.5 * (baffle_x(g, g.lip) + baffle_x(g, g.L))
    half_cone_and_baffle = (mean_x + th / 2) * (g.L - g.lip)
    lip_half = (g.slot_w / 2 + g.t) * g.lip
    Vm = (g.W / 2 * g.L - half_cone_and_baffle - lip_half) * g.D - d.displacement * n_cab
    cone = cone_chamber(g)
    c, u, n, Lb = driver_frame(g)

    w = []
    along = g.driver_pos * Lb
    if along < d.cutout / 2 + 0.02 or Lb - along < d.cutout / 2 + 0.02:
        w.append(f"The {d.cutout * 1000:.0f} mm cutout runs off the baffle")
    if g.D < d.cutout + 2 * g.t:
        w.append(f"Height ({g.D * 1000:.0f} mm) too small for the {d.cutout * 1000:.0f} mm cutout: "
                 f"needs ≥ {(d.cutout + 2 * g.t) * 1000:.0f} mm")
    for x, y in driver_points(g, d):
        if x > g.W / 2 - g.t / 2 or y > g.L - g.t / 2 or y < g.t / 2:
            w.append("Driver body hits a side wall, the back or the front panel"); break
        if x < g.slot_w / 2 + 1.5 * g.t and y < g.lip + g.t:
            w.append("Driver body hits the lip walls"); break
    if free_width(g, g.L) < 0.03:
        w.append("Cone chamber closes up at the back")
    if g.lip > g.L - 0.15:
        w.append("Lip walls too long for the cabinet")
    if g.back_x > g.W / 2 - 0.05:
        w.append("Baffle reaches the side wall")
    if Vm <= 0:
        w.append("Negative magnet-chamber volume")
    return F1Volumes(cone, max(Vm, 1e-4), Lb, float(np.degrees(baffle_angle(g))), tuple(w))


# ---------------------------------------------------------------------------
# solver
# ---------------------------------------------------------------------------
class F1Response(NamedTuple):
    f: Array
    U_cone: Array
    U_slot: Array
    I: Array


def slot_length(g: F1Geometry) -> float:
    """Acoustic duct length: lip walls plus the front panel."""
    return g.lip + g.t


def solve(g: F1Geometry, drive: F1Drive, f: Array, d: Driver = LF18G401) -> tuple[F1Response, F1Volumes]:
    N = drive.n_cabinets
    slot_one = g.slot_w * g.D                       # one cabinet's slot
    vol = volumes(replace(g, D=g.D * N), d, N)
    cone = vol.cone
    e = base.equivalent_driver(d, 2 * N)
    w = 2 * np.pi * f
    Zeb = e.Re + 1j * w * e.Le
    p_src = drive.Eg * e.Bl / (Zeb * e.Sd)
    Z_src = e.Bl ** 2 / (Zeb * e.Sd ** 2) + (e.Rms + 1j * w * e.Mms + 1 / (1j * w * e.Cms)) / e.Sd ** 2

    ps = base.port(slot_one, N, slot_length(g), f, group=N)
    T_taper = base.par_abcd(cone.S_driver, cone.S_inlet, cone.L_taper, f)
    Z_taper = base.input_impedance(T_taper, ps.Z_in)
    T_stub = base.par_abcd(cone.S_driver, cone.S_back, cone.L_stub, f)
    Z_stub = T_stub[..., 0, 0] / T_stub[..., 1, 0]
    Z_cone = Z_taper * Z_stub / (Z_taper + Z_stub)
    Z_mag = base.z_box(2 * vol.magnet_each, f)      # sealed

    U = p_src / (Z_src + Z_cone + Z_mag)
    p_d = U * Z_cone
    out = np.linalg.solve(T_taper, np.stack([p_d, p_d / Z_taper], -1)[..., None])[..., 0]
    U_slot = out[..., 1] * ps.transfer
    I = (drive.Eg - e.Bl * U / e.Sd) / Zeb
    return F1Response(f, U, U_slot, I), vol


class F1Charts(NamedTuple):
    spl: dict[str, Array]
    power: dict[str, Array]
    phase: Array
    group_delay: Array
    Ze: Array
    excursion: Array
    air_velocity: dict[str, Array]
    max_spl: dict[str, Array]
    tuning: dict[str, float]
    volumes: F1Volumes


def sealed_resonance(d: Driver, V_per_driver: float) -> tuple[float, float]:
    """fc and Qtc of one driver on its sealed magnet chamber (ignoring the front load)."""
    Vas = base.RHO * base.C ** 2 * d.Sd ** 2 * d.Cms
    fs = 1 / (2 * np.pi * np.sqrt(d.Mms * d.Cms))
    qts = 1 / (1 / (2 * np.pi * fs * d.Mms / d.Rms) + d.Bl ** 2 / (2 * np.pi * fs * d.Mms * d.Re))
    k = np.sqrt(1 + Vas / V_per_driver)
    return float(fs * k), float(qts * k)


def charts(g: F1Geometry, drive: F1Drive, f: Array, d: Driver = LF18G401) -> F1Charts:
    r, _ = solve(g, drive, f, d)
    N = drive.n_cabinets
    S = g.slot_w * g.D * N
    p = base.p_1m(r.U_slot, f)
    Wr = base.z_rad(S, f).real * abs(r.U_slot) ** 2
    to_db = lambda W: 10 * np.log10(np.maximum(W, 1e-30) * base.RHO * base.C / (2 * np.pi) / 4e-10)
    exc = np.sqrt(2) * abs(r.U_cone / (2 * N * d.Sd)) / (2 * np.pi * f) * 1e3
    spl = base.db(p)
    one = volumes(g, d)
    fc, qtc = sealed_resonance(d, one.magnet_each)
    return F1Charts(
        spl={"front slot": spl},
        power={"front slot": to_db(Wr)},
        phase=np.degrees(np.angle(p)),
        group_delay=-np.gradient(np.unwrap(np.angle(p)), 2 * np.pi * f) * 1e3,
        Ze=drive.Eg / r.I * N,
        excursion=exc,
        air_velocity={"front slot": abs(r.U_slot) / S},
        max_spl={"Xmax limit": spl + 20 * np.log10(d.xmax * 1e3 / exc),
                 "Thermal limit": spl + 20 * np.log10(np.sqrt(d.p_rated * d.Re) / drive.Eg) * np.ones_like(f)},
        tuning={"slot": base.helmholtz(one.cone.volume, g.slot_w * g.D, 1, slot_length(g)),
                "fc": fc, "Qtc": qtc},
        volumes=one,
    )


frequencies = base.frequencies
