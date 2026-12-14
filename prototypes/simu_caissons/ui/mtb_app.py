"""
MTB simulator: X1 physics in the MTB-246 layout. Two drivers on facing
baffles put their cones into one shared centre chamber and their magnets
into two outer chambers; all vents are slots on a plain-wood front.

Drag the red handles on the right side (the left mirrors it): the baffle's
back end along the back panel, and the top corner of the centre duct, where
the baffle lands. Or use the sliders: the eight charts update instantly.

    poetry run mtb-app             # or: python -m simu_caissons.ui.mtb_app
"""
from __future__ import annotations

from dataclasses import replace

import numpy as np
import pyqtgraph as pg
from PySide6 import QtCore, QtWidgets

from ..acoustics import LF18G401
from ..drivers import DriverSpec, to_driver
from ..models import mirrored, mtb as m, x1
from . import common as ui
from .driver_widgets import DriverSelector

COLOURS = {"centre vent": (40, 120, 220), "outer slots": (220, 90, 40)}
DOUBLE_X1 = x1.PRESETS["Rog's box size: most output"]

SLIDERS = [  # keys are Geometry attributes
    ("Box (internal)", [
        ui.Slider("Width", "W", 700, 1900, 1000, "mm"),
        ui.Slider("Height, back to front", "H", 450, 1100, 1000, "mm"),
        ui.Slider("Depth", "D", 300, 900, 1000, "mm"),
    ]),
    ("Driver baffles", [
        ui.Slider("Back end, from centre", "back_x", 20, 800, 1000, "mm"),
        ui.Slider("Driver along baffle", "driver_pos", 20, 80, 100, ""),
    ]),
    ("Centre slot (cone chamber vent)", [
        ui.Slider("Slot width", "centre_slot_w", 30, 400, 1000, "mm"),
        ui.Slider("Duct length", "centre_slot_l", 18, 600, 1000, "mm"),
    ]),
    ("Outer slots (magnet chamber vents, each)", [
        ui.Slider("Slot width", "outer_slot_w", 15, 250, 1000, "mm"),
        ui.Slider("Duct length", "outer_slot_l", 18, 700, 1000, "mm"),
    ]),
]


class SectionView(ui.SectionView):
    """Plan section, back panel at the top and front face at the bottom.

    Handles: the baffle's back end slides along the back panel; the top
    corner of the centre duct moves freely (slot width and duct length).
    """
    moved = QtCore.Signal(float, float, float)   # back_x, duct corner x, duct corner y

    def __init__(self):
        super().__init__()
        self.h_back, self.h_duct = self._add_handle(), self._add_handle()
        self.lab_back = pg.TextItem("back", color=(90, 90, 90), anchor=(0.5, 1))
        self.lab_front = pg.TextItem("front (plain wood + slots)", color=(90, 90, 90), anchor=(0.5, 0))
        self.addItem(self.lab_back); self.addItem(self.lab_front)

    def _on_drag(self, *_):
        if self._lock or self._g is None:
            return
        self._lock = True
        self.h_back.setPos(self.h_back.pos().x(), self._g.H)
        self._lock = False
        p = self.h_duct.pos()
        self.moved.emit(float(self.h_back.pos().x()), float(p.x()), float(p.y()))

    def draw(self, g: m.Geometry, warn: bool, driver=LF18G401):
        """Redraws cabinet `g` with `driver`; baffles turn red if `warn`."""
        self._reset(g)
        W2, H, t = g.W / 2, g.H, g.t
        xf, yf, xb = m.baffle_front_x(g), g.centre_slot_l, g.back_x
        cw, ow, ol = g.centre_slot_w, g.outer_slot_w, g.outer_slot_l
        # magnet chambers (whole box first), then the cone chamber and the vents on top
        self._add(ui.poly_item([(-W2, 0), (W2, 0), (W2, H), (-W2, H)], (120, 210, 120, 90)))
        self._add(ui.poly_item([(-xb, H), (xb, H), (xf, yf), (-xf, yf)], (120, 170, 240, 160)))
        self._add(ui.poly_item([(-cw / 2, 0), (cw / 2, 0), (cw / 2, yf), (-cw / 2, yf)], (245, 225, 70, 220)))
        for s in (-1, 1):
            x0 = s * (W2 - ow)
            self._add(ui.poly_item([(x0, 0), (s * W2, 0), (s * W2, ol), (x0, ol)], (245, 225, 70, 220)))
            self._line([s * (W2 - ow - t / 2)] * 2, [0, ol])
            self._line([s * (cw / 2 + t / 2)] * 2, [0, yf])
        # outer box with the vent gaps in the front face
        self._line([-W2, -W2, W2, W2], [0, H, H, 0], width=4)
        for s in (-1, 1):
            self._line([s * (cw / 2 + t), s * (W2 - ow)], [0, 0], width=4)
        # baffles (duct wall top -> back panel) and drivers, cones facing the centre
        col = (220, 60, 60) if warn else (60, 60, 60)
        c, u, n, _ = m.driver_frame(g)
        for s in (-1, 1):
            self._line([s * xf, s * xb], [yf, H], width=5, color=col)
            self._add(*ui.driver_items((s * c[0], c[1]), (s * u[0], u[1]), (s * n[0], n[1]), driver))
        self._lock = True
        self.h_back.setPos(xb, H); self.h_duct.setPos(cw / 2 + t, yf)
        self._lock = False
        self.lab_back.setPos(0, H + 0.01); self.lab_front.setPos(0, -0.01)
        self._frame((g.W, H), (-W2 - 0.05, W2 + 0.05), (-0.1, H + 0.08))


class MainWindow(QtWidgets.QMainWindow):
    def __init__(self):
        super().__init__()
        self.geo, self.drive = m.PRESETS["As sketched: V converging onto the duct"], m.Drive()
        self.driver_sel = DriverSelector()
        self._set_driver(self.driver_sel.selected())

        self.section = SectionView(); self.section.moved.connect(self._on_drag)
        self.info = ui.info_label()

        controls = QtWidgets.QWidget(); form = QtWidgets.QVBoxLayout(controls)
        drv_box = QtWidgets.QGroupBox("Driver"); QtWidgets.QVBoxLayout(drv_box).addWidget(self.driver_sel)
        form.addWidget(drv_box)
        self.preset = ui.combo(list(m.PRESETS))
        self.preset.currentTextChanged.connect(self._on_preset)
        self.n_cab = ui.combo(["1", "2", "4", "8"])
        self.n_cab.currentIndexChanged.connect(self._on_drive)
        self.volt = ui.voltage_box()
        self.volt.valueChanged.connect(self._on_drive)
        self.overlay = QtWidgets.QCheckBox("Overlay 1 / 2 / 4 / 8 cabinets on SPL")
        self.cmp_x1 = QtWidgets.QCheckBox("Compare: double X1 (Rog layout, 'most output' preset, same driver)")
        self.cmp_mir = QtWidgets.QCheckBox("Compare: mirrored design (1440 × 824 × 600, LF18G401)")
        for cb in (self.overlay, self.cmp_x1, self.cmp_mir):
            cb.toggled.connect(lambda _: self.refresh())
        form.addWidget(ui.form_box("Configuration", [
            ("Preset", self.preset), ("Cabinets in the array", self.n_cab), ("Voltage per cabinet", self.volt)],
            [self.overlay, self.cmp_x1, self.cmp_mir]))
        self.sliders = ui.SliderSet(form, SLIDERS, self._on_slider)
        form.addStretch(1)

        self.charts = ui.ChartGrid(COLOURS, "Air velocity in the vents (m/s rms)")
        ui.assemble(self, self.section, self.info, controls, self.charts)
        self.driver_sel.changed.connect(self._on_driver)
        self._sync(); self.refresh()

    # --- state -------------------------------------------------------------
    def _sync(self):
        self.sliders.sync(lambda attr: getattr(self.geo, attr))

    def _on_slider(self, attr: str, v: float):
        self.geo = replace(self.geo, **{attr: v})
        self._sync(); self.refresh()

    def _on_drag(self, x_back: float, x_duct: float, y_duct: float):
        g = self.geo
        self.geo = replace(g, back_x=float(np.clip(x_back, 0.02, g.W / 2 - 0.03)),
                           centre_slot_w=float(np.clip(2 * (x_duct - g.t), 0.02, g.W / 2)),
                           centre_slot_l=float(np.clip(y_duct, g.t, g.H - 0.1)))
        self._sync(); self.refresh()

    def _set_driver(self, spec: DriverSpec):
        self.driver = to_driver(spec)
        self.setWindowTitle(f"X1 physics in the MTB-246 layout — 2 × {spec.name} facing a shared centre chamber")

    def _on_driver(self, spec: DriverSpec):
        self._set_driver(spec); self.refresh()

    def _on_preset(self, name: str):
        self.geo = m.PRESETS[name]; self._sync(); self.refresh()

    def _on_drive(self, *_):
        self.drive = m.Drive(Eg=self.volt.value(), n_cabinets=int(self.n_cab.currentText()))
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
        d = self.drive
        x1d = (x1.charts(DOUBLE_X1, x1.Drive(Eg=d.Eg, n_cabinets=d.n_cabinets), ui.F, self.driver).spl["combined"]
               if self.cmp_x1.isChecked() else None)
        mrd = (mirrored.charts(mirrored.REFERENCE, mirrored.Drive(Eg=d.Eg, n_cabinets=d.n_cabinets), ui.F).spl["combined"]
               if self.cmp_mir.isChecked() else None)
        self.charts.set_extra("double X1", (0, 150, 150), x1d, dash=False)
        self.charts.set_extra("mirrored design", (200, 0, 160), mrd, dash=False)
        extra += [x for x in (x1d, mrd) if x is not None]
        self.charts.fit_levels(c, extra)
        self.charts.set_xmax(self.driver.xmax * 1e3)
        self._info(c)

    def _info(self, c):
        g, v, t = self.geo, c.volumes, c.tuning
        band = (ui.F >= 30) & (ui.F <= 80)
        spl, lim = c.spl["combined"], np.minimum(*c.max_spl.values())
        cone = v.cone
        self.info.setText(
            f"<b>Cabinet</b> {g.W * 1000:.0f} × {g.H * 1000:.0f} × {g.D * 1000:.0f} mm inside "
            f"({g.W * g.H * g.D * 1e3:.0f} L) · baffles {v.baffle_len * 100:.1f} cm, "
            f"{v.baffle_angle:+.1f}° (+ = converging to the front)<br>"
            f"<b>Cone chamber</b> {cone.volume * 1e3:.0f} L · tuned {t['cone chamber']:.1f} Hz · back "
            f"{cone.S_back * 1e4:.0f} → drivers {cone.S_driver * 1e4:.0f} → duct {cone.S_inlet * 1e4:.0f} cm²<br>"
            f"<b>Magnet chambers</b> 2 × {v.magnet_each * 1e3:.0f} L · tuned {t['magnet chambers']:.1f} Hz<br>"
            f"30–80 Hz: {spl[band].min():.1f}–{spl[band].max():.1f} dB at {self.drive.Eg:.2f} V · "
            f"max SPL ≥ {lim[band].min():.1f} dB · {self.drive.n_cabinets} cabinet(s)"
            f"{ui.warnings_html(v.warnings)}")


def main():
    ui.run(MainWindow)


if __name__ == "__main__":
    main()
