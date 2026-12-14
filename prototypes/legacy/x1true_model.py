r"""
x1true_model.py — pure-function model of a Rog Mogale X1-style sub:
a parallel 6th-order bandpass with both vents on a plain-wood front.

Side section (x: back -> front, y: floor -> top, width W per driver):

      back                                            front
      +----------------------------------------------+
      |   magnet chamber (upper)            ===========  <- top slot (vent)
      |__________ shelf                              |
      |          \___  sloped baffle                  |
      |              \__  (driver, cone facing down)  |
      |   cone           \__                          |
      |   chamber            \__                      |
      |   (lower)                \____________________|
      |                          |  bottom slot duct  |
      +--------------------------+------           ---+
                                       ^ bottom slot (vent)

  - The dividing wall runs horizontally from the back wall (the shelf),
    then slopes down onto the inner end of the bottom duct's top panel.
    The cone chamber is the space under it, funnelling into the bottom
    slot duct; the magnet chamber is everything above, including the
    space over the bottom duct along the front.
  - Each chamber vents to the front through a full-width horizontal slot
    duct: the upper one under the top panel, the lower one along the floor.
  - N drivers side by side (a "double X1" is N = 2) and N cabinets packed
    together both just widen the box: by symmetry no air crosses the
    planes between drivers, so it is one X1 with N times the width and
    N times the drivers. Slot end corrections stay those of one driver's
    width (the narrow slot height sets them); the joined slot radiates as
    one opening.

Re-uses the acoustic building blocks of x1_model.py. All SI units, pure functions.
"""
from __future__ import annotations

from dataclasses import dataclass
from typing import NamedTuple

import numpy as np

import x1_model as base
from x1_model import LF18G401, Driver

Array = np.ndarray


@dataclass(frozen=True)
class X1Geometry:
    """Internal dimensions; defaults follow Rog Mogale's X1 drawing (18 mm ply)."""
    L: float = 0.764          # internal depth, back to front
    H: float = 0.734          # internal height
    W: float = 0.570          # internal width per driver
    t: float = 0.018          # panel thickness
    shelf_y: float = 0.632    # height of the shelf (top end of the dividing wall)
    shelf_x: float = 0.234    # where the shelf turns into the slope
    driver_pos: float = 0.5   # driver centre along the slope, 0 = shelf end, 1 = bottom duct
    top_slot_h: float = 0.100   # upper vent: slot height
    top_slot_l: float = 0.100   # upper vent: duct length from the front face
    bot_slot_h: float = 0.080   # lower vent: slot height
    bot_slot_l: float = 0.420   # lower vent: duct length from the front face


@dataclass(frozen=True)
class X1Drive:
    Eg: float = 2.83
    drivers_side_by_side: int = 2   # 2 = "double X1" in one cabinet
    n_cabinets: int = 1


class X1Volumes(NamedTuple):
    upper: float        # magnet side, net, whole cabinet
    lower: float        # cone side, net, whole cabinet
    slope_len: float
    slope_angle: float  # degrees below horizontal
    warnings: tuple[str, ...]


def _shoelace(pts) -> float:
    x, y = np.array(pts).T
    return 0.5 * abs(np.dot(x, np.roll(y, -1)) - np.dot(y, np.roll(x, -1)))


def slope_end(g: X1Geometry) -> tuple[float, float]:
    """Where the slope lands: on the inner end of the bottom duct's top panel."""
    return g.L - g.bot_slot_l, g.bot_slot_h + g.t / 2


def slope_geometry(g: X1Geometry):
    ex, ey = slope_end(g)
    dx, dy = ex - g.shelf_x, ey - g.shelf_y
    length = float(np.hypot(dx, dy))
    d = np.array([dx, dy]) / length          # down the slope, towards the front
    n = np.array([-d[1], d[0]])              # normal pointing up into the magnet chamber
    centre = np.array([g.shelf_x, g.shelf_y]) + d * g.driver_pos * length
    return length, d, n, centre


def driver_outline(g: X1Geometry, d: Driver = LF18G401) -> list[tuple[float, float]]:
    """Points of the driver body behind the baffle (basket and magnet), in the section."""
    _, dv, nv, c = slope_geometry(g)
    r, dep = d.cutout / 2, d.depth
    pts = [(r, g.t / 2), (-r, g.t / 2), (0.15, dep * 0.6), (-0.15, dep * 0.6), (0.1, dep), (-0.1, dep)]
    return [(c[0] + dv[0] * a + nv[0] * k, c[1] + dv[1] * a + nv[1] * k) for a, k in pts]


def driver_fits(g: X1Geometry, d: Driver = LF18G401) -> bool:
    for x, y in driver_outline(g, d)[2:]:       # the rim sits on the baffle itself
        if x > g.L - g.t / 2 or x < g.t / 2 or y > g.H - g.t / 2:
            return False
        if x > g.L - g.top_slot_l - g.t and y > g.H - g.top_slot_h - 1.5 * g.t:
            return False
    return True


def x1_volumes(g: X1Geometry, n_drivers: int, d: Driver = LF18G401) -> X1Volumes:
    """Net volumes for n_drivers side by side (one cabinet, or a packed array)."""
    width = g.W * n_drivers
    length, dvec, nvec, c = slope_geometry(g)
    wall_len = g.shelf_x + length
    ex, ey = slope_end(g)
    duct_top = g.bot_slot_h + g.t                                   # top face of the bottom duct panel
    upper_area = _shoelace([(0, g.H), (g.L, g.H), (g.L, duct_top), (ex, duct_top), (ex, ey),
                            (g.shelf_x, g.shelf_y), (0, g.shelf_y)])
    lower_area = _shoelace([(0, 0), (ex, 0), (ex, ey), (g.shelf_x, g.shelf_y), (0, g.shelf_y)])
    upper_area -= g.t * wall_len / 2 + (g.top_slot_h + g.t) * g.top_slot_l
    lower_area -= g.t * wall_len / 2
    Vu = upper_area * width - d.displacement * n_drivers
    Vl = lower_area * width

    w = []
    if length < d.cutout + 0.04:
        w.append(f"Slope too short for the {d.cutout * 1000:.0f} mm cutout")
    else:
        along = g.driver_pos * length
        if along < d.cutout / 2 + 0.02 or length - along < d.cutout / 2 + 0.02:
            w.append("Driver cutout runs off the slope")
    if g.W < d.cutout + 2 * g.t:
        w.append(f"Width per driver ({g.W * 1000:.0f} mm) too small for the {d.cutout * 1000:.0f} mm cutout: needs ≥ {(d.cutout + 2 * g.t) * 1000:.0f} mm")
    if not driver_fits(g, d):
        w.append("Driver body hits the top panel, the front wall or the top slot duct")
    y_at = lambda x: g.shelf_y if x <= g.shelf_x else (
        g.shelf_y + (min(x, ex) - g.shelf_x) * dvec[1] / dvec[0] if dvec[0] > 0 else g.shelf_y)
    if y_at(g.L - g.top_slot_l) > g.H - g.top_slot_h - 1.5 * g.t:
        w.append("Top slot duct runs into the baffle")
    if ey >= g.shelf_y - 0.02:
        w.append("Slope must go down towards the bottom duct")
    if g.shelf_x >= ex - 0.05:
        w.append("Shelf reaches the bottom duct")
    if Vu <= 0 or Vl <= 0:
        w.append("Negative volume")
    return X1Volumes(max(Vu, 1e-4), max(Vl, 1e-4), length,
                     float(np.degrees(np.arctan2(-dvec[1], dvec[0]))), tuple(w))


class X1Response(NamedTuple):
    f: Array
    U_cone: Array
    U_top: Array
    U_bot: Array
    I: Array


def solve(g: X1Geometry, drive: X1Drive, f: Array, d: Driver = LF18G401) -> tuple[X1Response, X1Volumes]:
    N = drive.drivers_side_by_side * drive.n_cabinets
    vol = x1_volumes(g, N, d)
    e = base.equivalent_driver(d, N)
    w = 2 * np.pi * f
    Zeb = e.Re + 1j * w * e.Le
    p_src = drive.Eg * e.Bl / (Zeb * e.Sd)
    Z_src = e.Bl ** 2 / (Zeb * e.Sd ** 2) + (e.Rms + 1j * w * e.Mms + 1 / (1j * w * e.Cms)) / e.Sd ** 2

    # one slot per driver width for the end correction, joined into one opening for radiation
    Zl, Zu = base.z_box(vol.lower, f), base.z_box(vol.upper, f)
    pl = base.port(g.bot_slot_h * g.W, N, g.bot_slot_l, f, group=N)
    pu = base.port(g.top_slot_h * g.W, N, g.top_slot_l, f, group=N)
    Z_cone_side = Zl * pl.Z_in / (Zl + pl.Z_in)
    Z_magnet_side = Zu * pu.Z_in / (Zu + pu.Z_in)

    U = p_src / (Z_src + Z_cone_side + Z_magnet_side)
    U_bot = U * Zl / (Zl + pl.Z_in) * pl.transfer        # driven by the cone front
    U_top = -U * Zu / (Zu + pu.Z_in) * pu.transfer       # driven by the cone rear
    I = (drive.Eg - e.Bl * U / e.Sd) / Zeb
    return X1Response(f, U, U_top, U_bot, I), vol


class X1Charts(NamedTuple):
    spl: dict[str, Array]
    power: dict[str, Array]
    phase: Array
    group_delay: Array
    Ze: Array
    excursion: Array
    air_velocity: dict[str, Array]
    max_spl: dict[str, Array]
    tuning: dict[str, float]
    volumes: X1Volumes


def charts(g: X1Geometry, drive: X1Drive, f: Array, d: Driver = LF18G401) -> X1Charts:
    """Charts for the whole cabinet (or array). Ze is per cabinet."""
    r, vol = solve(g, drive, f, d)
    N = drive.drivers_side_by_side * drive.n_cabinets
    pt, pb = base.p_1m(r.U_top, f), base.p_1m(r.U_bot, f)
    p = pt + pb
    St, Sb = g.top_slot_h * g.W * N, g.bot_slot_h * g.W * N
    Wt = base.z_rad(St, f).real * abs(r.U_top) ** 2
    Wb = base.z_rad(Sb, f).real * abs(r.U_bot) ** 2
    to_db = lambda W: 10 * np.log10(np.maximum(W, 1e-30) * base.RHO * base.C / (2 * np.pi) / 4e-10)
    exc = np.sqrt(2) * abs(r.U_cone / (N * d.Sd)) / (2 * np.pi * f) * 1e3
    spl_c = base.db(p)
    v_therm = np.sqrt(d.p_rated * d.Re)            # per driver, same in parallel
    return X1Charts(
        spl={"combined": spl_c, "top slot": base.db(pt), "bottom slot": base.db(pb)},
        power={"combined": to_db(Wt + Wb), "top slot": to_db(Wt), "bottom slot": to_db(Wb)},
        phase=np.degrees(np.angle(p)),
        group_delay=-np.gradient(np.unwrap(np.angle(p)), 2 * np.pi * f) * 1e3,
        Ze=drive.Eg / r.I * drive.n_cabinets,
        excursion=exc,
        air_velocity={"top slot": abs(r.U_top) / St, "bottom slot": abs(r.U_bot) / Sb},
        max_spl={"Xmax limit": spl_c + 20 * np.log10(drive.Eg * d.xmax * 1e3 / exc / drive.Eg),
                 "Thermal limit": spl_c + 20 * np.log10(v_therm / drive.Eg) * np.ones_like(f)},
        tuning={"lower (cone side)": base.helmholtz(vol.lower, g.bot_slot_h * g.W, N, g.bot_slot_l),
                "upper (magnet side)": base.helmholtz(vol.upper, g.top_slot_h * g.W, N, g.top_slot_l)},
        volumes=vol,
    )


frequencies = base.frequencies
