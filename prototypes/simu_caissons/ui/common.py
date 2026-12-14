"""
Widgets and helpers shared by the simulator windows: the eight-chart grid,
slider groups, the section-view base, layout helpers and the app runner.
"""
from __future__ import annotations

import sys
from typing import Callable, NamedTuple

import numpy as np
import pyqtgraph as pg
from PySide6 import QtCore, QtGui, QtWidgets

from ..acoustics import Array, Charts, Driver, frequencies

F = frequencies(10, 500, 500)
PANEL = (200, 160, 100)                    # wood panels in the section views
COMBINED = (30, 30, 30)
LIMITS = {"Xmax limit": (200, 40, 40), "Thermal limit": (120, 60, 180)}
OVERLAY = {1: (150, 150, 150), 2: (60, 170, 90), 4: (150, 80, 200), 8: (230, 150, 20)}
PORT_VELOCITY_LIMIT = 17.0                 # m/s rms, dashed guide on the air-velocity chart


# ---------------------------------------------------------------------------
# section drawing
# ---------------------------------------------------------------------------
def poly_item(pts, brush, pen=None) -> QtWidgets.QGraphicsPolygonItem:
    """Filled polygon through `pts`, with outline `pen` if given."""
    it = QtWidgets.QGraphicsPolygonItem(QtGui.QPolygonF([QtCore.QPointF(x, y) for x, y in pts]))
    it.setBrush(pg.mkBrush(brush))
    it.setPen(pg.mkPen(pen) if pen else pg.mkPen(None))
    return it


def driver_items(c, u, n, d: Driver, face: bool = False) -> list[QtWidgets.QGraphicsPolygonItem]:
    """Polygons of driver `d` seen in section, on a baffle.

    `c` is the cutout centre, `u` a unit vector along the baffle and `n` the
    unit normal towards the magnet. Draws the basket and the magnet; if
    `face`, also the cone face on the other side of the baffle.
    """
    c, u, n = np.asarray(c), np.asarray(u), np.asarray(n)
    pt = lambda a, k: tuple(c + u * a + n * k)
    r, dep = d.cutout / 2, d.depth
    items = [poly_item([pt(r, 0), pt(-r, 0), pt(-0.08, dep * 0.6), pt(0.08, dep * 0.6)],
                       (240, 112, 112, 220), (90, 30, 30)),
             poly_item([pt(0.1, dep * 0.6), pt(-0.1, dep * 0.6), pt(-0.1, dep), pt(0.1, dep)],
                       (70, 70, 70, 230))]
    if face:
        items.append(poly_item([pt(r * 0.9, 0), pt(-r * 0.9, 0), pt(-r * 0.6, -0.02), pt(r * 0.6, -0.02)],
                               (30, 30, 30, 200)))
    return items


def handle() -> pg.TargetItem:
    """A red, draggable round handle for the section views."""
    return pg.TargetItem(movable=True, size=14, pen=pg.mkPen("r", width=2), brush=(255, 80, 80, 120))


class SectionView(pg.PlotWidget):
    """Base for the cross-section views: a fixed, equal-aspect white canvas, redrawn from scratch.

    Subclasses add their handles in `__init__`, connect them to
    `_on_drag`, and implement `draw`. Set `_lock` while moving handles from
    code so their move signals are ignored.
    """

    def __init__(self):
        super().__init__()
        self.setBackground("w")
        self.setAspectLocked(True)
        self.hideAxis("left"); self.hideAxis("bottom")
        self.setMouseEnabled(False, False)
        self._drawn, self._g, self._lock, self._extent = [], None, False, None

    def _add_handle(self) -> pg.TargetItem:
        h = handle()
        self.addItem(h); h.setZValue(10)
        h.sigPositionChanged.connect(self._on_drag)
        return h

    def _on_drag(self, *_):
        raise NotImplementedError

    def _reset(self, g):
        """Forgets the previous drawing and remembers geometry `g`."""
        self._g = g
        for it in self._drawn:
            self.removeItem(it)
        self._drawn = []

    def _add(self, *items):
        for it in items:
            self.addItem(it); self._drawn.append(it)

    def _line(self, xs, ys, width=3, color=PANEL):
        self._add(pg.PlotDataItem(xs, ys, pen=pg.mkPen(color, width=width)))

    def _frame(self, extent, x_range, y_range):
        """Re-frames the view on `x_range`, `y_range` only when `extent` (the box size) changed."""
        if self._extent != extent:
            self._extent = extent
            self.disableAutoRange()
            self.setRange(xRange=x_range, yRange=y_range, padding=0)


# ---------------------------------------------------------------------------
# charts
# ---------------------------------------------------------------------------
class ChartGrid(pg.GraphicsLayoutWidget):
    """The eight frequency-response charts, 10–500 Hz on a log axis.

    `outlets` maps each outlet name of the model's `Charts` to its colour.
    `air_title` titles the air-velocity chart. If `band` = (lo, hi) Hz, that
    band is shaded on the SPL and power charts.
    """

    def __init__(self, outlets: dict[str, tuple], air_title: str, band: tuple[float, float] | None = (30, 80)):
        super().__init__()
        self.setBackground("w")
        self.colours = {"combined": COMBINED, **outlets, **LIMITS}
        titles = ["SPL at 1 m (dB)", "Acoustical power (dB)", "Phase (°)", "Group delay (ms)",
                  "Electrical impedance |Z| per cabinet (Ω)", "Cone excursion (mm peak)", air_title, "Max SPL (dB)"]
        self.plots, self.curves = [], {}
        ticks = [[(np.log10(v), str(v)) for v in (10, 20, 50, 100, 200, 500)],
                 [(np.log10(v), "") for v in (30, 40, 60, 70, 80, 90, 300, 400)]]
        for i, t in enumerate(titles):
            p = self.addPlot(row=i // 2, col=i % 2, title=f"<span style='color:#222'>{t}</span>")
            p.setLogMode(x=True); p.showGrid(x=True, y=True, alpha=0.25)
            p.setXRange(1, np.log10(500), padding=0); p.setMouseEnabled(x=False, y=False)
            p.getAxis("bottom").setTicks(ticks)
            if i in (0, 1, 6, 7):
                p.addLegend(offset=(-5, 5), labelTextSize="8pt")
            self.plots.append(p)
        for p, (a, b) in zip(self.plots, [(60, 120), (60, 120), (-180, 180), (0, 60), (0, 40), (0, 12), (0, 30), (90, 140)]):
            p.setYRange(a, b, padding=0)
        self.xmax_line = self.plots[5].addLine(y=9, pen=pg.mkPen(LIMITS["Xmax limit"], style=QtCore.Qt.DashLine))
        self.plots[6].addLine(y=PORT_VELOCITY_LIMIT, pen=pg.mkPen(LIMITS["Xmax limit"], style=QtCore.Qt.DashLine))
        if band:
            for p in self.plots[:2]:
                p.addItem(pg.LinearRegionItem((np.log10(band[0]), np.log10(band[1])), movable=False,
                                              brush=(255, 200, 0, 25), pen=pg.mkPen(None)))

    def curve(self, idx: int, name: str, color, width: float = 2, dash: bool = False) -> pg.PlotDataItem:
        """Returns curve `name` of chart `idx`, creating it (and its legend entry) on first use."""
        key = (idx, name)
        if key not in self.curves:
            self.curves[key] = self.plots[idx].plot(name=name)
        self.curves[key].setPen(pg.mkPen(color, width=width, style=QtCore.Qt.DashLine if dash else QtCore.Qt.SolidLine))
        return self.curves[key]

    def update_charts(self, c: Charts):
        """Draws every curve of `c`."""
        for idx, series in ((0, c.spl), (1, c.power)):
            for name, v in series.items():
                self.curve(idx, name, self.colours[name], 2.5 if name == "combined" else 1.2).setData(F, v)
        self.curve(2, "phase", COMBINED).setData(F, c.phase)
        self.curve(3, "gd", COMBINED).setData(F, c.group_delay)
        self.curve(4, "Z", COMBINED).setData(F, np.abs(c.Ze))
        self.curve(5, "x", COMBINED).setData(F, c.excursion)
        for idx, series in ((6, c.air_velocity), (7, c.max_spl)):
            for name, v in series.items():
                self.curve(idx, name, self.colours[name]).setData(F, v)

    def set_extra(self, name: str, color, data: Array | None, dash: bool = True):
        """Shows comparison curve `name` on the SPL chart. If `data` is None, removes it and its legend entry."""
        key = (0, name)
        if data is None:
            if key in self.curves:
                self.plots[0].removeItem(self.curves.pop(key))
            return
        self.curve(0, name, color, 1.4, dash).setData(F, data)

    def set_overlay(self, spl: dict[int, Array] | None):
        """Shows the SPL of 1 / 2 / 4 / 8 cabinets from `spl` (keyed like `OVERLAY`). If None, hides them."""
        for n, color in OVERLAY.items():
            self.set_extra(f"{n} cab.", color, None if spl is None else spl[n])

    def set_xmax(self, xmax_mm: float):
        """Moves the dashed Xmax line to `xmax_mm` and scales the excursion chart to fit it."""
        self.xmax_line.setValue(xmax_mm)
        self.plots[5].setYRange(0, max(12.0, 2.0 * xmax_mm), padding=0)

    def fit_levels(self, c: Charts, extra=()):
        """Scales the dB charts to the loudest of `c` and the `extra` curves: top = peak + 5 dB, 60 dB span.

        If there is no finite value (impossible geometry), the ranges are left as they are.
        """
        def peak(arrs) -> float:
            v = np.concatenate([np.ravel(x) for x in arrs])
            v = v[np.isfinite(v)]
            return v.max() if v.size else np.nan

        top = np.ceil((peak([c.spl["combined"], *extra]) + 5) / 5) * 5
        if np.isfinite(top):
            for i in (0, 1):
                self.plots[i].setYRange(top - 60, top, padding=0)
        top_max = np.ceil((peak([np.minimum(*c.max_spl.values())]) + 8) / 5) * 5
        if np.isfinite(top_max):
            self.plots[7].setYRange(top_max - 50, top_max, padding=0)


# ---------------------------------------------------------------------------
# controls and layout
# ---------------------------------------------------------------------------
class Slider(NamedTuple):
    label: str
    key: str          # what the window changes; meaning is up to the window
    lo: int           # slider range, in steps
    hi: int
    scale: float      # steps per unit: value = position / scale
    unit: str         # "mm": metres shown as mm; "": 2 decimals, no unit; "×H": 2 decimals; else 1 decimal


def format_value(v: float, unit: str) -> str:
    """Formats slider value `v` for display, following `unit` (see `Slider.unit`)."""
    if unit == "mm":
        return f"{v * 1000:.0f} mm"
    if unit == "":
        return f"{v:.2f}"
    return f"{v:.2f} {unit}" if unit == "×H" else f"{v:.1f} {unit}"


class SliderSet:
    """Group boxes of horizontal sliders with value read-outs, added to `layout`.

    `groups` is a list of (title, [Slider, ...]). Moving a slider calls
    `on_change(key, value)`; `sync(get)` moves every slider to `get(key)`
    without calling it.
    """

    def __init__(self, layout: QtWidgets.QBoxLayout, groups, on_change: Callable[[str, float], None]):
        self.widgets: dict[str, tuple[QtWidgets.QSlider, QtWidgets.QLabel, Slider]] = {}
        for title, items in groups:
            box = QtWidgets.QGroupBox(title); grid = QtWidgets.QGridLayout(box)
            for row, spec in enumerate(items):
                s = QtWidgets.QSlider(QtCore.Qt.Horizontal); s.setRange(spec.lo, spec.hi)
                val = QtWidgets.QLabel(); val.setMinimumWidth(70)
                grid.addWidget(QtWidgets.QLabel(spec.label), row, 0)
                grid.addWidget(s, row, 1); grid.addWidget(val, row, 2)
                self.widgets[spec.key] = (s, val, spec)
                s.valueChanged.connect(lambda pos, sp=spec: on_change(sp.key, pos / sp.scale))
            layout.addWidget(box)

    def sync(self, get: Callable[[str], float]):
        for key, (s, val, spec) in self.widgets.items():
            v = get(key)
            s.blockSignals(True); s.setValue(int(round(v * spec.scale))); s.blockSignals(False)
            val.setText(format_value(v, spec.unit))


def form_box(title: str, rows: list[tuple[str, QtWidgets.QWidget]], wide=()) -> QtWidgets.QGroupBox:
    """Group box with labelled `rows`, then the `wide` widgets spanning both columns."""
    box = QtWidgets.QGroupBox(title); grid = QtWidgets.QGridLayout(box)
    for r, (label, w) in enumerate(rows):
        grid.addWidget(QtWidgets.QLabel(label), r, 0); grid.addWidget(w, r, 1)
    for r, w in enumerate(wide, start=len(rows)):
        grid.addWidget(w, r, 0, 1, 2)
    return box


def combo(items: list[str]) -> QtWidgets.QComboBox:
    box = QtWidgets.QComboBox(); box.addItems(items)
    return box


def voltage_box(value: float = 2.83) -> QtWidgets.QDoubleSpinBox:
    """Voltage spin box, 1–150 V, starting at `value`."""
    b = QtWidgets.QDoubleSpinBox(); b.setRange(1, 150); b.setDecimals(2)
    b.setValue(value); b.setSuffix(" V")
    return b


def info_label() -> QtWidgets.QLabel:
    """The rich-text read-out under the section view."""
    lab = QtWidgets.QLabel(); lab.setWordWrap(True)
    lab.setTextFormat(QtCore.Qt.RichText)
    lab.setStyleSheet("QLabel { background: white; color: #111; padding: 6px; }")
    return lab


def warnings_html(warnings) -> str:
    return "".join(f"<br><b style='color:#c22'>⚠ {w}</b>" for w in warnings)


def assemble(window: QtWidgets.QMainWindow, section, info, controls: QtWidgets.QWidget, charts):
    """Lays out `window`: section, read-out and scrollable `controls` on the left, `charts` on the right."""
    scroll = QtWidgets.QScrollArea(); scroll.setWidget(controls); scroll.setWidgetResizable(True)
    left = QtWidgets.QSplitter(QtCore.Qt.Vertical)
    for w in (section, info, scroll):
        left.addWidget(w)
    left.setSizes([340, 130, 450])
    split = QtWidgets.QSplitter(); split.addWidget(left); split.addWidget(charts)
    split.setSizes([500, 1000])
    window.setCentralWidget(split); window.resize(1550, 980)


def run(window: Callable[[], QtWidgets.QMainWindow]):
    """Starts the Qt application with the main window built by `window`; never returns."""
    pg.setConfigOptions(antialias=True)
    app = QtWidgets.QApplication(sys.argv)
    w = window(); w.show()
    sys.exit(app.exec())
