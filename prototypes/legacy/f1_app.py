"""
f1_app.py — real-time GUI for the F1 InfraBass (4th-order bandpass: two
drivers on facing baffles, cones into a shared tapered chamber that vents
through one front slot, magnets in two sealed side chambers).

The section is drawn like the plan, front at the top. Drag the red handles
on the right side (the left mirrors it): the baffle's foot along the back
panel, and the inner end of the lip wall (slot width and lip length).
Sliders, driver selector and arrays update the eight charts instantly.

    pip install PySide6 pyqtgraph numpy scipy
    python3 f1_app.py
    (needs x1_model.py, x1true_app.py, x1true_model.py, driver_library.py
     and f1_model.py alongside)
"""
from __future__ import annotations

import sys
from dataclasses import replace

import numpy as np
import pyqtgraph as pg
from PySide6 import QtCore, QtWidgets

import driver_library as lib
import f1_model as m
from x1true_app import ChartGrid, poly_item

F = m.frequencies(10, 500, 500)
PANEL = (200, 160, 100)
COL = {"front slot": (30, 30, 30), "Xmax limit": (200, 40, 40), "Thermal limit": (120, 60, 180)}
OVERLAY = {1: (150, 150, 150), 2: (60, 170, 90), 4: (150, 80, 200), 8: (230, 150, 20)}

PRESETS = {"F1 InfraBass plan (1326 × 723 × 496 outside)": m.F1Geometry()}

SLIDERS = [
    ("Box (internal)", [
        ("Width", "W", 700, 2000, 1000, "mm"),
        ("Depth, front to back", "L", 400, 1200, 1000, "mm"),
        ("Height", "D", 300, 1000, 1000, "mm"),
    ]),
    ("Driver baffles", [
        ("Foot on the back panel, from centre", "back_x", 30, 900, 1000, "mm"),
        ("Driver along baffle", "driver_pos", 20, 80, 100, "×"),
    ]),
    ("Front slot", [
        ("Slot width", "slot_w", 30, 500, 1000, "mm"),
        ("Lip walls inside the box", "lip", 0, 500, 1000, "mm"),
    ]),
]


class SectionView(pg.PlotWidget):
    """Plan view, front at the top (y = 0 is the inside of the front panel)."""
    moved = QtCore.Signal(float, float, float)   # back_x, lip corner x, lip corner y

    def __init__(self):
        super().__init__()
        self.setBackground("w"); self.setAspectLocked(True); self.invertY(True)
        self.hideAxis("left"); self.hideAxis("bottom"); self.setMouseEnabled(False, False)
        self.items, self._g, self._lock, self._extent = [], None, False, None
        style = dict(movable=True, size=14, pen=pg.mkPen("r", width=2), brush=(255, 80, 80, 120))
        self.h_back, self.h_lip = pg.TargetItem(**style), pg.TargetItem(**style)
        for h in (self.h_back, self.h_lip):
            self.addItem(h); h.setZValue(10); h.sigPositionChanged.connect(self._on_drag)
        self.lab_front = pg.TextItem("front (slot)", color=(90, 90, 90), anchor=(0.5, 1))
        self.lab_back = pg.TextItem("back", color=(90, 90, 90), anchor=(0.5, 0))
        self.addItem(self.lab_front); self.addItem(self.lab_back)

    def _on_drag(self, *_):
        if self._lock or self._g is None:
            return
        self._lock = True
        self.h_back.setPos(self.h_back.pos().x(), self._g.L)
        self._lock = False
        p = self.h_lip.pos()
        self.moved.emit(float(self.h_back.pos().x()), float(p.x()), float(p.y()))

    def _add(self, it):
        self.addItem(it); self.items.append(it)

    def _line(self, xs, ys, width=3, color=PANEL):
        self._add(pg.PlotDataItem(xs, ys, pen=pg.mkPen(color, width=width)))

    def draw(self, g: m.F1Geometry, warn: bool, driver=m.LF18G401):
        self._g = g
        for it in self.items:
            self.removeItem(it)
        self.items = []
        W2, L, t = g.W / 2, g.L, g.t
        xf, xb, sw, lip = m.front_x(g), g.back_x, g.slot_w, g.lip
        self._add(poly_item([(-W2, 0), (W2, 0), (W2, L), (-W2, L)], (120, 210, 120, 90)))      # sealed magnet chambers
        self._add(poly_item([(-xf, lip), (xf, lip), (xb, L), (-xb, L)], (120, 170, 240, 160)))  # cone chamber
        self._add(poly_item([(-sw / 2, -t), (sw / 2, -t), (sw / 2, lip), (-sw / 2, lip)],
                            (245, 225, 70, 220)))                                               # slot duct
        # outer box: front panel open at the slot; lip walls
        self._line([-W2, -W2, W2, W2], [0, L, L, 0], width=4)
        for s in (-1, 1):
            self._line([s * (sw / 2 + t / 2), s * W2], [0, 0], width=4)
            self._line([s * (sw / 2 + t / 2)] * 2, [0, lip], width=4)
            self._line([s * W2] * 2, [0.35 * L, 0.95 * L], width=2, color=(150, 150, 150))  # access panel
        # baffles and drivers (frame on the outer face, cone firing to the centre)
        col = (220, 60, 60) if warn else (60, 60, 60)
        c, u, n, _ = m.driver_frame(g)
        r, dep = driver.cutout / 2, driver.depth
        for s in (-1, 1):
            self._line([s * xf, s * xb], [lip, L], width=5, color=col)
            cc, uu, nn = np.array([s * c[0], c[1]]), np.array([s * u[0], u[1]]), np.array([s * n[0], n[1]])
            pt = lambda a, k: tuple(cc + uu * a + nn * k)
            self._add(poly_item([pt(r, 0), pt(-r, 0), pt(-0.08, dep * 0.6), pt(0.08, dep * 0.6)],
                                (240, 112, 112, 220), (90, 30, 30)))
            self._add(poly_item([pt(0.1, dep * 0.6), pt(-0.1, dep * 0.6), pt(-0.1, dep), pt(0.1, dep)],
                                (70, 70, 70, 230)))
        self._lock = True
        self.h_back.setPos(xb, L); self.h_lip.setPos(sw / 2 + t, lip)
        self._lock = False
        self.lab_front.setPos(0, -0.03); self.lab_back.setPos(0, L + 0.01)
        if self._extent != (g.W, L):
            self._extent = (g.W, L)
            self.disableAutoRange()
            self.setRange(xRange=(-W2 - 0.05, W2 + 0.05), yRange=(-0.1, L + 0.08), padding=0)


class Charts(ChartGrid):
    TITLES = ChartGrid.TITLES[:6] + ["Air velocity in the slot (m/s rms)", "Max SPL (dB)"]

    def update_charts(self, c):
        for name, v in c.spl.items():
            self.curve(0, name, COL[name], 2.5).setData(F, v)
        for name, v in c.power.items():
            self.curve(1, name, COL[name], 2.5).setData(F, v)
        self.curve(2, "phase", (30, 30, 30)).setData(F, c.phase)
        self.curve(3, "gd", (30, 30, 30)).setData(F, c.group_delay)
        self.curve(4, "Z", (30, 30, 30)).setData(F, np.abs(c.Ze))
        self.curve(5, "x", (30, 30, 30)).setData(F, c.excursion)
        for name, v in c.air_velocity.items():
            self.curve(6, name, COL[name]).setData(F, v)
        for name, v in c.max_spl.items():
            self.curve(7, name, COL[name]).setData(F, v)

    def fit_levels(self, c, extra=()):
        peak = lambda arrs: np.nanmax([np.nanmax(np.where(np.isfinite(x), x, np.nan)) for x in arrs])
        top = np.ceil((peak([c.spl["front slot"], *extra]) + 5) / 5) * 5
        for i in (0, 1):
            self.plots[i].setYRange(top - 60, top, padding=0)
        top_max = np.ceil((peak([np.minimum(*c.max_spl.values())]) + 8) / 5) * 5
        self.plots[7].setYRange(top_max - 50, top_max, padding=0)


class MainWindow(QtWidgets.QMainWindow):
    def __init__(self):
        super().__init__()
        self.geo, self.drive, self.sliders = m.F1Geometry(), m.F1Drive(), {}
        self.driver_sel = lib.DriverSelector()
        self.driver = lib.to_driver(self.driver_sel.selected())
        self.driver_sel.changed.connect(self._on_driver)
        self.setWindowTitle(f"F1 InfraBass (4th-order bandpass) — 2 × {self.driver_sel.selected().name}")

        self.section = SectionView(); self.section.moved.connect(self._on_drag)
        self.info = QtWidgets.QLabel(); self.info.setWordWrap(True)
        self.info.setTextFormat(QtCore.Qt.RichText)
        self.info.setStyleSheet("QLabel { background: white; color: #111; padding: 6px; }")

        controls = QtWidgets.QWidget(); form = QtWidgets.QVBoxLayout(controls)
        drv_box = QtWidgets.QGroupBox("Driver (2 per cabinet, parallel)")
        QtWidgets.QVBoxLayout(drv_box).addWidget(self.driver_sel)
        form.addWidget(drv_box)
        box = QtWidgets.QGroupBox("Configuration"); tg = QtWidgets.QGridLayout(box)
        self.preset = QtWidgets.QComboBox(); self.preset.addItems(list(PRESETS))
        self.preset.currentTextChanged.connect(self._on_preset)
        self.n_cab = QtWidgets.QComboBox(); self.n_cab.addItems(["1", "2", "4", "8"])
        self.n_cab.currentIndexChanged.connect(self._on_drive)
        self.volt = QtWidgets.QDoubleSpinBox(); self.volt.setRange(1, 150); self.volt.setDecimals(2)
        self.volt.setValue(2.83); self.volt.setSuffix(" V"); self.volt.valueChanged.connect(self._on_drive)
        self.overlay = QtWidgets.QCheckBox("Overlay 1 / 2 / 4 / 8 cabinets on SPL")
        self.overlay.toggled.connect(lambda _: self.refresh())
        for r, (lab, w) in enumerate([("Preset", self.preset), ("Cabinets in the array", self.n_cab),
                                      ("Voltage per cabinet", self.volt)]):
            tg.addWidget(QtWidgets.QLabel(lab), r, 0); tg.addWidget(w, r, 1)
        tg.addWidget(self.overlay, 3, 0, 1, 2)
        form.addWidget(box)
        for group, items in SLIDERS:
            gb = QtWidgets.QGroupBox(group); grid = QtWidgets.QGridLayout(gb)
            for row, spec in enumerate(items):
                label, attr, lo, hi, scale, unit = spec
                s = QtWidgets.QSlider(QtCore.Qt.Horizontal); s.setRange(lo, hi)
                val = QtWidgets.QLabel(); val.setMinimumWidth(70)
                grid.addWidget(QtWidgets.QLabel(label), row, 0); grid.addWidget(s, row, 1); grid.addWidget(val, row, 2)
                self.sliders[attr] = (s, val, spec)
                s.valueChanged.connect(lambda _v, a=attr: self._on_slider(a))
            form.addWidget(gb)
        form.addStretch(1)
        scroll = QtWidgets.QScrollArea(); scroll.setWidget(controls); scroll.setWidgetResizable(True)

        left = QtWidgets.QSplitter(QtCore.Qt.Vertical)
        for w in (self.section, self.info, scroll):
            left.addWidget(w)
        left.setSizes([330, 130, 460])
        self.charts = Charts()
        split = QtWidgets.QSplitter(); split.addWidget(left); split.addWidget(self.charts)
        split.setSizes([500, 1000])
        self.setCentralWidget(split); self.resize(1550, 980)
        self._sync(); self.refresh()

    # --- state -------------------------------------------------------------
    def _sync(self):
        for attr, (s, val, spec) in self.sliders.items():
            v = getattr(self.geo, attr)
            s.blockSignals(True); s.setValue(int(round(v * spec[4]))); s.blockSignals(False)
            val.setText(f"{v * 1000:.0f} mm" if spec[5] == "mm" else f"{v:.2f}")

    def _on_slider(self, attr):
        s, _, spec = self.sliders[attr]
        self.geo = replace(self.geo, **{attr: s.value() / spec[4]})
        self._sync(); self.refresh()

    def _on_drag(self, x_back, x_lip, y_lip):
        g = self.geo
        self.geo = replace(g, back_x=float(np.clip(x_back, 0.03, g.W / 2 - 0.03)),
                           slot_w=float(np.clip(2 * (x_lip - g.t), 0.02, g.W / 2)),
                           lip=float(np.clip(y_lip, 0.0, g.L - 0.15)))
        self._sync(); self.refresh()

    def _on_preset(self, name):
        self.geo = PRESETS[name]; self._sync(); self.refresh()

    def _on_driver(self, spec):
        self.driver = lib.to_driver(spec)
        self.setWindowTitle(f"F1 InfraBass (4th-order bandpass) — 2 × {spec.name}")
        if hasattr(self, "charts"):
            self.refresh()

    def _on_drive(self, *_):
        self.drive = m.F1Drive(Eg=self.volt.value(), n_cabinets=int(self.n_cab.currentText()))
        self.refresh()

    # --- view --------------------------------------------------------------
    def refresh(self):
        c = m.charts(self.geo, self.drive, F, self.driver)
        self.section.draw(self.geo, bool(c.volumes.warnings), self.driver)
        self.charts.update_charts(c)
        extra = []
        for n, col in OVERLAY.items():
            data = (m.charts(self.geo, replace(self.drive, n_cabinets=n), F, self.driver).spl["front slot"]
                    if self.overlay.isChecked() else None)
            self.charts.set_extra(f"{n} cab.", col, data)
            extra += [data] if data is not None else []
        self.charts.fit_levels(c, extra)
        self.charts.set_xmax(self.driver.xmax * 1e3)
        self._info(c)

    def _info(self, c):
        g, v, t = self.geo, c.volumes, c.tuning
        spl = c.spl["front slot"]
        lim = np.minimum(*c.max_spl.values())
        sel = (F > 15) & (F < 300)
        pk = np.nanmax(spl[sel])
        above = F[sel][spl[sel] >= pk - 3]
        band = (F >= above.min()) & (F <= above.max())
        cone = v.cone
        warn = "".join(f"<br><b style='color:#c22'>⚠ {w}</b>" for w in v.warnings)
        self.info.setText(
            f"<b>Cabinet</b> {g.W * 1000:.0f} × {g.L * 1000:.0f} × {g.D * 1000:.0f} mm inside "
            f"({(g.W + 2 * g.t) * 1000:.0f} × {(g.L + 2 * g.t) * 1000:.0f} × {(g.D + 2 * g.t) * 1000:.0f} outside) · "
            f"baffles {v.baffle_len * 100:.1f} cm at {v.baffle_angle:.1f}°<br>"
            f"<b>Cone chamber</b> {cone.volume * 1e3:.0f} L · slot {g.slot_w * 1000:.0f} × {g.D * 1000:.0f} mm, "
            f"{m.slot_length(g) * 1000:.0f} mm long · Helmholtz ≈ {t['slot']:.0f} Hz · back "
            f"{cone.S_back * 1e4:.0f} → drivers {cone.S_driver * 1e4:.0f} → lip {cone.S_inlet * 1e4:.0f} cm²<br>"
            f"<b>Magnet chambers</b> sealed, 2 × {v.magnet_each * 1e3:.0f} L · fc {t['fc']:.1f} Hz, Qtc {t['Qtc']:.2f}<br>"
            f"−3 dB {above.min():.0f}–{above.max():.0f} Hz · peak {pk:.1f} dB at {self.drive.Eg:.2f} V · "
            f"max SPL in that band ≥ {lim[band].min():.1f} dB · {self.drive.n_cabinets} cabinet(s)"
            f"{warn}")


def main():
    pg.setConfigOptions(antialias=True)
    app = QtWidgets.QApplication(sys.argv)
    w = MainWindow(); w.show()
    sys.exit(app.exec())


if __name__ == "__main__":
    main()
