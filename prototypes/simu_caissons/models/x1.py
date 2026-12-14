r"""
Rog Mogale's X1 layout: a parallel 6th-order bandpass with both vents as
slots on a plain-wood front.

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
  - Both chambers are lumped volumes (no standing waves inside them).
"""
from __future__ import annotations

from dataclasses import dataclass, replace
from typing import NamedTuple

import numpy as np

from .. import acoustics as ac
from ..acoustics import LF18G401, Array, Driver


@dataclass(frozen=True)
class Geometry:
    """Internal dimensions (m); defaults follow Rog Mogale's X1 drawing (18 mm ply)."""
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
class Drive:
    Eg: float = 2.83                # V rms per cabinet
    drivers_side_by_side: int = 2   # 2 = "double X1" in one cabinet
    n_cabinets: int = 1


PRESETS = {
    "Rog's box size: most output": replace(
        Geometry(), shelf_y=0.313, shelf_x=0.010, driver_pos=0.50,
        top_slot_h=0.093, top_slot_l=0.499, bot_slot_h=0.075, bot_slot_l=0.120),
    "Taller box: flatter": replace(
        Geometry(), L=0.695, H=0.872, shelf_y=0.381, shelf_x=0.035, driver_pos=0.51,
        top_slot_h=0.070, top_slot_l=0.301, bot_slot_h=0.094, bot_slot_l=0.269),
}


class Volumes(NamedTuple):
    upper: float        # magnet side, net (m³)
    lower: float        # cone side, net (m³)
    slope_len: float
    slope_angle: float  # degrees below horizontal
    warnings: tuple[str, ...]


class Response(NamedTuple):
    f: Array
    U_cone: Array
    U_top: Array
    U_bot: Array
    I: Array


# ---------------------------------------------------------------------------
# geometry
# ---------------------------------------------------------------------------
def _shoelace(pts) -> float:
    x, y = np.array(pts).T
    return 0.5 * abs(np.dot(x, np.roll(y, -1)) - np.dot(y, np.roll(x, -1)))


def slope_end(g: Geometry) -> tuple[float, float]:
    """Where the slope of `g` lands: on the inner end of the bottom duct's top panel."""
    return g.L - g.bot_slot_l, g.bot_slot_h + g.t / 2


def slope_geometry(g: Geometry):
    """Returns the slope's length, unit vector down it, upward normal and the driver centre."""
    ex, ey = slope_end(g)
    dx, dy = ex - g.shelf_x, ey - g.shelf_y
    length = float(np.hypot(dx, dy))
    d = np.array([dx, dy]) / length          # down the slope, towards the front
    n = np.array([-d[1], d[0]])              # normal pointing up into the magnet chamber
    centre = np.array([g.shelf_x, g.shelf_y]) + d * g.driver_pos * length
    return length, d, n, centre


def driver_outline(g: Geometry, d: Driver = LF18G401) -> list[tuple[float, float]]:
    """Points of driver `d`'s body behind the baffle (basket and magnet), in the section."""
    _, dv, nv, c = slope_geometry(g)
    r, dep = d.cutout / 2, d.depth
    pts = [(r, g.t / 2), (-r, g.t / 2), (0.15, dep * 0.6), (-0.15, dep * 0.6), (0.1, dep), (-0.1, dep)]
    return [(c[0] + dv[0] * a + nv[0] * k, c[1] + dv[1] * a + nv[1] * k) for a, k in pts]


def driver_fits(g: Geometry, d: Driver = LF18G401) -> bool:
    """True if driver `d`'s body clears the top panel, the front wall and the top slot duct."""
    for x, y in driver_outline(g, d)[2:]:       # the rim sits on the baffle itself
        if x > g.L - g.t / 2 or x < g.t / 2 or y > g.H - g.t / 2:
            return False
        if x > g.L - g.top_slot_l - g.t and y > g.H - g.top_slot_h - 1.5 * g.t:
            return False
    return True


def volumes(g: Geometry, n_drivers: int, d: Driver = LF18G401) -> Volumes:
    """Computes net chamber volumes for `n_drivers` drivers `d` side by side in geometry `g`.

    Pass the drivers of one cabinet for one cabinet, or of the whole packed
    array for the array. If a part does not fit, a message is added to
    `warnings`; volumes are floored at 0.1 L so the solver keeps running.
    """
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
    return Volumes(max(Vu, 1e-4), max(Vl, 1e-4), length,
                   float(np.degrees(np.arctan2(-dvec[1], dvec[0]))), tuple(w))


# ---------------------------------------------------------------------------
# solver
# ---------------------------------------------------------------------------
def solve(g: Geometry, drive: Drive, f: Array, d: Driver = LF18G401) -> tuple[Response, Volumes]:
    """Solves the whole array (every driver of every cabinet) of geometry `g` with drivers `d` over `f`.

    Returns the flows and the volumes of the whole array.
    """
    N = drive.drivers_side_by_side * drive.n_cabinets
    vol = volumes(g, N, d)
    src = ac.source(ac.equivalent_driver(d, N), drive.Eg, f)

    # one slot per driver width for the end correction, joined into one opening for radiation
    Zl, Zu = ac.z_box(vol.lower, f), ac.z_box(vol.upper, f)
    pl = ac.port(g.bot_slot_h * g.W, N, g.bot_slot_l, f, group=N)
    pu = ac.port(g.top_slot_h * g.W, N, g.top_slot_l, f, group=N)

    U = src.p / (src.Z + ac.parallel(Zl, pl.Z_in) + ac.parallel(Zu, pu.Z_in))
    U_bot = U * Zl / (Zl + pl.Z_in) * pl.transfer        # driven by the cone front
    U_top = -U * Zu / (Zu + pu.Z_in) * pu.transfer       # driven by the cone rear
    return Response(f, U, U_top, U_bot, src.current(U)), vol


def charts(g: Geometry, drive: Drive, f: Array, d: Driver = LF18G401) -> ac.Charts:
    """Charts of the whole cabinet or array; `volumes` is that of the whole array."""
    r, vol = solve(g, drive, f, d)
    N = drive.drivers_side_by_side * drive.n_cabinets
    return ac.charts_from_flows(
        f, {"top slot": ac.Outlet(r.U_top, g.top_slot_h * g.W * N),
            "bottom slot": ac.Outlet(r.U_bot, g.bot_slot_h * g.W * N)},
        r.U_cone, r.I, d, n_drivers=N, Eg=drive.Eg, n_cabinets=drive.n_cabinets,
        tuning={"lower (cone side)": ac.helmholtz(vol.lower, g.bot_slot_h * g.W, N, g.bot_slot_l),
                "upper (magnet side)": ac.helmholtz(vol.upper, g.top_slot_h * g.W, N, g.top_slot_l)},
        volumes=vol)
