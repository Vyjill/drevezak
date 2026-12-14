"""The Rust solver against the Python prototypes it replaces.

Rebuilds each prototype cabinet (X1, mirrored double X1, MTB, F1) as a `drevezak.Network`
from the prototype's own geometry and volumes, then checks every chart curve for every
built-in driver and 1, 2 and 4 cabinets. Needs scipy (the prototypes use it).
"""
from __future__ import annotations

import dataclasses
import math
import sys
from pathlib import Path

import numpy as np
import pytest

import drevezak as dz

ROOT = Path(__file__).resolve().parents[1] / "prototypes"
sys.path[:0] = [str(ROOT), str(ROOT / "legacy")]

import f1_model as f1  # noqa: E402
import x1_model as legacy  # noqa: E402
from simu_caissons import acoustics as ac  # noqa: E402
from simu_caissons.drivers import BUILTIN, to_driver  # noqa: E402
from simu_caissons.models import mirrored, mtb, x1  # noqa: E402

F = ac.frequencies(10, 500, 500)
RTOL = 1e-9
END_CORRECTION = 1.46


def native(d) -> dz.Driver:
    return dz.Driver(re=d.Re, le=d.Le, bl=d.Bl, mms=d.Mms, cms=d.Cms, rms=d.Rms, sd=d.Sd,
                     xmax=d.xmax, p_rated=d.p_rated)


def slot(net: dz.Network, node: int, s_one: float, n: int, length: float, group: int, name: str) -> None:
    """Adds `n` slots of area `s_one` as one duct, radiating as n / `group` openings (prototype `port`)."""
    mouth = net.node()
    net.duct(node, mouth, n * s_one, length + END_CORRECTION * math.sqrt(s_one / math.pi))
    net.radiator(mouth, n * s_one, name, count=n // group)


def x1_network(g, drive, d) -> dz.Network:
    n = drive.drivers_side_by_side * drive.n_cabinets
    vol = x1.volumes(g, n, d)
    net = dz.Network()
    lower, upper = net.node(), net.node()
    net.driver(native(d), lower, upper, count=n)
    net.chamber(lower, vol.lower)
    net.chamber(upper, vol.upper)
    slot(net, upper, g.top_slot_h * g.W, n, g.top_slot_l, n, "top slot")
    slot(net, lower, g.bot_slot_h * g.W, n, g.bot_slot_l, n, "bottom slot")
    return net


def mirrored_network(g, drive, d) -> dz.Network:
    n = drive.n_cabinets
    gs = mirrored.stacked(g, n)
    vol = mirrored.volumes(gs, d, n)
    fh = vol.front
    net = dz.Network()
    throat, top, mouth, back = net.node(), net.node(), net.node(), net.node()
    net.driver(native(d), throat, back, count=drive.n_drivers * n)
    net.par(throat, top, fh.S_driver, fh.S_top, fh.L_stub)
    net.par(throat, mouth, fh.S_driver, fh.S_mouth, fh.L_horn)
    net.radiator(mouth, fh.S_mouth, "mouth")
    net.chamber(back, 2 * vol.back_each)
    slot(net, back, g.rear_port_w * g.D, 2 * n, gs.rear_port_l, n, "rear ports")
    return net


def wedge_network(cone, magnet_volume, d, n_drivers, centre: tuple, outer: tuple | None) -> dz.Network:
    """Cone chamber as a closed Par stub plus a Par taper into the centre slot; magnets in one chamber."""
    net = dz.Network()
    throat, back_end, inlet, magnet = net.node(), net.node(), net.node(), net.node()
    net.driver(native(d), throat, magnet, count=n_drivers)
    net.par(throat, back_end, cone.S_driver, cone.S_back, cone.L_stub)
    net.par(throat, inlet, cone.S_driver, cone.S_inlet, cone.L_taper)
    slot(net, inlet, *centre)
    net.chamber(magnet, magnet_volume)
    if outer:
        slot(net, magnet, *outer)
    return net


def mtb_network(g, drive, d) -> dz.Network:
    n = drive.n_cabinets
    vol = mtb.volumes(dataclasses.replace(g, D=g.D * n), d, n)
    return wedge_network(vol.cone, 2 * vol.magnet_each, d, 2 * n,
                         (g.centre_slot_w * g.D, n, g.centre_slot_l, n, "centre vent"),
                         (g.outer_slot_w * g.D, 2 * n, g.outer_slot_l, n, "outer slots"))


def f1_network(g, drive, d) -> dz.Network:
    n = drive.n_cabinets
    vol = f1.volumes(dataclasses.replace(g, D=g.D * n), d, n)
    return wedge_network(vol.cone, 2 * vol.magnet_each, d, 2 * n,
                         (g.slot_w * g.D, n, f1.slot_length(g), n, "front slot"), None)


def assert_charts_match(net: dz.Network, eg: float, n_cabinets: int, want) -> None:
    got = net.solve(F, eg).charts()
    close = dict(rtol=RTOL, atol=1e-9)
    for field in ("spl", "power", "air_velocity", "max_spl"):
        g, w = getattr(got, field), getattr(want, field)
        assert set(w) <= set(g), field  # the F1 prototype has no "combined" curve
        for key in w:
            np.testing.assert_allclose(g[key], w[key], **close, err_msg=f"{field}[{key}]")
    np.testing.assert_allclose(got.phase, want.phase, **close, err_msg="phase")
    np.testing.assert_allclose(got.group_delay, want.group_delay, rtol=1e-7, atol=1e-7, err_msg="group delay")
    np.testing.assert_allclose(got.impedance * n_cabinets, want.Ze, **close, err_msg="impedance")
    np.testing.assert_allclose(got.excursion[0], want.excursion, **close, err_msg="excursion")


DRIVERS = [pytest.param(to_driver(s), id=s.name) for s in BUILTIN]
CABINETS = [1, 2, 4]


@pytest.mark.parametrize("n", CABINETS)
@pytest.mark.parametrize("d", DRIVERS)
@pytest.mark.parametrize("side_by_side", [1, 2])
def test_x1(d, n, side_by_side):
    g, drive = x1.Geometry(), x1.Drive(drivers_side_by_side=side_by_side, n_cabinets=n)
    assert_charts_match(x1_network(g, drive, d), drive.Eg, n, x1.charts(g, drive, F, d))


@pytest.mark.parametrize("n", CABINETS)
@pytest.mark.parametrize("d", DRIVERS)
def test_mirrored(d, n):
    g, drive = mirrored.Geometry(), mirrored.Drive(n_cabinets=n)
    assert_charts_match(mirrored_network(g, drive, d), drive.Eg, n, mirrored.charts(g, drive, F, d))


@pytest.mark.parametrize("n", CABINETS)
@pytest.mark.parametrize("d", DRIVERS)
@pytest.mark.parametrize("preset", list(mtb.PRESETS))
def test_mtb(d, n, preset):
    g, drive = mtb.PRESETS[preset], mtb.Drive(n_cabinets=n)
    assert_charts_match(mtb_network(g, drive, d), drive.Eg, n, mtb.charts(g, drive, F, d))


@pytest.mark.parametrize("n", CABINETS)
@pytest.mark.parametrize("d", DRIVERS)
def test_f1(d, n):
    g, drive, ld = f1.F1Geometry(), f1.F1Drive(n_cabinets=n), legacy.Driver(**dataclasses.asdict(d))
    assert_charts_match(f1_network(g, drive, ld), drive.Eg, n, f1.charts(g, drive, F, ld))
