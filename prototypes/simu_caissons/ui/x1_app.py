"""
X1 simulator: Rog Mogale's X1 layout, a parallel 6th-order bandpass with
both vents as slots on the front, single or double (side by side), with
any driver from the library.

Drag the handles on the side section:
  - the shelf corner (where the shelf turns into the slope) moves freely,
  - the slope's lower end is the inner top corner of the bottom slot duct:
    dragging it sets that duct's length and slot height.
Every slider, preset and option updates the eight charts instantly.

    poetry run x1-app              # or: python -m simu_caissons.ui.x1_app
"""
from __future__ import annotations

from dataclasses import replace

import numpy as np
import pyqtgraph as pg
from PySide6 import QtCore, QtWidgets

from ..acoustics import LF18G401
from ..drivers import DriverSpec, to_driver
from ..models import mirrored, x1 as m
from . import common as ui
from .driver_widgets import DriverSelector

COLOURS = {"top slot": (40, 120, 220), "bottom slot": (220, 90, 40)}

SLIDERS = [  # keys are Geometry attributes
    ("Box (internal)", [
        ui.Slider("Depth, back to front", "L", 400, 1200, 1000, "mm"),
        ui.Slider("Height", "H", 450, 1100, 1000, "mm"),
        ui.Slider("Width per driver", "W", 480, 800, 1000, "mm"),
    ]),
    ("Dividing wall and driver", [
        ui.Slider("Shelf height", "shelf_y", 150, 1050, 1000, "mm"),
        ui.Slider("Shelf length", "shelf_x", 0, 900, 1000, "mm"),
        ui.Slider("Driver along slope", "driver_pos", 20, 80, 100, ""),
    ]),
    ("Top slot (magnet chamber vent)", [
        ui.Slider("Height", "top_slot_h", 20, 250, 1000, "mm"),
        ui.Slider("Duct length", "top_slot_l", 18, 700, 1000, "mm"),
    ]),
    ("Bottom slot (cone chamber vent)", [
        ui.Slider("Height", "bot_slot_h", 20, 250, 1000, "mm"),
        ui.Slider("Duct length (slope lands on its inner end)", "bot_slot_l", 18, 900, 1000, "mm"),
    ]),
]


class SectionView(ui.SectionView):
    """Side section with two handles on the dividing wall: the shelf corner and the slope's lower end."""
    moved = QtCore.Signal(float, float, float, float)   # shelf_x, shelf_y, duct corner x, y

    def __init__(self):
        super().__init__()
        self.h_corner, self.h_front = self._add_handle(), self._add_handle()
        self.lab_back = pg.TextItem("back", color=(90, 90, 90), anchor=(0, 0))
        self.lab_front = pg.TextItem("front", color=(90, 90, 90), anchor=(1, 0))
        for lab in (self.lab_back, self.lab_front):
            self.addItem(lab)

    def _on_drag(self, *_):
        if self._lock or self._g is None:
            return
        p, q = self.h_corner.pos(), self.h_front.pos()
        self.moved.emit(float(p.x()), float(p.y()), float(q.x()), float(q.y()))

    def draw(self, g: m.Geometry, warn: bool, driver=LF18G401):
        """Redraws cabinet `g` with `driver`; the dividing wall turns red if `warn`."""
        self._reset(g)
        L, H, t = g.L, g.H, g.t
        ex, ey = m.slope_end(g)
        th, tl, bh = g.top_slot_h, g.top_slot_l, g.bot_slot_h
        self._add(ui.poly_item([(0, 0), (L, 0), (L, H), (0, H)], (120, 210, 120, 90)))              # magnet chamber
        self._add(ui.poly_item([(0, 0), (ex, 0), (ex, ey), (g.shelf_x, g.shelf_y), (0, g.shelf_y)],
                               (120, 170, 240, 160)))                                                 # cone chamber
        self._add(ui.poly_item([(L - tl, H), (L, H), (L, H - th), (L - tl, H - th)], (245, 225, 70, 220)))
        self._add(ui.poly_item([(ex, 0), (L, 0), (L, bh), (ex, bh)], (245, 225, 70, 220)))
        self._line([L - tl, L], [H - th - t / 2] * 2)
        self._line([ex, L], [bh + t / 2] * 2)
        # outer box: front wall open at both slots
        self._line([L, 0, 0, L], [H, H, 0, 0], width=4)
        self._line([L, L], [bh + t, H - th], width=4)
        # dividing wall: shelf, then the slope down onto the bottom duct
        col = (220, 60, 60) if warn else (60, 60, 60)
        self._line([0, g.shelf_x, ex], [g.shelf_y, g.shelf_y, ey], width=5, color=col)
        # driver: cone below the slope, body above it
        _, d, n, c = m.slope_geometry(g)
        self._add(*ui.driver_items(c, d, n, driver, face=True))
        self._lock = True
        self.h_corner.setPos(g.shelf_x, g.shelf_y)
        self.h_front.setPos(ex, ey)
        self._lock = False
        self.lab_back.setPos(0, -0.01)
        self.lab_front.setPos(L, -0.01)
        self._frame((L, H), (-0.05, L + 0.08), (-0.09, H + 0.04))


class MainWindow(QtWidgets.QMainWindow):
    def __init__(self):
        super().__init__()
        self.geo = m.PRESETS["Rog's box size: most output"]
        self.drive = m.Drive()
        self.driver_sel = DriverSelector()
        self._set_driver(self.driver_sel.selected())

        self.section = SectionView(); self.section.moved.connect(self._on_drag)
        self.info = ui.info_label()

        controls = QtWidgets.QWidget(); form = QtWidgets.QVBoxLayout(controls)
        drv_box = QtWidgets.QGroupBox("Driver"); QtWidgets.QVBoxLayout(drv_box).addWidget(self.driver_sel)
        form.addWidget(drv_box)
        self.preset = ui.combo(list(m.PRESETS))
        self.preset.currentTextChanged.connect(self._on_preset)
        self.n_drv = ui.combo(["1 (single X1)", "2 (double X1)"]); self.n_drv.setCurrentIndex(1)
        self.n_cab = ui.combo(["1", "2", "4", "8"])
        self.volt = ui.voltage_box()
        self.n_drv.currentIndexChanged.connect(self._on_drive)
        self.n_cab.currentIndexChanged.connect(self._on_drive)
        self.volt.valueChanged.connect(self._on_drive)
        self.overlay = QtWidgets.QCheckBox("Overlay 1 / 2 / 4 / 8 cabinets on SPL")
        self.compare = QtWidgets.QCheckBox("Compare with the mirrored design (1440 × 824 × 600, LF18G401)")
        for cb in (self.overlay, self.compare):
            cb.toggled.connect(lambda _: self.refresh())
        form.addWidget(ui.form_box("Configuration", [
            ("Preset", self.preset), ("Drivers side by side", self.n_drv),
            ("Cabinets in the array", self.n_cab), ("Voltage per cabinet", self.volt)],
            [self.overlay, self.compare]))
        self.sliders = ui.SliderSet(form, SLIDERS, self._on_slider)
        form.addStretch(1)

        self.charts = ui.ChartGrid(COLOURS, "Air velocity in the slots (m/s rms)")
        ui.assemble(self, self.section, self.info, controls, self.charts)
        self.driver_sel.changed.connect(self._on_driver)
        self._sync(); self.refresh()

    # --- state -------------------------------------------------------------
    def _sync(self):
        self.sliders.sync(lambda attr: getattr(self.geo, attr))

    def _on_slider(self, attr: str, v: float):
        self.geo = replace(self.geo, **{attr: v})
        self._sync(); self.refresh()

    def _on_drag(self, sx: float, sy: float, dx: float, dy: float):
        g = self.geo
        self.geo = replace(g, shelf_x=float(np.clip(sx, 0.0, g.L - 0.06)),
                           shelf_y=float(np.clip(sy, 0.05, g.H - 0.02)),
                           bot_slot_l=float(np.clip(g.L - dx, g.t, g.L - 0.05)),
                           bot_slot_h=float(np.clip(dy - g.t / 2, 0.02, g.H / 2)))
        self._sync(); self.refresh()

    def _set_driver(self, spec: DriverSpec):
        self.driver = to_driver(spec)
        self.setWindowTitle(f"X1-style bandpass (Rog Mogale layout) — {spec.name}")

    def _on_driver(self, spec: DriverSpec):
        self._set_driver(spec); self.refresh()

    def _on_preset(self, name: str):
        self.geo = m.PRESETS[name]; self._sync(); self.refresh()

    def _on_drive(self, *_):
        self.drive = m.Drive(Eg=self.volt.value(), drivers_side_by_side=self.n_drv.currentIndex() + 1,
                             n_cabinets=int(self.n_cab.currentText()))
        self.refresh()

    # --- view --------------------------------------------------------------
    def refresh(self):
        c = m.charts(self.geo, self.drive, ui.F, self.driver)
        self.section.draw(self.geo, bool(c.volumes.warnings), self.driver)
        self.charts.update_charts(c)
        overlay = ({n: m.charts(self.geo, replace(self.drive, n_cabinets=n), ui.F, self.driver).spl["combined"]
                    for n in ui.OVERLAY} if self.overlay.isChecked() else None)
        self.charts.set_overlay(overlay)
        extra = list(overlay.values()) if overlay else []
        cmp = None
        if self.compare.isChecked():
            md = mirrored.Drive(Eg=self.drive.Eg, n_cabinets=self.drive.n_cabinets)
            cmp = mirrored.charts(mirrored.REFERENCE, md, ui.F).spl["combined"]
            extra.append(cmp)
        self.charts.set_extra("mirrored design", (200, 0, 160), cmp, dash=False)
        self.charts.fit_levels(c, extra)
        self.charts.set_xmax(self.driver.xmax * 1e3)
        self._info(c)

    def _info(self, c):
        g, d, v = self.geo, self.drive, c.volumes
        n = d.drivers_side_by_side
        one = m.volumes(g, n, self.driver)   # one cabinet
        band = (ui.F >= 30) & (ui.F <= 80)
        spl, lim = c.spl["combined"], np.minimum(*c.max_spl.values())
        t = c.tuning
        self.info.setText(
            f"<b>Cabinet</b> {g.L * 1000:.0f} × {g.H * 1000:.0f} × {g.W * n * 1000:.0f} mm inside "
            f"({n} driver{'s' if n > 1 else ''} side by side) · "
            f"slope {v.slope_angle:.1f}° below horizontal, {v.slope_len * 100:.1f} cm<br>"
            f"<b>Cone chamber</b> {one.lower * 1e3:.0f} L · tuned {t['lower (cone side)']:.1f} Hz &nbsp; "
            f"<b>Magnet chamber</b> {one.upper * 1e3:.0f} L · tuned {t['upper (magnet side)']:.1f} Hz<br>"
            f"30–80 Hz: {spl[band].min():.1f}–{spl[band].max():.1f} dB at {d.Eg:.2f} V · "
            f"max SPL ≥ {lim[band].min():.1f} dB · {d.n_cabinets} cabinet{'s' if d.n_cabinets > 1 else ''}"
            f"{ui.warnings_html(v.warnings)}")


def main():
    ui.run(MainWindow)


if __name__ == "__main__":
    main()
