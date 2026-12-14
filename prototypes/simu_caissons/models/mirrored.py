r"""
Mirrored double X1: two drivers facing inwards fire into a shared centre
chamber that works as a reversed (contracting) horn, with two vented back
chambers.

Cross-section (symmetric about the centre line, depth D into the page):

    +-----------------------------------------------------+
    |  back      /  closed top (stub)  \       back        |
    |  chamber  /                       \      chamber     |
    |  (magnet) D)   centre chamber    (D      (magnet)    |
    |            \   = reversed horn   /                   |
    |[rear port]  \                   /         [rear port]|
    +-----   ------\    mouth        /---------------   ---+
                     ^ narrow open bottom = horn mouth ^

Front: the space between the baffles is a 2D wedge (fixed depth), so its
area changes linearly with height: Par segments, solved exactly with Bessel
functions. Closed at the top, driven at the driver height, open at the
bottom. With the baffles' tops leaning outwards (negative angle) the
section narrows towards the mouth: a reversed horn.
Back: each back chamber is vented through its own slot port.

Symmetry: the two halves move identically, so the model merges them into
one equivalent driver, one back chamber of twice the volume, and one rear
port of twice the area that keeps the end correction and radiation of each
individual slot.

Stacking: `Drive.n_cabinets` = N identical cabinets packed side by side
along their depth, mouths joined into one long slot and rear ports joined
too. That is one cabinet N times deeper with N times the drivers (same
symmetry argument). It assumes the stack still radiates into half-space
and every cabinet gets the same voltage.
"""
from __future__ import annotations

from dataclasses import dataclass, replace
from typing import NamedTuple

import numpy as np

from .. import acoustics as ac
from ..acoustics import LF18G401, Array, Driver


@dataclass(frozen=True)
class Geometry:
    """Internal dimensions of the cabinet and positions of the inner walls (m)."""
    W: float = 1.216      # internal width
    H: float = 0.717      # internal height (top panel to bottom edge / mouth)
    D: float = 0.480      # internal depth
    t: float = 0.018      # panel thickness
    baffle_x: float = 0.18      # baffle centre-line distance from the centre, at mid-height
    baffle_angle: float = -10.0  # degrees from vertical; - = top leans outwards (reversed horn)
    driver_pos: float = 0.45    # driver centre height, as a fraction of H from the bottom
    rear_port_w: float = 0.06   # slot width, each side
    rear_port_l: float = 0.25   # slot length


@dataclass(frozen=True)
class Drive:
    Eg: float = 2.83            # V rms per cabinet
    n_drivers: int = 2          # per cabinet, wired in parallel
    n_cabinets: int = 1         # identical cabinets stacked with mouths and ports joined


# The mirrored design the other simulators compare against (1440 × 824 × 600 mm, LF18G401).
REFERENCE = Geometry(W=1.440, H=0.824, D=0.600, baffle_x=0.154, baffle_angle=-8.2,
                     driver_pos=0.55, rear_port_w=0.067, rear_port_l=0.283)


class FrontHorn(NamedTuple):
    S_top: float      # closed end
    S_driver: float   # at the driver centre
    S_mouth: float    # open bottom
    L_stub: float     # closed end -> driver
    L_horn: float     # driver -> mouth
    volume: float


class Volumes(NamedTuple):
    front: FrontHorn
    back_each: float  # net back chamber per side (m³)
    baffle_len: float
    warnings: tuple[str, ...]


class Response(NamedTuple):
    f: Array
    U_cone: Array
    U_mouth: Array
    U_rear_ports: Array
    I: Array


# ---------------------------------------------------------------------------
# geometry -> horn sections and volumes
# ---------------------------------------------------------------------------
def baffle_ends(g: Geometry) -> tuple[float, float]:
    """Returns x of the right baffle's centre-line at the top and at the bottom of `g`."""
    dx = 0.5 * g.H * np.tan(np.radians(g.baffle_angle))
    return g.baffle_x - dx, g.baffle_x + dx


def horizontal_thickness(g: Geometry) -> float:
    """Width of a tilted baffle of `g`, measured horizontally."""
    return g.t / np.cos(np.radians(g.baffle_angle))


def inner_width(g: Geometry, y: float) -> float:
    """Free width between the two baffles of `g` at height `y` (0 = bottom, H = top)."""
    top, bot = baffle_ends(g)
    x = bot + (top - bot) * y / g.H
    return 2 * (x - horizontal_thickness(g) / 2)


def front_horn(g: Geometry) -> FrontHorn:
    """Cross-sections, lengths and volume of the centre chamber of `g`."""
    yd = g.driver_pos * g.H
    wt, wd, wb = inner_width(g, g.H), inner_width(g, yd), inner_width(g, 0.0)
    vol = 0.5 * (wt + wb) * g.H * g.D
    return FrontHorn(wt * g.D, wd * g.D, wb * g.D, g.H - yd, yd, vol)


def stacked(g: Geometry, n: int) -> Geometry:
    """Returns `n` cabinets `g` stacked along their depth, mouths and port slots joined, as one cabinet."""
    return replace(g, D=g.D * n)


def volumes(g: Geometry, d: Driver = LF18G401, n_cabinets: int = 1) -> Volumes:
    """Computes the net volumes of cabinet `g` holding drivers `d`.

    `n_cabinets` is the number of driver pairs whose displacement comes off
    the back chambers: pass the stack size with a `stacked` geometry. If a
    part does not fit, a message is added to `warnings`; volumes are floored
    at 0.1 L so the solver keeps running.
    """
    th = np.radians(g.baffle_angle)
    t_h = horizontal_thickness(g)
    back_area = (g.W / 2 - g.baffle_x - t_h / 2) * g.H
    rear_port = (g.rear_port_w + g.t) * g.rear_port_l     # slot plus one wall (the other is the outer wall)
    Vb = (back_area - rear_port) * g.D - d.displacement * n_cabinets
    L_baffle = g.H / np.cos(th)
    fh = front_horn(g)

    top, bottom = baffle_ends(g)
    r = d.cutout / 2 + 0.02
    yd_along = g.driver_pos * L_baffle
    w = []
    if min(fh.S_top, fh.S_mouth) / g.D < 0.02:
        w.append("Centre chamber closes up (top or mouth < 2 cm)")
    if yd_along - r < 0 or yd_along + r > L_baffle:
        w.append("Driver cutout runs off the baffle: move the driver or lengthen the box")
    if (g.W / 2 - max(top, bottom) - t_h / 2) * np.cos(th) < d.depth:
        w.append(f"Back chamber too narrow for the {d.depth * 1000:.0f} mm driver depth")
    if g.W / 2 - bottom - t_h / 2 < g.rear_port_w + g.t:
        w.append("Rear port does not fit in the back chamber")
    if g.rear_port_l > 0.9 * g.H:
        w.append("Rear port longer than the cabinet is tall")
    if Vb <= 0:
        w.append("Negative back-chamber volume")
    return Volumes(fh, max(Vb, 1e-4), L_baffle, tuple(w))


# ---------------------------------------------------------------------------
# solver
# ---------------------------------------------------------------------------
def solve(g: Geometry, drive: Drive, f: Array, d: Driver = LF18G401) -> tuple[Response, Volumes]:
    """Solves the whole stack of `drive.n_cabinets` cabinets `g` with drivers `d` over `f`.

    Returns the flows and the volumes of the stacked geometry.
    """
    N = drive.n_cabinets
    S_slot = g.rear_port_w * g.D          # one slot of one cabinet
    g = stacked(g, N)
    vol = volumes(g, d, N)
    fh = vol.front
    src = ac.source(ac.equivalent_driver(d, drive.n_drivers * N), drive.Eg, f)

    # front: stub up to the closed top, horn down to the mouth
    T_horn = ac.par_abcd(fh.S_driver, fh.S_mouth, fh.L_horn, f)
    Z_horn = ac.input_impedance(T_horn, ac.z_rad(fh.S_mouth, f))
    Z_stub = ac.closed_end_impedance(ac.par_abcd(fh.S_driver, fh.S_top, fh.L_stub, f))
    Z_front = ac.parallel(Z_horn, Z_stub)

    # back: two chambers + two ports, merged
    Zb = ac.z_box(2 * vol.back_each, f)
    pb = ac.port(S_slot, 2 * N, g.rear_port_l, f, group=N)
    Z_back = ac.parallel(Zb, pb.Z_in)

    U = src.p / (src.Z + Z_front + Z_back)
    p_d = U * Z_front
    _, U_mouth = ac.propagate(T_horn, p_d, p_d / Z_horn)
    U_rear = -U * Zb / (Zb + pb.Z_in) * pb.transfer
    return Response(f, U, U_mouth, U_rear, src.current(U)), vol


def charts(g: Geometry, drive: Drive, f: Array, d: Driver = LF18G401) -> ac.Charts:
    """Charts of the whole stack; `volumes` is that of the stacked geometry."""
    r, vol = solve(g, drive, f, d)
    N = drive.n_cabinets
    gs = stacked(g, N)
    Sb = gs.rear_port_w * gs.D            # one side's slot, whole stack
    return ac.charts_from_flows(
        f, {"mouth": ac.Outlet(r.U_mouth, vol.front.S_mouth),
            "rear ports": ac.Outlet(r.U_rear_ports, 2 * Sb, n=2)},
        r.U_cone, r.I, d, n_drivers=drive.n_drivers * N, Eg=drive.Eg, n_cabinets=N,
        tuning={"rear": ac.helmholtz(2 * vol.back_each, Sb / N, 2 * N, gs.rear_port_l),
                "front quarter-wave": ac.C / (4 * gs.H)},
        volumes=vol)
