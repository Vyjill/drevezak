"""
Driver library: datasheet-style specs, the built-in presets, and the user's
saved drivers.

Drivers are given the way datasheets give them (Thiele-Small form) plus
the mounting data the cabinet needs. `to_driver` turns a spec into the
electromechanical values the models use:

    Cms = Vas / (rho c² Sd²)        Mms = 1 / ((2 pi Fs)² Cms)
    Rms = 2 pi Fs Mms / Qms          Bl  = sqrt(2 pi Fs Mms Re / Qes)

so the simulated driver always reproduces the datasheet's Fs, Qes, Qms and Vas.

User drivers live in `drivers.json` at the project root (`LIBRARY_FILE`).
"""
from __future__ import annotations

import json
import math
from dataclasses import asdict, dataclass, fields
from pathlib import Path

from .acoustics import C, RHO, Driver

LIBRARY_FILE = Path(__file__).resolve().parent.parent / "drivers.json"


@dataclass(frozen=True)
class DriverSpec:
    name: str
    Fs: float          # Hz
    Re: float          # Ω
    Le: float          # mH
    Qes: float
    Qms: float
    Vas: float         # litres
    Sd: float          # cm²
    Xmax: float        # mm, one way
    Pe: float          # W, rated (AES / nominal)
    cutout: float      # mm
    depth: float       # mm, mounting depth behind the baffle
    displacement: float  # litres taken up behind the baffle
    note: str = ""


def to_driver(s: DriverSpec) -> Driver:
    """Converts datasheet spec `s` to the SI electromechanical `Driver` the models use."""
    Sd = s.Sd * 1e-4
    Cms = s.Vas * 1e-3 / (RHO * C ** 2 * Sd ** 2)
    w = 2 * math.pi * s.Fs
    Mms = 1 / (w ** 2 * Cms)
    return Driver(Re=s.Re, Le=s.Le * 1e-3, Bl=math.sqrt(w * Mms * s.Re / s.Qes), Mms=Mms,
                  Cms=Cms, Rms=w * Mms / s.Qms, Sd=Sd, xmax=s.Xmax * 1e-3,
                  displacement=s.displacement * 1e-3, cutout=s.cutout * 1e-3,
                  depth=s.depth * 1e-3, p_rated=s.Pe)


def derived(s: DriverSpec) -> dict[str, float]:
    """Values derived from spec `s`, labelled with units, to check against the datasheet."""
    d = to_driver(s)
    return {"Mms (g)": d.Mms * 1e3, "Bl (T·m)": d.Bl, "Cms (µm/N)": d.Cms * 1e6,
            "Rms (N·s/m)": d.Rms, "Qts": s.Qes * s.Qms / (s.Qes + s.Qms),
            "Vd (L)": s.Sd * s.Xmax * 1e-4, "EBP (Hz)": s.Fs / s.Qes}


def validate(s: DriverSpec) -> list[str]:
    """Lists what is wrong with spec `s`: an empty name or a value that is not > 0. Empty if valid."""
    problems = []
    if not s.name.strip():
        problems.append("Give the driver a name")
    for f in fields(s):
        if f.name not in ("name", "note") and getattr(s, f.name) <= 0:
            problems.append(f"{f.name} must be greater than 0")
    return problems


# Manufacturer datasheets, or a published measurement where there is none; estimated values are flagged in the note.
BUILTIN: tuple[DriverSpec, ...] = (
    DriverSpec("RCF LF18G401", 33, 4.8, 1.8, 0.30, 7.6, 268, 1220, 9, 900, 424, 205, 7,
               "RCF datasheet"),
    DriverSpec("B&C 18SW115-8", 32, 5.3, 1.9, 0.32, 5.6, 187, 1210, 14, 1700, 422, 242, 6,
               "B&C datasheet; displacement estimated"),
    DriverSpec("Faital Pro 18XL1800", 29, 5.35, 2.04, 0.42, 9.9, 215.5, 1187, 20.17, 1600, 422, 230, 7,
               "Faital datasheet; cutout, depth and displacement estimated"),
    DriverSpec("18 Sound 21NLW9601 (8 Ω)", 37, 5.9, 3.1, 0.31, 5.5, 175, 1662, 14, 1800, 492, 232, 9.2,
               "18 Sound datasheet"),
    DriverSpec("B&C 21SW152-8", 32, 6.0, 2.2, 0.38, 6.4, 200, 1680, 15, 2000, 508, 261, 16,
               "B&C datasheet"),
    DriverSpec("Faital Pro 21XL3000", 30, 5.9, 1.25, 0.25, 8.8, 284.6, 1744, 17.67, 3000, 508, 270, 12,
               "Faital datasheet (Xmax includes fringe field); cutout, depth, displacement estimated"),
    DriverSpec("Eminence NSW6021-6", 29.35, 3.8, 1.38, 0.31, 15.35, 224.6, 1642, 21, 2500, 495, 264, 10.7,
               "Eminence datasheet; cutout estimated"),
    DriverSpec("Dayton Audio UMII18-22 (coils in series)", 22, 4.2, 1.15, 0.67, 2.53, 248.2, 1184, 28, 1200, 427, 258, 6.9,
               "Dayton datasheet (series wiring); cutout/depth from retailer listings, displacement estimated"),
    DriverSpec("B&C 21DS115-8", 30, 5.1, 4.6, 0.24, 10.0, 269, 1680, 15, 1700, 508, 255, 15,
               "B&C datasheet"),
    DriverSpec("LaVoce SAN214.50", 33, 5.2, 4.7, 0.29, 6.14, 218, 1690, 15.4, 1700, 495, 259, 10.3,
               "LaVoce datasheet; cutout estimated"),
    DriverSpec("18 Sound 15NMB1000 (8 Ω)", 46, 5.3, 0.89, 0.24, 8.3, 124, 855, 6.5, 900, 357, 174, 4,
               "18 Sound datasheet; displacement estimated"),
    DriverSpec("the box 15LB100-8W", 40.9, 5.5, 1.4, 0.35, 7.13, 113.5, 895, 6, 500, 355, 170, 5,
               "No datasheet: T/S from a 2012 paforum.de measurement, Sd derived from Vas and Cms; "
               "Xmax, cutout, depth and displacement estimated"),
)


def load_user(path: Path = LIBRARY_FILE) -> list[DriverSpec]:
    """Reads the saved drivers from `path`. Unknown keys are dropped; a missing or unreadable file gives []."""
    try:
        raw = json.loads(path.read_text(encoding="utf-8"))
        names = {f.name for f in fields(DriverSpec)}
        return [DriverSpec(**{k: v for k, v in r.items() if k in names}) for r in raw]
    except (FileNotFoundError, json.JSONDecodeError, TypeError):
        return []


def save_user(specs: list[DriverSpec], path: Path = LIBRARY_FILE) -> None:
    """Overwrites `path` with `specs` as a JSON list."""
    path.write_text(json.dumps([asdict(s) for s in specs], indent=2, ensure_ascii=False), encoding="utf-8")
