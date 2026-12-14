r"""
X1 physics in the MTB-246 layout: two drivers on facing baffles that
converge from the back panel onto the walls of a centre slot duct.

Section (back panel at the top, front face at the bottom, depth D into the
page, symmetric about the centre line):

    +-----------------------------------------------------------+  back
    |  magnet     \           cone chamber           /   magnet  |
    |  chamber     \   (both cones, closed at back) /   chamber  |
    |  (outer)     (D                              D)   (outer)  |
    |               \                              /             |
    |                \______                ______/              |
    |                       |  centre slot |                     |
    | [outer slot]          |     duct     |        [outer slot] |
    +-----   ---------------+--          --+---------------   ---+  front
           ^ outer vents          ^ centre vent             ^

  - Each baffle runs from the back panel to the top of a centre-duct wall.
    The cone chamber is the V between them: it funnels straight into the
    centre slot duct. The magnet chambers take the rest of the cabinet,
    including the strips beside the duct, and vent through slots against
    the outer walls.
  - Cone chamber: a 2D wedge (area linear along the axis) solved exactly
    with Par (Bessel) segments: a closed stub from the back panel to the
    drivers, then the taper down to the duct inlet, feeding the duct tube.
  - Magnet chambers: lumped volumes with slot-duct vents.
  - N cabinets packed together = one cabinet N times deeper with N times
    the drivers; slot end corrections stay those of one cabinet's slots.

Coordinates: y = 0 at the front face, y = H at the back panel; the
geometry helpers describe the right-hand half (x >= 0).
"""
from __future__ import annotations

from dataclasses import dataclass, replace
from typing import NamedTuple

import numpy as np

from .. import acoustics as ac
from ..acoustics import LF18G401, Array, Driver


@dataclass(frozen=True)
class Geometry:
    """Internal dimensions (m)."""
    W: float = 1.30           # internal width
    H: float = 0.75           # internal height: back panel to front face
    D: float = 0.65           # internal depth
    t: float = 0.018          # panel thickness
    back_x: float = 0.08      # baffle centre-line distance from the centre line, at the back panel
    driver_pos: float = 0.45  # driver centre along the baffle, 0 = duct end, 1 = back panel
    centre_slot_w: float = 0.20   # centre duct: free slot width
    centre_slot_l: float = 0.20   # centre duct: length from the front face (= where the baffles land)
    outer_slot_w: float = 0.08    # each outer vent: slot width
    outer_slot_l: float = 0.40    # each outer vent: duct length


@dataclass(frozen=True)
class Drive:
    Eg: float = 2.83          # V rms per cabinet
    n_cabinets: int = 1       # each cabinet holds 2 drivers, wired in parallel


PRESETS = {
    "As sketched: V converging onto the duct": Geometry(
        W=1.555, H=0.754, D=0.524, back_x=0.300, driver_pos=0.46,
        centre_slot_w=0.283, centre_slot_l=0.255, outer_slot_w=0.077, outer_slot_l=0.512),
    "Most output": Geometry(
        W=1.283, H=0.882, D=0.573, back_x=0.077, driver_pos=0.38,
        centre_slot_w=0.283, centre_slot_l=0.052, outer_slot_w=0.107, outer_slot_l=0.548),
    "Flattest (tuned ~26 Hz)": Geometry(
        W=1.302, H=0.819, D=0.628, back_x=0.149, driver_pos=0.39,
        centre_slot_w=0.175, centre_slot_l=0.214, outer_slot_w=0.055, outer_slot_l=0.470),
}


class ConeChamber(NamedTuple):
    S_back: float     # closed end at the back panel
    S_driver: float
    S_inlet: float    # where the V meets the duct
    L_stub: float     # back panel -> driver (along the axis)
    L_taper: float    # driver -> duct inlet
    volume: float


class Volumes(NamedTuple):
    cone: ConeChamber
    magnet_each: float
    baffle_len: float
    baffle_angle: float   # degrees from the cabinet axis; + = converging towards the front
    warnings: tuple[str, ...]


class Response(NamedTuple):
    f: Array
    U_cone: Array
    U_centre: Array
    U_outer: Array
    I: Array


# ---------------------------------------------------------------------------
# geometry
# ---------------------------------------------------------------------------
def baffle_front_x(g: Geometry) -> float:
    """Baffle centre-line x where it lands on the duct wall (the wall's centre-line top)."""
    return g.centre_slot_w / 2 + g.t / 2


def horizontal_thickness(g: Geometry) -> float:
    """Width of a tilted baffle of `g`, measured across the cabinet."""
    return g.t / np.cos(np.arctan2(abs(g.back_x - baffle_front_x(g)), g.H - g.centre_slot_l))


def baffle_x(g: Geometry, y: float) -> float:
    """Baffle centre-line x at depth `y`."""
    xf, yf = baffle_front_x(g), g.centre_slot_l
    return xf + (g.back_x - xf) * (y - yf) / (g.H - yf)


def free_width(g: Geometry, y: float) -> float:
    """Free width of the cone chamber at depth `y`, between the baffles' inner faces."""
    return 2 * (baffle_x(g, y) - horizontal_thickness(g) / 2)


def driver_frame(g: Geometry):
    """Returns the driver centre, unit vector up the baffle (towards the back), outward normal, baffle length."""
    p0 = np.array([baffle_front_x(g), g.centre_slot_l])
    p1 = np.array([g.back_x, g.H])
    Lb = float(np.linalg.norm(p1 - p0))
    u = (p1 - p0) / Lb
    n = np.array([u[1], -u[0]])          # +x side: into the magnet chamber
    return p0 + u * g.driver_pos * Lb, u, n, Lb


def driver_points(g: Geometry, d: Driver = LF18G401):
    """Points of driver `d`'s body behind the baffle (basket and magnet), right-hand side."""
    c, u, n, _ = driver_frame(g)
    pts = [(0.15, d.depth * 0.6), (-0.15, d.depth * 0.6), (0.1, d.depth), (-0.1, d.depth)]
    return [tuple(c + u * a + n * (k + g.t / 2)) for a, k in pts]


def cone_chamber(g: Geometry) -> ConeChamber:
    """Cross-sections, lengths and volume of the cone chamber of `g`."""
    c, _, _, _ = driver_frame(g)
    yd, yf = float(c[1]), g.centre_slot_l
    S = lambda y: free_width(g, y) * g.D
    vol = 0.5 * (free_width(g, yf) + free_width(g, g.H)) * (g.H - yf) * g.D
    return ConeChamber(S(g.H), S(yd), S(yf), g.H - yd, yd - yf, vol)


def volumes(g: Geometry, d: Driver = LF18G401, n_cab: int = 1) -> Volumes:
    """Computes the net volumes of cabinet `g` holding drivers `d`.

    `n_cab` is the number of driver pairs whose displacement comes off the
    magnet chambers: pass the array size with a geometry `n_cab` times
    deeper. If a part does not fit, a message is added to `warnings`; the
    magnet volume is floored at 0.1 L so the solver keeps running.
    """
    th = horizontal_thickness(g)
    yf = g.centre_slot_l
    mean_x = 0.5 * (baffle_x(g, yf) + baffle_x(g, g.H))
    half_cone_and_baffle = (mean_x + th / 2) * (g.H - yf)
    duct_half = (g.centre_slot_w / 2 + g.t) * yf
    outer_port = (g.outer_slot_w + g.t) * g.outer_slot_l
    Vm = (g.W / 2 * g.H - half_cone_and_baffle - duct_half - outer_port) * g.D - d.displacement * n_cab
    cone = cone_chamber(g)
    c, u, n, Lb = driver_frame(g)
    angle = float(np.degrees(np.arctan2(g.back_x - baffle_front_x(g), g.H - yf)))

    w = []
    along = g.driver_pos * Lb
    if along < d.cutout / 2 + 0.02 or Lb - along < d.cutout / 2 + 0.02:
        w.append("Driver cutout runs off the baffle")
    for x, y in driver_points(g, d):
        if x > g.W / 2 - g.t / 2 or y > g.H - g.t / 2 or y < g.t / 2:
            w.append("Driver body hits the outer wall, back or front panel"); break
        if x > g.W / 2 - g.outer_slot_w - 1.5 * g.t and y < g.outer_slot_l + g.t:
            w.append("Driver body hits the outer slot duct"); break
        if x < g.centre_slot_w / 2 + 1.5 * g.t and y < yf + g.t:
            w.append("Driver body hits the centre duct"); break
    if g.D < d.cutout + 2 * g.t:
        w.append(f"Depth ({g.D * 1000:.0f} mm) too small for the {d.cutout * 1000:.0f} mm cutout: needs ≥ {(d.cutout + 2 * g.t) * 1000:.0f} mm")
    if free_width(g, g.H) < 0.03:
        w.append("Cone chamber closes up at the back")
    if yf > g.H - 0.15:
        w.append("Centre duct too long for the cabinet")
    if g.W / 2 - (g.centre_slot_w / 2 + g.t) < g.outer_slot_w + g.t + 0.05:
        w.append("Outer slot does not fit beside the centre duct")
    if g.back_x > g.W / 2 - 0.05:
        w.append("Baffle reaches the outer wall")
    if Vm <= 0:
        w.append("Negative magnet-chamber volume")
    return Volumes(cone, max(Vm, 1e-4), Lb, angle, tuple(w))


# ---------------------------------------------------------------------------
# solver
# ---------------------------------------------------------------------------
def solve(g: Geometry, drive: Drive, f: Array, d: Driver = LF18G401) -> tuple[Response, Volumes]:
    """Solves the whole array of `drive.n_cabinets` cabinets `g` with drivers `d` over `f`.

    Returns the flows and the volumes of the whole array.
    """
    N = drive.n_cabinets
    slot_c, slot_o = g.centre_slot_w * g.D, g.outer_slot_w * g.D      # one cabinet's slots
    vol = volumes(replace(g, D=g.D * N), d, N)
    cone = vol.cone
    src = ac.source(ac.equivalent_driver(d, 2 * N), drive.Eg, f)

    # cone chamber: closed stub to the back panel, taper to the duct, duct to the front
    pc = ac.port(slot_c, N, g.centre_slot_l, f, group=N)
    T_taper = ac.par_abcd(cone.S_driver, cone.S_inlet, cone.L_taper, f)
    Z_taper = ac.input_impedance(T_taper, pc.Z_in)
    Z_stub = ac.closed_end_impedance(ac.par_abcd(cone.S_driver, cone.S_back, cone.L_stub, f))
    Z_cone = ac.parallel(Z_taper, Z_stub)

    # magnet chambers, both sides merged
    Zm = ac.z_box(2 * vol.magnet_each, f)
    po = ac.port(slot_o, 2 * N, g.outer_slot_l, f, group=N)

    U = src.p / (src.Z + Z_cone + ac.parallel(Zm, po.Z_in))
    p_d = U * Z_cone
    _, U_inlet = ac.propagate(T_taper, p_d, p_d / Z_taper)
    U_centre = U_inlet * pc.transfer
    U_outer = -U * Zm / (Zm + po.Z_in) * po.transfer
    return Response(f, U, U_centre, U_outer, src.current(U)), vol


def charts(g: Geometry, drive: Drive, f: Array, d: Driver = LF18G401) -> ac.Charts:
    """Charts of the whole array; `volumes` and `tuning` are those of ONE cabinet."""
    r, _ = solve(g, drive, f, d)
    N = drive.n_cabinets
    one = volumes(g, d)
    return ac.charts_from_flows(
        f, {"centre vent": ac.Outlet(r.U_centre, g.centre_slot_w * g.D * N),
            "outer slots": ac.Outlet(r.U_outer, g.outer_slot_w * g.D * N * 2, n=2)},
        r.U_cone, r.I, d, n_drivers=2 * N, Eg=drive.Eg, n_cabinets=N,
        tuning={"cone chamber": ac.helmholtz(one.cone.volume, g.centre_slot_w * g.D, 1, g.centre_slot_l),
                "magnet chambers": ac.helmholtz(2 * one.magnet_each, g.outer_slot_w * g.D, 2, g.outer_slot_l)},
        volumes=one)
