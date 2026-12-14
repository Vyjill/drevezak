"""Writes fixture.json: the prototypes' volumes, warnings, tunings and charts for the
custom enclosure types, which `src/tests.rs` compares with drevezak-cabinets.

Run from the repository root with numpy and scipy installed (no drevezak needed):

    python crates/drevezak-cabinets/tests/make_fixture.py
"""
from __future__ import annotations

import dataclasses
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2] / "prototypes"
sys.path[:0] = [str(ROOT), str(ROOT / "legacy")]

import f1_model as f1  # noqa: E402
import x1_model as legacy  # noqa: E402
from simu_caissons import acoustics as ac  # noqa: E402
from simu_caissons.drivers import BUILTIN, to_driver  # noqa: E402
from simu_caissons.models import mirrored, mtb, x1  # noqa: E402

F = ac.frequencies(10, 500, 20)
DRIVERS = [BUILTIN[0], BUILTIN[3]]  # 424 mm and 492 mm cutouts
CABINETS = [1, 2]

# prototype attribute -> drevezak-cabinets key
KEYS = {
    "x1": {"L": "length", "H": "height", "W": "width"},
    "mirrored": {"W": "width", "H": "height", "D": "depth"},
    "mtb": {"W": "width", "H": "height", "D": "depth"},
    "f1": {"W": "width", "L": "length", "D": "height"},
}


def values(kind: str, g) -> dict[str, float]:
    return {KEYS[kind].get(k, k): v for k, v in dataclasses.asdict(g).items()}


def floats(nt) -> dict[str, float]:
    return {k: float(v) for k, v in nt._asdict().items() if k != "warnings" and not hasattr(v, "_asdict")}


def curves(c, n_cabinets: int) -> dict:
    return {
        "spl": {k: v.tolist() for k, v in c.spl.items()},
        "air_velocity": {k: v.tolist() for k, v in c.air_velocity.items()},
        "impedance_re": c.Ze.real.tolist(),
        "impedance_im": c.Ze.imag.tolist(),
        "excursion": c.excursion.tolist(),
    }


def cases():
    for spec in DRIVERS:
        d = to_driver(spec)
        geos = [("default", x1.Geometry()), *x1.PRESETS.items(), ("too narrow", dataclasses.replace(x1.Geometry(), W=0.40))]
        for name, g in geos:
            for side in (1, 2):
                v = x1.volumes(g, side, d)
                for n in CABINETS:
                    drive = x1.Drive(drivers_side_by_side=side, n_cabinets=n)
                    yield dict(type="x1", name=name, values={**values("x1", g), "drivers": side}, driver=spec,
                               cabinets=n, volumes=floats(v), warnings=list(v.warnings),
                               tuning=x1.charts(g, drive, F, d).tuning, charts=curves(x1.charts(g, drive, F, d), n))
        geos = [("default", mirrored.Geometry()), ("reference", mirrored.REFERENCE),
                ("cramped", dataclasses.replace(mirrored.Geometry(), baffle_x=0.42, rear_port_l=0.7))]
        for name, g in geos:
            v = mirrored.volumes(g, d)
            for n in CABINETS:
                c = mirrored.charts(g, mirrored.Drive(n_cabinets=n), F, d)
                tuning = {"rear": ac.helmholtz(2 * v.back_each, g.rear_port_w * g.D, 2, g.rear_port_l),
                          "front quarter-wave": ac.C / (4 * g.H)}
                yield dict(type="mirrored", name=name, values=values("mirrored", g), driver=spec, cabinets=n,
                           volumes={**floats(v.front), **floats(v)}, warnings=list(v.warnings), tuning=tuning,
                           charts=curves(c, n))
        geos = [("default", mtb.Geometry()), *mtb.PRESETS.items(),
                ("shallow", dataclasses.replace(mtb.Geometry(), D=0.40, back_x=0.62))]
        for name, g in geos:
            v = mtb.volumes(g, d)
            for n in CABINETS:
                c = mtb.charts(g, mtb.Drive(n_cabinets=n), F, d)
                yield dict(type="mtb", name=name, values=values("mtb", g), driver=spec, cabinets=n,
                           volumes={**floats(v.cone), **floats(v)}, warnings=list(v.warnings), tuning=c.tuning,
                           charts=curves(c, n))
        ld = legacy.Driver(**dataclasses.asdict(d))
        geos = [("default", f1.F1Geometry()), ("long lips", dataclasses.replace(f1.F1Geometry(), lip=0.6, D=0.40))]
        for name, g in geos:
            v = f1.volumes(g, ld)
            for n in CABINETS:
                c = f1.charts(g, f1.F1Drive(n_cabinets=n), F, ld)
                yield dict(type="f1", name=name, values=values("f1", g), driver=spec, cabinets=n,
                           volumes={**floats(v.cone), **floats(v)}, warnings=list(v.warnings),
                           tuning={k: float(x) for k, x in c.tuning.items()}, charts=curves(c, n))


def main() -> None:
    out = []
    for case in cases():
        case["driver"] = dataclasses.asdict(case["driver"])
        case["tuning"] = {k: float(x) for k, x in case["tuning"].items()}
        out.append(case)
    (HERE / "fixture.json").write_text(json.dumps({"freqs": F.tolist(), "cases": out}))
    print(f"{len(out)} cases")


if __name__ == "__main__":
    main()
