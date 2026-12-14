"""
x1true_app.py — real-time GUI for an X1-style parallel 6th-order bandpass
(Rog Mogale layout) with LF18G401 drivers, single or double (side by side).

Drag the handles on the side section:
  - the shelf corner (where the shelf turns into the slope) moves freely,
  - the slope's lower end is the inner top corner of the bottom slot duct:
    dragging it sets that duct's length and slot height.
Every slider, preset and option updates the eight charts instantly.

    pip install PySide6 pyqtgraph numpy scipy
    python3 x1true_app.py        (needs x1_model.py and x1true_model.py alongside)
"""
from __future__ import annotations

import sys
from dataclasses import replace

import numpy as np
import pyqtgraph as pg
from PySide6 import QtCore, QtGui, QtWidgets

import driver_library as lib

import x1_model as mirrored
import x1true_model as m

F = m.frequencies(10, 500, 500)
PANEL = (200, 160, 100)
COL = {"combined": (30, 30, 30), "top slot": (40, 120, 220), "bottom slot": (220, 90, 40),
       "Xmax limit": (200, 40, 40), "Thermal limit": (120, 60, 180)}
OVERLAY = {1: (150, 150, 150), 2: (60, 170, 90), 4: (150, 80, 200), 8: (230, 150, 20)}

PRESETS = {
    "Rog's box size: most output": replace(
        m.X1Geometry(), shelf_y=0.313, shelf_x=0.010, driver_pos=0.50,
        top_slot_h=0.093, top_slot_l=0.499, bot_slot_h=0.075, bot_slot_l=0.120),
    "Taller box: flatter": replace(
        m.X1Geometry(), L=0.695, H=0.872, shelf_y=0.381, shelf_x=0.035, driver_pos=0.51,
        top_slot_h=0.070, top_slot_l=0.301, bot_slot_h=0.094, bot_slot_l=0.269),
}
# the mirrored design from earlier in the conversation, for comparison
MIRRORED = mirrored.Geometry(W=1.440, H=0.824, D=0.600, baffle_x=0.154, baffle_angle=-8.2,
                             driver_pos=0.55, rear_port_w=0.067, rear_port_l=0.283)

# (label, attribute, min, max, scale, unit)
SLIDERS = [
    ("Box (internal)", [
        ("Depth, back to front", "L", 400, 1200, 1000, "mm"),
        ("Height", "H", 450, 1100, 1000, "mm"),
        ("Width per driver", "W", 480, 800, 1000, "mm"),
    ]),
    ("Dividing wall and driver", [
        ("Shelf height", "shelf_y", 150, 1050, 1000, "mm"),
        ("Shelf length", "shelf_x", 0, 900, 1000, "mm"),
        ("Driver along slope", "driver_pos", 20, 80, 100, "×"),
    ]),
    ("Top slot (magnet chamber vent)", [
        ("Height", "top_slot_h", 20, 250, 1000, "mm"),
        ("Duct length", "top_slot_l", 18, 700, 1000, "mm"),
    ]),
    ("Bottom slot (cone chamber vent)", [
        ("Height", "bot_slot_h", 20, 250, 1000, "mm"),
        ("Duct length (slope lands on its inner end)", "bot_slot_l", 18, 900, 1000, "mm"),
    ]),
]


def poly_item(pts, brush, pen=None):
    it = QtWidgets.QGraphicsPolygonItem(QtGui.QPolygonF([QtCore.QPointF(x, y) for x, y in pts]))
    it.setBrush(pg.mkBrush(brush))
    it.setPen(pg.mkPen(pen) if pen else pg.mkPen(None))
    return it


class SectionView(pg.PlotWidget):
    """Side section with two draggable handles on the dividing wall.

    The shelf corner moves freely; the slope's lower end is the inner top
    corner of the bottom duct, so dragging it sets that duct's length and slot height.
    """
    moved = QtCore.Signal(float, float, float, float)   # shelf_x, shelf_y, duct corner x, y

    def __init__(self):
        super().__init__()
        self.setBackground("w")
        self.setAspectLocked(True)
        self.hideAxis("left"); self.hideAxis("bottom")
        self.setMouseEnabled(False, False)
        self.items, self._g, self._lock, self._extent = [], None, False, None
        style = dict(movable=True, size=14, pen=pg.mkPen("r", width=2), brush=(255, 80, 80, 120))
        self.h_corner, self.h_front = pg.TargetItem(**style), pg.TargetItem(**style)
        for h in (self.h_corner, self.h_front):
            self.addItem(h); h.setZValue(10)
            h.sigPositionChanged.connect(self._on_drag)
        self.lab_back = pg.TextItem("back", color=(90, 90, 90), anchor=(0, 0))
        self.lab_front = pg.TextItem("front", color=(90, 90, 90), anchor=(1, 0))
        for lab in (self.lab_back, self.lab_front):
            self.addItem(lab)

    def _on_drag(self, *_):
        if self._lock or self._g is None:
            return
        p, q = self.h_corner.pos(), self.h_front.pos()
        self.moved.emit(float(p.x()), float(p.y()), float(q.x()), float(q.y()))

    def _add(self, it):
        self.addItem(it); self.items.append(it)

    def _line(self, xs, ys, width=3, color=PANEL):
        self._add(pg.PlotDataItem(xs, ys, pen=pg.mkPen(color, width=width)))

    def draw(self, g: m.X1Geometry, warn: bool, driver=m.LF18G401):
        self._g = g
        for it in self.items:
            self.removeItem(it)
        self.items = []
        L, H, t = g.L, g.H, g.t
        ex, ey = m.slope_end(g)
        th, tl, bh = g.top_slot_h, g.top_slot_l, g.bot_slot_h
        self._add(poly_item([(0, 0), (L, 0), (L, H), (0, H)], (120, 210, 120, 90)))              # magnet chamber
        self._add(poly_item([(0, 0), (ex, 0), (ex, ey), (g.shelf_x, g.shelf_y), (0, g.shelf_y)],
                            (120, 170, 240, 160)))                                                 # cone chamber
        self._add(poly_item([(L - tl, H), (L, H), (L, H - th), (L - tl, H - th)], (245, 225, 70, 220)))
        self._add(poly_item([(ex, 0), (L, 0), (L, bh), (ex, bh)], (245, 225, 70, 220)))
        self._line([L - tl, L], [H - th - t / 2] * 2)
        self._line([ex, L], [bh + t / 2] * 2)
        # outer box: front wall open at both slots
        self._line([L, 0, 0, L], [H, H, 0, 0], width=4)
        self._line([L, L], [bh + t, H - th], width=4)
        # dividing wall: shelf, then the slope down onto the bottom duct
        col = (220, 60, 60) if warn else (60, 60, 60)
        self._line([0, g.shelf_x, ex], [g.shelf_y, g.shelf_y, ey], width=5, color=col)
        # driver: cone below the slope, body above it
        length, d, n, c = m.slope_geometry(g)
        r, dep = driver.cutout / 2, driver.depth
        pt = lambda a, k: (c[0] + d[0] * a + n[0] * k, c[1] + d[1] * a + n[1] * k)
        self._add(poly_item([pt(r, 0), pt(-r, 0), pt(-0.08, dep * 0.6), pt(0.08, dep * 0.6)],
                            (240, 112, 112, 220), (90, 30, 30)))
        self._add(poly_item([pt(0.1, dep * 0.6), pt(-0.1, dep * 0.6), pt(-0.1, dep), pt(0.1, dep)],
                            (70, 70, 70, 230)))
        self._add(poly_item([pt(r * 0.9, 0), pt(-r * 0.9, 0), pt(-r * 0.6, -0.02), pt(r * 0.6, -0.02)],
                            (30, 30, 30, 200)))   # cone face, pointing into the lower chamber
        self._lock = True
        self.h_corner.setPos(g.shelf_x, g.shelf_y)
        self.h_front.setPos(ex, ey)
        self._lock = False
        self.lab_back.setPos(0, -0.01)
        self.lab_front.setPos(L, -0.01)
        if self._extent != (L, H):
            self._extent = (L, H)
            self.disableAutoRange()
            self.setRange(xRange=(-0.05, L + 0.08), yRange=(-0.09, H + 0.04), padding=0)


class ChartGrid(pg.GraphicsLayoutWidget):
    TITLES = ["SPL at 1 m (dB)", "Acoustical power (dB)", "Phase (°)", "Group delay (ms)",
              "Electrical impedance |Z| per cabinet (Ω)", "Cone excursion (mm peak)",
              "Air velocity in the slots (m/s rms)", "Max SPL (dB)"]

    def __init__(self):
        super().__init__()
        self.setBackground("w")
        self.plots, self.curves = [], {}
        ticks = [[(np.log10(v), str(v)) for v in (10, 20, 50, 100, 200, 500)],
                 [(np.log10(v), "") for v in (30, 40, 60, 70, 80, 90, 300, 400)]]
        for i, t in enumerate(self.TITLES):
            p = self.addPlot(row=i // 2, col=i % 2, title=f"<span style='color:#222'>{t}</span>")
            p.setLogMode(x=True); p.showGrid(x=True, y=True, alpha=0.25)
            p.setXRange(1, np.log10(500), padding=0); p.setMouseEnabled(x=False, y=False)
            p.getAxis("bottom").setTicks(ticks)
            if i in (0, 1, 6, 7):
                p.addLegend(offset=(-5, 5), labelTextSize="8pt")
            self.plots.append(p)
        for p, (a, b) in zip(self.plots, [(60, 120), (60, 120), (-180, 180), (0, 60), (0, 40), (0, 12), (0, 30), (90, 140)]):
            p.setYRange(a, b, padding=0)
        self.xmax_line = self.plots[5].addLine(y=9, pen=pg.mkPen((200, 40, 40), style=QtCore.Qt.DashLine))
        self.plots[6].addLine(y=17, pen=pg.mkPen((200, 40, 40), style=QtCore.Qt.DashLine))
        for p in self.plots[:2]:
            p.addItem(pg.LinearRegionItem((np.log10(30), np.log10(80)), movable=False,
                                          brush=(255, 200, 0, 25), pen=pg.mkPen(None)))

    def curve(self, idx, name, color, width=2, dash=False):
        key = (idx, name)
        if key not in self.curves:
            self.curves[key] = self.plots[idx].plot(name=name)
        self.curves[key].setPen(pg.mkPen(color, width=width, style=QtCore.Qt.DashLine if dash else QtCore.Qt.SolidLine))
        return self.curves[key]

    def update_charts(self, c: m.X1Charts):
        for name, v in c.spl.items():
            self.curve(0, name, COL[name], 2.5 if name == "combined" else 1.2).setData(F, v)
        for name, v in c.power.items():
            self.curve(1, name, COL[name], 2.5 if name == "combined" else 1.2).setData(F, v)
        self.curve(2, "phase", (30, 30, 30)).setData(F, c.phase)
        self.curve(3, "gd", (30, 30, 30)).setData(F, c.group_delay)
        self.curve(4, "Z", (30, 30, 30)).setData(F, np.abs(c.Ze))
        self.curve(5, "x", (30, 30, 30)).setData(F, c.excursion)
        for name, v in c.air_velocity.items():
            self.curve(6, name, COL[name]).setData(F, v)
        for name, v in c.max_spl.items():
            self.curve(7, name, COL[name]).setData(F, v)

    def set_extra(self, name, color, data, dash=True):
        """Optional comparison curve on the SPL chart; removed (with its legend entry) when None."""
        key = (0, name)
        if data is None:
            if key in self.curves:
                self.plots[0].removeItem(self.curves.pop(key))
            return
        self.curve(0, name, color, 1.4, dash).setData(F, data)

    def set_xmax(self, xmax_mm: float):
        """Dashed Xmax line and excursion scale follow the selected driver."""
        self.xmax_line.setValue(xmax_mm)
        self.plots[5].setYRange(0, max(12.0, 2.0 * xmax_mm), padding=0)

    def fit_levels(self, c: m.X1Charts, extra=()):
        peak = lambda arrs: np.nanmax([np.nanmax(np.where(np.isfinite(x), x, np.nan)) for x in arrs])
        top = np.ceil((peak([c.spl["combined"], *extra]) + 5) / 5) * 5
        for i in (0, 1):
            self.plots[i].setYRange(top - 60, top, padding=0)
        top_max = np.ceil((peak([np.minimum(*c.max_spl.values())]) + 8) / 5) * 5
        self.plots[7].setYRange(top_max - 50, top_max, padding=0)


class MainWindow(QtWidgets.QMainWindow):
    def __init__(self):
        super().__init__()
        self.setWindowTitle("X1-style bandpass (Rog Mogale layout) — LF18G401")
        self.geo = PRESETS["Rog's box size: most output"]
        self.drive = m.X1Drive()
        self.sliders = {}
        self.driver_sel = lib.DriverSelector()
        self.driver = lib.to_driver(self.driver_sel.selected())
        self.driver_sel.changed.connect(self._on_driver)


        self.section = SectionView(); self.section.moved.connect(self._on_drag)
        self.info = QtWidgets.QLabel(); self.info.setWordWrap(True)
        self.info.setTextFormat(QtCore.Qt.RichText)
        self.info.setStyleSheet("QLabel { background: white; color: #111; padding: 6px; }")

        controls = QtWidgets.QWidget(); form = QtWidgets.QVBoxLayout(controls)
        drv_box = QtWidgets.QGroupBox("Driver"); QtWidgets.QVBoxLayout(drv_box).addWidget(self.driver_sel)
        form.addWidget(drv_box)
        top = QtWidgets.QGroupBox("Configuration"); tg = QtWidgets.QGridLayout(top)
        self.preset = QtWidgets.QComboBox(); self.preset.addItems(list(PRESETS))
        self.preset.currentTextChanged.connect(self._on_preset)
        self.n_drv = QtWidgets.QComboBox(); self.n_drv.addItems(["1 (single X1)", "2 (double X1)"])
        self.n_drv.setCurrentIndex(1); self.n_drv.currentIndexChanged.connect(self._on_drive)
        self.n_cab = QtWidgets.QComboBox(); self.n_cab.addItems(["1", "2", "4", "8"])
        self.n_cab.currentIndexChanged.connect(self._on_drive)
        self.volt = QtWidgets.QDoubleSpinBox(); self.volt.setRange(1, 150); self.volt.setDecimals(2)
        self.volt.setValue(2.83); self.volt.setSuffix(" V"); self.volt.valueChanged.connect(self._on_drive)
        self.overlay = QtWidgets.QCheckBox("Overlay 1 / 2 / 4 / 8 cabinets on SPL")
        self.compare = QtWidgets.QCheckBox("Compare with the mirrored design (1440 × 824 × 600, LF18G401)")
        for cb in (self.overlay, self.compare):
            cb.toggled.connect(lambda _: self.refresh())
        rows = [("Preset", self.preset), ("Drivers side by side", self.n_drv),
                ("Cabinets in the array", self.n_cab), ("Voltage per cabinet", self.volt)]
        for r, (lab, w) in enumerate(rows):
            tg.addWidget(QtWidgets.QLabel(lab), r, 0); tg.addWidget(w, r, 1)
        tg.addWidget(self.overlay, 4, 0, 1, 2); tg.addWidget(self.compare, 5, 0, 1, 2)
        form.addWidget(top)

        for group, items in SLIDERS:
            box = QtWidgets.QGroupBox(group); grid = QtWidgets.QGridLayout(box)
            for row, spec in enumerate(items):
                label, attr, lo, hi, scale, unit = spec
                s = QtWidgets.QSlider(QtCore.Qt.Horizontal); s.setRange(lo, hi)
                val = QtWidgets.QLabel(); val.setMinimumWidth(70)
                grid.addWidget(QtWidgets.QLabel(label), row, 0)
                grid.addWidget(s, row, 1); grid.addWidget(val, row, 2)
                self.sliders[attr] = (s, val, spec)
                s.valueChanged.connect(lambda _v, a=attr: self._on_slider(a))
            form.addWidget(box)
        form.addStretch(1)
        scroll = QtWidgets.QScrollArea(); scroll.setWidget(controls); scroll.setWidgetResizable(True)

        left = QtWidgets.QSplitter(QtCore.Qt.Vertical)
        for w in (self.section, self.info, scroll):
            left.addWidget(w)
        left.setSizes([340, 130, 450])
        self.charts = ChartGrid()
        split = QtWidgets.QSplitter(); split.addWidget(left); split.addWidget(self.charts)
        split.setSizes([500, 1000])
        self.setCentralWidget(split); self.resize(1550, 980)
        self._sync(); self.refresh()

    # --- state -------------------------------------------------------------
    def _sync(self):
        for attr, (s, val, spec) in self.sliders.items():
            _, _, lo, hi, scale, unit = spec
            v = getattr(self.geo, attr)
            s.blockSignals(True); s.setValue(int(round(v * scale))); s.blockSignals(False)
            val.setText(f"{v * 1000:.0f} mm" if unit == "mm" else f"{v:.2f}")

    def _on_slider(self, attr):
        s, _, spec = self.sliders[attr]
        self.geo = replace(self.geo, **{attr: s.value() / spec[4]})
        self._sync(); self.refresh()

    def _on_drag(self, sx, sy, dx, dy):
        g = self.geo
        self.geo = replace(g, shelf_x=float(np.clip(sx, 0.0, g.L - 0.06)),
                           shelf_y=float(np.clip(sy, 0.05, g.H - 0.02)),
                           bot_slot_l=float(np.clip(g.L - dx, g.t, g.L - 0.05)),
                           bot_slot_h=float(np.clip(dy - g.t / 2, 0.02, g.H / 2)))
        self._sync(); self.refresh()

    def _on_driver(self, spec):
        self.driver = lib.to_driver(spec)
        self.setWindowTitle(f"X1-style bandpass (Rog Mogale layout) — {spec.name}")
        if hasattr(self, "charts"):
            self.refresh()

    def _on_preset(self, name):
        self.geo = PRESETS[name]; self._sync(); self.refresh()

    def _on_drive(self, *_):
        self.drive = m.X1Drive(Eg=self.volt.value(), drivers_side_by_side=self.n_drv.currentIndex() + 1,
                               n_cabinets=int(self.n_cab.currentText()))
        self.refresh()

    # --- view --------------------------------------------------------------
    def refresh(self):
        c = m.charts(self.geo, self.drive, F, self.driver)
        self.section.draw(self.geo, bool(c.volumes.warnings), self.driver)
        self.charts.update_charts(c)
        extra = []
        for n, col in OVERLAY.items():
            data = (m.charts(self.geo, replace(self.drive, n_cabinets=n), F, self.driver).spl["combined"]
                    if self.overlay.isChecked() else None)
            self.charts.set_extra(f"{n} cab.", col, data)
            if data is not None:
                extra.append(data)
        cmp = None
        if self.compare.isChecked():
            md = mirrored.Drive(Eg=self.drive.Eg, n_cabinets=self.drive.n_cabinets)
            cmp = mirrored.charts(MIRRORED, md, F).spl["combined"]
            extra.append(cmp)
        self.charts.set_extra("mirrored design", (200, 0, 160), cmp, dash=False)
        self.charts.fit_levels(c, extra)
        self.charts.set_xmax(self.driver.xmax * 1e3)
        self._info(c)

    def _info(self, c: m.X1Charts):
        g, d, v = self.geo, self.drive, c.volumes
        n = d.drivers_side_by_side
        one = m.x1_volumes(g, n, self.driver)   # one cabinet
        band = (F >= 30) & (F <= 80)
        spl, lim = c.spl["combined"], np.minimum(*c.max_spl.values())
        warn = "".join(f"<br><b style='color:#c22'>⚠ {w}</b>" for w in v.warnings)
        t = c.tuning
        self.info.setText(
            f"<b>Cabinet</b> {g.L * 1000:.0f} × {g.H * 1000:.0f} × {g.W * n * 1000:.0f} mm inside "
            f"({n} driver{'s' if n > 1 else ''} side by side) · "
            f"slope {v.slope_angle:.1f}° below horizontal, {v.slope_len * 100:.1f} cm<br>"
            f"<b>Cone chamber</b> {one.lower * 1e3:.0f} L · tuned {t['lower (cone side)']:.1f} Hz &nbsp; "
            f"<b>Magnet chamber</b> {one.upper * 1e3:.0f} L · tuned {t['upper (magnet side)']:.1f} Hz<br>"
            f"30–80 Hz: {spl[band].min():.1f}–{spl[band].max():.1f} dB at {d.Eg:.2f} V · "
            f"max SPL ≥ {lim[band].min():.1f} dB · {d.n_cabinets} cabinet{'s' if d.n_cabinets > 1 else ''}"
            f"{warn}")


def main():
    pg.setConfigOptions(antialias=True)
    app = QtWidgets.QApplication(sys.argv)
    w = MainWindow(); w.show()
    sys.exit(app.exec())


if __name__ == "__main__":
    main()
