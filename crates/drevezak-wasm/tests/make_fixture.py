"""Writes fixture.json: NetworkSpecs and what the native solver (Python bindings) gives for them.

wasm.test.mjs checks the WASM build against it. Rerun after any change to the physics:
    maturin develop --release && python crates/drevezak-wasm/tests/make_fixture.py
"""
import json
from pathlib import Path

import numpy as np

import drevezak as dz

LF18G401 = {"re": 4.8, "le": 1.8e-3, "bl": 24.6, "mms": 0.182, "cms": 1.28e-4, "rms": 4.97,
            "sd": 0.122, "xmax": 9e-3, "pRated": 900.0}
TS = {"fs": 33.0, "re": 4.8, "le": 1.8e-3, "qes": 0.30, "qms": 7.6, "vas": 0.268, "sd": 0.122,
      "xmax": 9e-3, "pRated": 900.0}

SPECS = {
    "vented box with leak": {"elements": [
        {"type": "driver", "front": "front", "rear": "box", "driver": LF18G401},
        {"type": "radiator", "node": "front", "area": 0.122, "name": "cone"},
        {"type": "chamber", "node": "box", "volume": 0.12},
        {"type": "duct", "a": "box", "b": "port", "area": 0.02, "length": 0.3},
        {"type": "radiator", "node": "port", "area": 0.02, "name": "port"},
        {"type": "branch", "a": "box", "b": "ground", "resistance": 5e4},
    ]},
    "Par horn with passive radiators": {"air": {"rho": 1.18, "c": 346.0}, "elements": [
        {"type": "driver", "front": "throat", "rear": "back", "driver": LF18G401, "count": 2},
        {"type": "par", "a": "throat", "b": "stub", "areaA": 0.25, "areaB": 0.1, "length": 0.3},
        {"type": "par", "a": "throat", "b": "mouth", "areaA": 0.25, "areaB": 0.6, "length": 1.2},
        {"type": "radiator", "node": "mouth", "area": 0.6, "name": "mouth"},
        {"type": "chamber", "node": "back", "volume": 0.08},
        {"type": "branch", "a": "back", "b": "pr", "resistance": 200, "mass": 40, "compliance": 3e-7},
        {"type": "radiator", "node": "pr", "area": 0.1, "name": "passive radiators", "count": 2},
    ]},
}
FREQS = np.geomspace(10, 2000, 60)
EG = 2.83


def native(spec: dict) -> tuple[dz.Network, dict[str, int]]:
    """Builds `spec` with the Python bindings; returns the network and its node indices by name."""
    air = spec.get("air", {})
    net = dz.Network(**air)
    nodes = {"ground": dz.GROUND}

    def n(name: str) -> int:
        if name not in nodes:
            nodes[name] = net.node()
        return nodes[name]

    for e in spec["elements"]:
        match e:
            case {"type": "chamber"}: net.chamber(n(e["node"]), e["volume"])
            case {"type": "branch"}: net.branch(n(e["a"]), n(e["b"]), resistance=e.get("resistance", 0.0),
                                                mass=e.get("mass", 0.0), compliance=e.get("compliance"))
            case {"type": "duct"}: net.duct(n(e["a"]), n(e["b"]), e["area"], e["length"])
            case {"type": "par"}: net.par(n(e["a"]), n(e["b"]), e["areaA"], e["areaB"], e["length"])
            case {"type": "radiator"}: net.radiator(n(e["node"]), e["area"], e["name"], e.get("count", 1))
            case {"type": "driver"}:
                d = e["driver"]
                drv = dz.Driver(re=d["re"], le=d["le"], bl=d["bl"], mms=d["mms"], cms=d["cms"], rms=d["rms"],
                                sd=d["sd"], xmax=d["xmax"], p_rated=d["pRated"])
                net.driver(drv, n(e["front"]), n(e["rear"]), e.get("count", 1))
    return net, nodes


def cplx(z: np.ndarray) -> dict:
    return {"re": z.real.tolist(), "im": z.imag.tolist()}


def expected(spec: dict) -> dict:
    net, nodes = native(spec)
    s = net.solve(FREQS, EG)
    c = s.charts()
    outlets = [k for k in c.spl if k != "combined"]
    return {
        "charts": {
            "spl": c.spl["combined"].tolist(), "power": c.power["combined"].tolist(),
            "phase": c.phase.tolist(), "groupDelay": c.group_delay.tolist(),
            "impedance": np.abs(c.impedance).tolist(), "impedancePhase": np.degrees(np.angle(c.impedance)).tolist(),
            "outlets": [{"name": k, "spl": c.spl[k].tolist(), "power": c.power[k].tolist(),
                         "airVelocity": c.air_velocity[k].tolist()} for k in outlets],
            "excursion": [x.tolist() for x in c.excursion],
            "xmaxLimit": c.max_spl["Xmax limit"].tolist(), "thermalLimit": c.max_spl["Thermal limit"].tolist(),
        },
        "solution": {
            "pressure": {name: cplx(s.pressure[i]) for name, i in nodes.items() if name != "ground"},
            "flow": [cplx(f) for f in s.flow],
        },
    }


def main() -> None:
    d = dz.Driver.from_thiele_small(fs=TS["fs"], re=TS["re"], le=TS["le"], qes=TS["qes"], qms=TS["qms"],
                                    vas=TS["vas"], sd=TS["sd"], xmax=TS["xmax"], p_rated=TS["pRated"])
    fixture = {
        "freqs": FREQS.tolist(), "eg": EG,
        "thieleSmall": {"input": TS, "driver": {"re": d.re, "le": d.le, "bl": d.bl, "mms": d.mms, "cms": d.cms,
                                                "rms": d.rms, "sd": d.sd, "xmax": d.xmax, "pRated": d.p_rated}},
        "cases": [{"name": name, "spec": spec, **expected(spec)} for name, spec in SPECS.items()],
    }
    out = Path(__file__).with_name("fixture.json")
    out.write_text(json.dumps(fixture, allow_nan=False, separators=(",", ":")))
    print(f"wrote {out} ({out.stat().st_size // 1024} KiB)")


if __name__ == "__main__":
    main()
