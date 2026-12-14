"""
Driver picker for the simulator windows: a drop-down of built-in and saved
drivers with New / Edit / Delete, and the datasheet-style editor dialog.
Built-in drivers are never changed: editing one saves a copy.
"""
from __future__ import annotations

from dataclasses import replace

from PySide6 import QtCore, QtWidgets

from ..drivers import BUILTIN, DriverSpec, derived, load_user, save_user, validate

FIELDS = [  # attribute, label, decimals, max
    ("Fs", "Fs (Hz)", 2, 200), ("Re", "Re (Ω)", 2, 50), ("Le", "Le (mH)", 2, 20),
    ("Qes", "Qes", 3, 5), ("Qms", "Qms", 2, 50), ("Vas", "Vas (L)", 1, 5000),
    ("Sd", "Sd (cm²)", 0, 10000), ("Xmax", "Xmax (mm, one way)", 2, 60),
    ("Pe", "Rated power (W)", 0, 20000), ("cutout", "Cutout Ø (mm)", 0, 1200),
    ("depth", "Mounting depth (mm)", 0, 800), ("displacement", "Volume behind baffle (L)", 1, 200),
]


class DriverDialog(QtWidgets.QDialog):
    """Datasheet-style editor for `spec`, showing the derived values live.

    After `exec()`, `result_spec` holds the saved spec, or None if cancelled.
    """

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
    """Drop-down of built-in and saved drivers, with New / Edit / Delete.

    Starts on the driver named `default`. Emits `changed(DriverSpec)` on every
    selection, including the initial one (before any slot can be connected).
    Saved drivers are written to `drivers.LIBRARY_FILE` on every change.
    """
    changed = QtCore.Signal(object)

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

    def specs(self) -> list[DriverSpec]:
        return list(BUILTIN) + self.user

    def selected(self) -> DriverSpec:
        return self.specs()[max(self.combo.currentIndex(), 0)]

    def _fill(self, select: str):
        self.combo.blockSignals(True)
        self.combo.clear()
        for s in self.specs():
            self.combo.addItem(s.name + ("" if s in BUILTIN else "  (saved)"))
        names = [s.name for s in self.specs()]
        self.combo.setCurrentIndex(names.index(select) if select in names else 0)
        self.combo.blockSignals(False)
        self._on_select()

    def _on_select(self, *_):
        s = self.selected()
        self.btn_del.setEnabled(s not in BUILTIN)
        d = derived(s)
        self.info.setText(f"Fs {s.Fs:g} Hz · Qts {d['Qts']:.2f} · Vas {s.Vas:g} L · Sd {s.Sd:g} cm² · "
                          f"Xmax {s.Xmax:g} mm · Vd {d['Vd (L)']:.2f} L · {s.Pe:g} W"
                          + (f"<br>{s.note}" if s.note else ""))
        self.changed.emit(s)

    def _store(self, spec: DriverSpec, replacing: str | None = None):
        """Saves `spec`, replacing the saved driver named `replacing` if given; a built-in name gets ' (custom)'."""
        if spec.name in {s.name for s in BUILTIN}:
            spec = replace(spec, name=spec.name + " (custom)")
        self.user = [u for u in self.user if u.name not in (spec.name, replacing)] + [spec]
        save_user(self.user)
        self._fill(spec.name)

    def _new(self):
        dlg = DriverDialog(replace(self.selected(), name="", note=""), self, "New driver")
        if dlg.exec() and dlg.result_spec:
            self._store(dlg.result_spec)

    def _edit(self):
        s = self.selected()
        builtin = s in BUILTIN
        start = replace(s, name=s.name + " (custom)") if builtin else s
        dlg = DriverDialog(start, self, "Edit driver" + (" (saved as a copy)" if builtin else ""))
        if dlg.exec() and dlg.result_spec:
            self._store(dlg.result_spec, replacing=None if builtin else s.name)

    def _delete(self):
        s = self.selected()
        if s in BUILTIN:
            return
        self.user = [u for u in self.user if u.name != s.name]
        save_user(self.user)
        self._fill(BUILTIN[0].name)
