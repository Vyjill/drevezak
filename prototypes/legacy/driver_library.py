"""
driver_library.py — driver presets, a datasheet-style editor and a selector
widget, shared by the X1 and MTB-layout simulators.

Drivers are described the way datasheets give them (Thiele-Small form):
Fs, Re, Le, Qes, Qms, Vas, Sd, Xmax, rated power, plus the mounting data
the cabinet needs (cutout, mounting depth, volume taken up behind the baffle).
`to_driver()` turns that into the electromechanical values the models use:
    Cms = Vas / (rho c^2 Sd^2)      Mms = 1 / ((2 pi Fs)^2 Cms)
    Rms = 2 pi Fs Mms / Qms          Bl  = sqrt(2 pi Fs Mms Re / Qes)
so the simulated driver always reproduces the datasheet's Fs, Qes, Qms and Vas.

User drivers are saved to ../drivers.json, shared with simu_caissons.
"""
from __future__ import annotations

import json
import math
from dataclasses import asdict, dataclass, fields, replace
from pathlib import Path

from x1_model import C, RHO, Driver

LIBRARY_FILE = Path(__file__).resolve().parent.parent / "drivers.json"


@dataclass(frozen=True)
class DriverSpec:
    name: str
    Fs: float          # Hz
    Re: float          # ohm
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


# ---------------------------------------------------------------------------
# pure conversions
# ---------------------------------------------------------------------------
def to_driver(s: DriverSpec) -> Driver:
    Sd = s.Sd * 1e-4
    Cms = s.Vas * 1e-3 / (RHO * C ** 2 * Sd ** 2)
    w = 2 * math.pi * s.Fs
    Mms = 1 / (w ** 2 * Cms)
    return Driver(Re=s.Re, Le=s.Le * 1e-3, Bl=math.sqrt(w * Mms * s.Re / s.Qes), Mms=Mms,
                  Cms=Cms, Rms=w * Mms / s.Qms, Sd=Sd, xmax=s.Xmax * 1e-3,
                  displacement=s.displacement * 1e-3, cutout=s.cutout * 1e-3,
                  depth=s.depth * 1e-3, p_rated=s.Pe)


def derived(s: DriverSpec) -> dict[str, float]:
    """Values worth showing next to the inputs, to compare with the datasheet."""
    d = to_driver(s)
    return {"Mms (g)": d.Mms * 1e3, "Bl (T·m)": d.Bl, "Cms (µm/N)": d.Cms * 1e6,
            "Rms (N·s/m)": d.Rms, "Qts": s.Qes * s.Qms / (s.Qes + s.Qms),
            "Vd (L)": s.Sd * s.Xmax * 1e-4, "EBP (Hz)": s.Fs / s.Qes}


def validate(s: DriverSpec) -> list[str]:
    problems = []
    if not s.name.strip():
        problems.append("Give the driver a name")
    for f in fields(s):
        if f.name not in ("name", "note") and getattr(s, f.name) <= 0:
            problems.append(f"{f.name} must be greater than 0")
    return problems


# ---------------------------------------------------------------------------
# built-in drivers (manufacturer datasheets; estimates marked in the note)
# ---------------------------------------------------------------------------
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
)


# ---------------------------------------------------------------------------
# storage (the only file I/O)
# ---------------------------------------------------------------------------
def load_user(path: Path = LIBRARY_FILE) -> list[DriverSpec]:
    try:
        raw = json.loads(path.read_text(encoding="utf-8"))
        names = {f.name for f in fields(DriverSpec)}
        return [DriverSpec(**{k: v for k, v in r.items() if k in names}) for r in raw]
    except (FileNotFoundError, json.JSONDecodeError, TypeError):
        return []


def save_user(specs: list[DriverSpec], path: Path = LIBRARY_FILE) -> None:
    path.write_text(json.dumps([asdict(s) for s in specs], indent=2, ensure_ascii=False), encoding="utf-8")


# ---------------------------------------------------------------------------
# Qt widgets
# ---------------------------------------------------------------------------
from PySide6 import QtCore, QtWidgets  # noqa: E402  (kept after the pure part on purpose)

FIELDS = [  # attribute, label, decimals, max
    ("Fs", "Fs (Hz)", 2, 200), ("Re", "Re (Ω)", 2, 50), ("Le", "Le (mH)", 2, 20),
    ("Qes", "Qes", 3, 5), ("Qms", "Qms", 2, 50), ("Vas", "Vas (L)", 1, 5000),
    ("Sd", "Sd (cm²)", 0, 10000), ("Xmax", "Xmax (mm, one way)", 2, 60),
    ("Pe", "Rated power (W)", 0, 20000), ("cutout", "Cutout Ø (mm)", 0, 1200),
    ("depth", "Mounting depth (mm)", 0, 800), ("displacement", "Volume behind baffle (L)", 1, 200),
]


class DriverDialog(QtWidgets.QDialog):
    """Datasheet-style editor with live derived values."""

    def __init__(self, spec: DriverSpec, parent=None, title="Driver parameters"):
        super().__init__(parent)
        self.setWindowTitle(title)
        self.result_spec: DriverSpec | None = None
        form = QtWidgets.QFormLayout()
        self.name = QtWidgets.QLineEdit(spec.name)
        form.addRow("Name", self.name)
        self.boxes = {}
        for attr, label, dec, hi in FIELDS:
            b = QtWidgets.QDoubleSpinBox(); b.setDecimals(dec); b.setRange(0, hi)
            b.setValue(getattr(spec, attr)); b.valueChanged.connect(self._update)
            form.addRow(label, b); self.boxes[attr] = b
        self.note = QtWidgets.QLineEdit(spec.note)
        form.addRow("Note / source", self.note)
        self.derived = QtWidgets.QLabel(); self.derived.setTextFormat(QtCore.Qt.RichText)
        self.error = QtWidgets.QLabel(); self.error.setStyleSheet("color: #c22;")
        buttons = QtWidgets.QDialogButtonBox(QtWidgets.QDialogButtonBox.Save | QtWidgets.QDialogButtonBox.Cancel)
        buttons.accepted.connect(self._save); buttons.rejected.connect(self.reject)
        self.name.textChanged.connect(lambda _: self.error.setText(""))
        lay = QtWidgets.QVBoxLayout(self)
        lay.addLayout(form); lay.addWidget(QtWidgets.QLabel("<b>Derived (compare with the datasheet)</b>"))
        lay.addWidget(self.derived); lay.addWidget(self.error); lay.addWidget(buttons)
        self._update()

    def current(self) -> DriverSpec:
        return DriverSpec(self.name.text().strip(), *(self.boxes[a].value() for a, *_ in FIELDS),
                          note=self.note.text().strip())

    def _update(self, *_):
        s = self.current()
        self.error.setText("")
        if any(getattr(s, a) <= 0 for a, *_ in FIELDS):
            self.derived.setText("<i>Fill in every value to see the derived parameters.</i>")
            return
        self.derived.setText(" · ".join(f"{k} {v:.3g}" for k, v in derived(s).items()))

    def _save(self):
        s = self.current()
        problems = validate(s)
        if problems:
            self.error.setText(" · ".join(problems))
            return
        self.result_spec = s
        self.accept()


class DriverSelector(QtWidgets.QWidget):
    """Drop-down of built-in + saved drivers, with New / Edit / Delete."""
    changed = QtCore.Signal(object)    # emits the selected DriverSpec

    def __init__(self, parent=None, default: str = BUILTIN[0].name):
        super().__init__(parent)
        self.user = load_user()
        self.combo = QtWidgets.QComboBox()
        self.btn_new, self.btn_edit, self.btn_del = (QtWidgets.QPushButton(t) for t in ("New…", "Edit…", "Delete"))
        lay = QtWidgets.QGridLayout(self); lay.setContentsMargins(0, 0, 0, 0)
        lay.addWidget(self.combo, 0, 0, 1, 3)
        for i, b in enumerate((self.btn_new, self.btn_edit, self.btn_del)):
            lay.addWidget(b, 1, i)
        self.info = QtWidgets.QLabel(); self.info.setWordWrap(True)
        self.info.setStyleSheet("color: #666; font-size: 11px;")
        lay.addWidget(self.info, 2, 0, 1, 3)
        self.combo.currentIndexChanged.connect(self._on_select)
        self.btn_new.clicked.connect(self._new)
        self.btn_edit.clicked.connect(self._edit)
        self.btn_del.clicked.connect(self._delete)
        self._fill(default)

    # library helpers
    def specs(self) -> list[DriverSpec]:
        return list(BUILTIN) + self.user

    def selected(self) -> DriverSpec:
        return self.specs()[max(self.combo.currentIndex(), 0)]

    def _is_builtin(self, s: DriverSpec) -> bool:
        return s in BUILTIN

    def _fill(self, select: str):
        self.combo.blockSignals(True)
        self.combo.clear()
        for s in self.specs():
            self.combo.addItem(s.name + ("" if self._is_builtin(s) else "  (saved)"))
        names = [s.name for s in self.specs()]
        self.combo.setCurrentIndex(names.index(select) if select in names else 0)
        self.combo.blockSignals(False)
        self._on_select()

    def _on_select(self, *_):
        s = self.selected()
        self.btn_del.setEnabled(not self._is_builtin(s))
        d = derived(s)
        self.info.setText(f"Fs {s.Fs:g} Hz · Qts {d['Qts']:.2f} · Vas {s.Vas:g} L · Sd {s.Sd:g} cm² · "
                          f"Xmax {s.Xmax:g} mm · Vd {d['Vd (L)']:.2f} L · {s.Pe:g} W"
                          + (f"<br>{s.note}" if s.note else ""))
        self.changed.emit(s)

    def _store(self, spec: DriverSpec, replacing: str | None = None):
        names = {s.name for s in BUILTIN}
        if spec.name in names:
            spec = replace(spec, name=spec.name + " (custom)")
        self.user = [u for u in self.user if u.name not in (spec.name, replacing)] + [spec]
        save_user(self.user)
        self._fill(spec.name)

    def _new(self):
        base = replace(self.selected(), name="", note="")
        dlg = DriverDialog(base, self, "New driver")
        if dlg.exec() and dlg.result_spec:
            self._store(dlg.result_spec)

    def _edit(self):
        s = self.selected()
        start = replace(s, name=s.name + " (custom)") if self._is_builtin(s) else s
        dlg = DriverDialog(start, self, "Edit driver" + (" (saved as a copy)" if self._is_builtin(s) else ""))
        if dlg.exec() and dlg.result_spec:
            self._store(dlg.result_spec, replacing=None if self._is_builtin(s) else s.name)

    def _delete(self):
        s = self.selected()
        if self._is_builtin(s):
            return
        self.user = [u for u in self.user if u.name != s.name]
        save_user(self.user)
        self._fill(BUILTIN[0].name)
