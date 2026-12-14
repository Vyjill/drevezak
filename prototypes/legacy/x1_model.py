r"""
x1_model.py — pure-function model of a "double X1": two LF18G401 facing
inwards, firing into a shared centre chamber that works as a reversed
(contracting) horn, with two vented back chambers.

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
  area changes linearly with height = Par segments, solved exactly with
  Bessel functions. Closed at the top, driven at the driver height, open
  at the bottom. With the baffles' tops leaning outwards (negative angle)
  the section narrows towards the mouth: a reversed horn.
  Back: each back chamber is vented through its own slot port.

By symmetry the two halves move identically, so the model merges them:
one equivalent driver (Sd, Mms, Rms x2; Cms, Re, Le /2), one back chamber
of twice the volume, and one rear "port" of twice the area, but with the
end correction and radiation of each individual slot.

Stacking: Drive.n_cabinets = N models N identical cabinets packed side by
side along their depth, so the mouths join into one long slot and the
rear ports on each side join too. That is exactly one cabinet N times
deeper with N times the drivers (same symmetry argument as above).
It assumes the stack still radiates into half-space (on the floor, away
from walls) and that each cabinet gets the same voltage.

All lengths in metres, areas in m2, volumes in m3. Every function is pure.
"""
from __future__ import annotations

from dataclasses import dataclass, replace
from typing import NamedTuple

import numpy as np
from scipy.special import j0, j1, struve, y0, y1

Array = np.ndarray
RHO, C = 1.205, 343.0


# ---------------------------------------------------------------------------
# Parameters
# ---------------------------------------------------------------------------
@dataclass(frozen=True)
class Driver:
    Re: float = 4.8
    Le: float = 1.8e-3
    Bl: float = 24.6
    Mms: float = 0.182
    Cms: float = 1.28e-4
    Rms: float = 4.97
    Sd: float = 0.122
    xmax: float = 9e-3
    displacement: float = 0.007   # m3 behind the baffle
    cutout: float = 0.424         # m, front-mount cutout diameter
    depth: float = 0.205          # m, mounting depth
    p_rated: float = 900.0        # W AES per driver


LF18G401 = Driver()


@dataclass(frozen=True)
class Geometry:
    """Internal dimensions of the cabinet and positions of the inner walls."""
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
    Eg: float = 2.83
    n_drivers: int = 2          # per cabinet, wired in parallel
    n_cabinets: int = 1         # identical cabinets stacked with mouths and ports joined


class FrontHorn(NamedTuple):
    S_top: float      # closed end
    S_driver: float   # at the driver centre
    S_mouth: float    # open bottom
    L_stub: float     # closed end -> driver
    L_horn: float     # driver -> mouth
    volume: float


class Volumes(NamedTuple):
    front: FrontHorn
    back_each: float  # net back chamber per side (m3)
    baffle_len: float
    warnings: tuple[str, ...]


# ---------------------------------------------------------------------------
# Geometry -> horn sections and volumes
# ---------------------------------------------------------------------------
def baffle_ends(g: Geometry) -> tuple[float, float]:
    """x of the right baffle's centre-line at the top and at the bottom."""
    dx = 0.5 * g.H * np.tan(np.radians(g.baffle_angle))
    return g.baffle_x - dx, g.baffle_x + dx


def horizontal_thickness(g: Geometry) -> float:
    return g.t / np.cos(np.radians(g.baffle_angle))


def inner_width(g: Geometry, y: float) -> float:
    """Free width between the two baffles at height y (0 = bottom, H = top)."""
    top, bot = baffle_ends(g)
    x = bot + (top - bot) * y / g.H
    return 2 * (x - horizontal_thickness(g) / 2)


def front_horn(g: Geometry) -> FrontHorn:
    yd = g.driver_pos * g.H
    wt, wd, wb = inner_width(g, g.H), inner_width(g, yd), inner_width(g, 0.0)
    vol = 0.5 * (wt + wb) * g.H * g.D
    return FrontHorn(wt * g.D, wd * g.D, wb * g.D, g.H - yd, yd, vol)


def stacked(g: Geometry, n: int) -> Geometry:
    """n cabinets stacked along their depth, mouths and port slots joined.

    By symmetry no air flows across the shared side panels, so the stack
    behaves exactly like one cabinet n times deeper (with n times the drivers).
    """
    return replace(g, D=g.D * n)


def volumes(g: Geometry, d: Driver = LF18G401, n_cabinets: int = 1) -> Volumes:
    th = np.radians(g.baffle_angle)
    t_h = horizontal_thickness(g)
    back_area = (g.W / 2 - g.baffle_x - t_h / 2) * g.H
    rear_port = (g.rear_port_w + g.t) * g.rear_port_l     # slot plus one wall (other is the outer wall)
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
# Acoustic building blocks
# ---------------------------------------------------------------------------
def z_rad(S: float, f: Array) -> Array:
    """Flanged circular piston of area S into half-space."""
    k = 2 * np.pi * f / C
    a = np.sqrt(S / np.pi)
    x = 2 * k * a
    return RHO * C / S * ((1 - 2 * j1(x) / x) + 1j * 2 * struve(1, x) / x)


def z_box(V: float, f: Array) -> Array:
    return 1 / (1j * 2 * np.pi * f * V / (RHO * C ** 2))


def tube_abcd(S: float, L: float, f: Array) -> Array:
    k = 2 * np.pi * f / C
    Zc = RHO * C / S
    return np.stack([np.stack([np.cos(k * L), 1j * Zc * np.sin(k * L)], -1),
                     np.stack([1j * np.sin(k * L) / Zc, np.cos(k * L)], -1)], -2)


def reverse_abcd(T: Array) -> Array:
    A, B, Cc, D = T[..., 0, 0], T[..., 0, 1], T[..., 1, 0], T[..., 1, 1]
    det = A * D - B * Cc
    return np.stack([np.stack([D, B], -1), np.stack([Cc, A], -1)], -2) / det[..., None, None]


def par_abcd(S_in: float, S_out: float, L: float, f: Array) -> Array:
    """Exact ABCD of a parabolic segment (area linear in length): Bessel order 0."""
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
    return (T[..., 0, 0] * Z_load + T[..., 0, 1]) / (T[..., 1, 0] * Z_load + T[..., 1, 1])


class Port(NamedTuple):
    Z_in: Array        # impedance seen from the chamber
    transfer: Array    # U_exit / U_in


def port(S_one: float, n: int, L: float, f: Array, end_corr: float = 1.46,
         group: int = 1) -> Port:
    """n identical slot ports in parallel, modelled as one tube of n*S_one.

    The tube is lengthened by end_corr * a, with a the equivalent radius of
    ONE slot. For radiation, the slots sit in n/group joined groups (stacked
    cabinets), each radiating as one opening of group*S_one.
    """
    a = np.sqrt(S_one / np.pi)
    T = tube_abcd(n * S_one, L + end_corr * a, f)
    Zr = z_rad(group * S_one, f) / (n / group)
    return Port(input_impedance(T, Zr), 1 / (T[..., 1, 0] * Zr + T[..., 1, 1]))


def helmholtz(V: float, S_one: float, n: int, L: float, end_corr: float = 1.46) -> float:
    a = np.sqrt(S_one / np.pi)
    return C / (2 * np.pi) * np.sqrt(n * S_one / (V * (L + end_corr * a)))


def equivalent_driver(d: Driver, n: int) -> Driver:
    """n identical drivers in parallel, same voltage, same air load."""
    return Driver(Re=d.Re / n, Le=d.Le / n, Bl=d.Bl, Mms=d.Mms * n, Cms=d.Cms / n,
                  Rms=d.Rms * n, Sd=d.Sd * n, xmax=d.xmax, displacement=d.displacement * n,
                  cutout=d.cutout, depth=d.depth, p_rated=d.p_rated * n)


# ---------------------------------------------------------------------------
# Solver
# ---------------------------------------------------------------------------
class Response(NamedTuple):
    f: Array
    U_cone: Array
    U_mouth: Array
    U_rear_ports: Array
    I: Array


def solve(g: Geometry, drive: Drive, f: Array, d: Driver = LF18G401) -> tuple[Response, Volumes]:
    """Response of drive.n_cabinets stacked cabinets (the whole stack)."""
    N = drive.n_cabinets
    S_slot = g.rear_port_w * g.D          # one slot of one cabinet
    g = stacked(g, N)
    vol = volumes(g, d, drive.n_cabinets)
    fh = vol.front
    e = equivalent_driver(d, drive.n_drivers * drive.n_cabinets)
    w = 2 * np.pi * f
    Zeb = e.Re + 1j * w * e.Le
    p_src = drive.Eg * e.Bl / (Zeb * e.Sd)
    Z_src = e.Bl ** 2 / (Zeb * e.Sd ** 2) + (e.Rms + 1j * w * e.Mms + 1 / (1j * w * e.Cms)) / e.Sd ** 2

    # front: stub up to the closed top, horn down to the mouth
    T_horn = par_abcd(fh.S_driver, fh.S_mouth, fh.L_horn, f)
    Z_horn = input_impedance(T_horn, z_rad(fh.S_mouth, f))
    T_stub = par_abcd(fh.S_driver, fh.S_top, fh.L_stub, f)
    Z_stub = T_stub[..., 0, 0] / T_stub[..., 1, 0]          # far end closed
    Z_front = Z_horn * Z_stub / (Z_horn + Z_stub)

    # back: two chambers + two ports, merged
    Zb_box = z_box(2 * vol.back_each, f)
    pb = port(S_slot, 2 * N, g.rear_port_l, f, group=N)
    Z_back = Zb_box * pb.Z_in / (Zb_box + pb.Z_in)

    U = p_src / (Z_src + Z_front + Z_back)

    p_d = U * Z_front
    out = np.linalg.solve(T_horn, np.stack([p_d, p_d / Z_horn], -1)[..., None])[..., 0]
    U_mouth = out[..., 1]
    U_bp = -U * Zb_box / (Zb_box + pb.Z_in) * pb.transfer
    I = (drive.Eg - e.Bl * U / e.Sd) / Zeb
    return Response(f, U, U_mouth, U_bp, I), vol


# ---------------------------------------------------------------------------
# Charts
# ---------------------------------------------------------------------------
def p_1m(U: Array, f: Array) -> Array:
    return 1j * 2 * np.pi * f * RHO * U / (2 * np.pi)


def db(x: Array) -> Array:
    with np.errstate(divide="ignore"):
        return 20 * np.log10(np.abs(x) / 2e-5)


class Charts(NamedTuple):
    spl: dict[str, Array]
    power: dict[str, Array]
    phase: Array
    group_delay: Array
    Ze: Array
    excursion: Array
    air_velocity: dict[str, Array]
    max_spl: dict[str, Array]
    tuning: dict[str, float]
    volumes: Volumes


def charts(g: Geometry, drive: Drive, f: Array, d: Driver = LF18G401) -> Charts:
    """Charts for the whole stack. Ze is the load seen by one cabinet's amplifier channel."""
    r, vol = solve(g, drive, f, d)
    g = stacked(g, drive.n_cabinets)
    fh = vol.front
    pm, pb = p_1m(r.U_mouth, f), p_1m(r.U_rear_ports, f)
    p = pm + pb
    Sb = g.rear_port_w * g.D
    Wm = z_rad(fh.S_mouth, f).real * abs(r.U_mouth) ** 2
    Wb = (z_rad(Sb, f) / 2).real * abs(r.U_rear_ports) ** 2
    to_db = lambda W: 10 * np.log10(np.maximum(W, 1e-30) * RHO * C / (2 * np.pi) / 4e-10)
    exc = np.sqrt(2) * abs(r.U_cone / (drive.n_drivers * drive.n_cabinets * d.Sd)) / (2 * np.pi * f) * 1e3
    spl_c = db(p)
    v_xmax = drive.Eg * d.xmax * 1e3 / exc
    v_therm = np.sqrt(d.p_rated * d.Re) * np.ones_like(f)   # same for 1 or N in parallel
    return Charts(
        spl={"combined": spl_c, "mouth": db(pm), "rear ports": db(pb)},
        power={"combined": to_db(Wm + Wb), "mouth": to_db(Wm), "rear ports": to_db(Wb)},
        phase=np.degrees(np.angle(p)),
        group_delay=-np.gradient(np.unwrap(np.angle(p)), 2 * np.pi * f) * 1e3,
        Ze=drive.Eg / r.I * drive.n_cabinets,
        excursion=exc,
        air_velocity={"mouth": abs(r.U_mouth) / fh.S_mouth, "rear ports": abs(r.U_rear_ports) / (2 * Sb)},
        max_spl={"Xmax limit": spl_c + 20 * np.log10(v_xmax / drive.Eg),
                 "Thermal limit": spl_c + 20 * np.log10(v_therm / drive.Eg)},
        tuning={"rear": helmholtz(2 * vol.back_each, Sb / drive.n_cabinets, 2 * drive.n_cabinets,
                                  g.rear_port_l),
                "front quarter-wave": C / (4 * g.H)},
        volumes=vol,
    )


def frequencies(lo: float = 10, hi: float = 500, n: int = 500) -> Array:
    return np.logspace(np.log10(lo), np.log10(hi), n)
