"""
Mirrored double X1 simulator: two LF18G401 on facing baffles fire into a
shared reversed-horn centre chamber, magnets in two vented back chambers.

Drag the round handles on the cross-section (top and bottom of the right
baffle; the left one mirrors it) or move any slider: volumes, tunings and
the eight charts update instantly.

    poetry run mirrored-app        # or: python -m simu_caissons.ui.mirrored_app
"""
from __future__ import annotations

from dataclasses import replace

import numpy as np
from PySide6 import QtCore, QtWidgets

from ..acoustics import LF18G401
from ..models import mirrored as m
from . import common as ui

COLOURS = {"mouth": (40, 120, 220), "rear ports": (220, 90, 40)}

# keys are "<owner>.<attribute>", owner being the Geometry ("geo") or the Drive ("drive")
SLIDERS = [
    ("Outer box", [
        ui.Slider("Width", "geo.W", 600, 1600, 1000, "mm"),
        ui.Slider("Height", "geo.H", 450, 1000, 1000, "mm"),
        ui.Slider("Depth", "geo.D", 250, 800, 1000, "mm"),
    ]),
    ("Driver baffles", [
        ui.Slider("Offset from centre", "geo.baffle_x", 30, 450, 1000, "mm"),
        ui.Slider("Angle", "geo.baffle_angle", -200, 300, 10, "°"),
    ]),
    ("Drivers", [
        ui.Slider("Height on baffle", "geo.driver_pos", 20, 80, 100, "×H"),
    ]),
    ("Rear ports (each side)", [
        ui.Slider("Width", "geo.rear_port_w", 10, 200, 1000, "mm"),
        ui.Slider("Length", "geo.rear_port_l", 20, 700, 1000, "mm"),
    ]),
    ("Drive (2 × LF18G401 parallel)", [
        ui.Slider("Voltage", "drive.Eg", 10, 1000, 10, "V"),
    ]),
]


class SectionView(ui.SectionView):
    """Front cross-section; handles at the top and bottom of the right baffle slide horizontally."""
    baffle_moved = QtCore.Signal(float, float)   # x_top, x_bottom of the right baffle

    def __init__(self):
        super().__init__()
        self.h_top, self.h_bot = self._add_handle(), self._add_handle()

    def _on_drag(self, *_):
        if self._lock or self._g is None:
            return
        self._lock = True
        self.h_top.setPos(self.h_top.pos().x(), self._g.H)
        self.h_bot.setPos(self.h_bot.pos().x(), 0.0)
        self._lock = False
        self.baffle_moved.emit(self.h_top.pos().x(), self.h_bot.pos().x())

    def draw(self, g: m.Geometry, warn: bool):
        """Redraws cabinet `g`; baffles turn red if `warn`."""
        self._reset(g)
        W2, H = g.W / 2, g.H
        top, bot = m.baffle_ends(g)
        # chambers, then the air in the rear ports
        self._add(ui.poly_item([(-top, H), (top, H), (bot, 0), (-bot, 0)], (120, 170, 240, 90)))
        for s in (-1, 1):
            self._add(ui.poly_item([(s * top, H), (s * W2, H), (s * W2, 0), (s * bot, 0)], (120, 210, 120, 90)))
        for s in (-1, 1):
            x0 = s * (W2 - g.rear_port_w)
            self._add(ui.poly_item([(x0, 0), (s * W2, 0), (s * W2, g.rear_port_l), (x0, g.rear_port_l)],
                                   (245, 225, 70, 200)))
        # outer panels; bottom panel open at the rear ports and at the centre mouth
        self._line([-W2, -W2, W2, W2], [0, H, H, 0], width=4)
        for s in (-1, 1):
            x = s * (W2 - g.rear_port_w)
            self._line([s * bot, x], [0, 0], width=4)
            self._line([x, x], [0, g.rear_port_l], width=3)
        # baffles and drivers: cone in the centre chamber, magnet in the back chamber
        col = (220, 60, 60) if warn else (60, 60, 60)
        L_b = g.H / np.cos(np.radians(g.baffle_angle))
        for s in (-1, 1):
            self._line([s * top, s * bot], [H, 0], width=5, color=col)
            ux, uy = s * (top - bot) / L_b, g.H / L_b              # up along the baffle
            n = (uy, -ux) if s > 0 else (-uy, ux)                   # into the back chamber
            along = g.driver_pos * L_b
            self._add(*ui.driver_items((s * bot + ux * along, uy * along), (ux, uy), n, LF18G401))
        self._lock = True
        self.h_top.setPos(top, H)
        self.h_bot.setPos(bot, 0)
        self._lock = False
        self._frame((g.W, g.H), (-W2 - 0.05, W2 + 0.05), (-0.08, H + 0.05))


class MainWindow(QtWidgets.QMainWindow):
    def __init__(self):
        super().__init__()
        self.setWindowTitle("Double X1 — reversed-horn front, vented back chambers, 2 × LF18G401")
        self.geo, self.drive = m.Geometry(), m.Drive()

        self.section = SectionView()
        self.section.baffle_moved.connect(self._on_baffle_drag)
        self.info = ui.info_label()

        controls = QtWidgets.QWidget(); form = QtWidgets.QVBoxLayout(controls)
        self.sliders = ui.SliderSet(form, SLIDERS, self._on_slider)
        self.n_cab = ui.combo(["1", "2", "4", "8", "16"])
        self.n_cab.currentTextChanged.connect(self._on_cabinets)
        self.overlay = QtWidgets.QCheckBox("Overlay 1 / 2 / 4 / 8 cabinets on the SPL chart")
        self.overlay.toggled.connect(lambda _: self.refresh())
        form.addWidget(ui.form_box("Array of identical cabinets (stacked, mouths joined)",
                                   [("Cabinets", self.n_cab)], [self.overlay]))
        reset = QtWidgets.QPushButton("Reset to defaults"); reset.clicked.connect(self._reset)
        form.addWidget(reset); form.addStretch(1)

        self.charts = ui.ChartGrid(COLOURS, "Air velocity at mouth and ports (m/s rms)", band=None)
        ui.assemble(self, self.section, self.info, controls, self.charts)
        self._sync(); self.refresh()

    # --- state -------------------------------------------------------------
    def _get(self, key: str) -> float:
        owner, attr = key.split(".")
        return getattr(self.geo if owner == "geo" else self.drive, attr)

    def _sync(self):
        self.sliders.sync(self._get)

    def _on_slider(self, key: str, v: float):
        owner, attr = key.split(".")
        if owner == "geo":
            self.geo = replace(self.geo, **{attr: v})
        else:
            self.drive = replace(self.drive, **{attr: v})
        self._sync(); self.refresh()

    def _on_baffle_drag(self, x_top: float, x_bot: float):
        x_top = float(np.clip(x_top, 0.01, self.geo.W / 2 - 0.02))
        x_bot = float(np.clip(x_bot, 0.01, self.geo.W / 2 - 0.02))
        ang = np.degrees(np.arctan((x_bot - x_top) / self.geo.H))
        self.geo = replace(self.geo, baffle_x=(x_top + x_bot) / 2, baffle_angle=float(ang))
        self._sync(); self.refresh()

    def _on_cabinets(self, text: str):
        self.drive = replace(self.drive, n_cabinets=int(text))
        self.refresh()

    def _reset(self):
        self.geo, self.drive = m.Geometry(), m.Drive()
        self.n_cab.blockSignals(True); self.n_cab.setCurrentText("1"); self.n_cab.blockSignals(False)
        self._sync(); self.refresh()

    # --- view --------------------------------------------------------------
    def refresh(self):
        c = m.charts(self.geo, self.drive, ui.F)
        v = m.volumes(self.geo)                      # one cabinet, for the read-out
        self.section.draw(self.geo, bool(v.warnings))
        self.charts.update_charts(c)
        overlay = ({n: m.charts(self.geo, replace(self.drive, n_cabinets=n), ui.F).spl["combined"]
                    for n in ui.OVERLAY} if self.overlay.isChecked() else None)
        self.charts.set_overlay(overlay)
        self.charts.fit_levels(c, list(overlay.values()) if overlay else [])
        N = self.drive.n_cabinets
        band = (ui.F >= 40) & (ui.F <= 100)
        spl = c.spl["combined"]
        fh = v.front
        self.info.setText(
            f"<b>Centre horn</b> {fh.volume * 1e3:.1f} L · closed top {fh.S_top * 1e4:.0f} cm² → "
            f"driver {fh.S_driver * 1e4:.0f} cm² → mouth {fh.S_mouth * 1e4:.0f} cm² "
            f"(stub {fh.L_stub * 100:.1f} cm, horn {fh.L_horn * 100:.1f} cm)<br>"
            f"<b>Back chambers</b> 2 × {v.back_each * 1e3:.1f} L · tuned {c.tuning['rear']:.1f} Hz<br>"
            f"Baffle length {v.baffle_len * 100:.1f} cm · angle {self.geo.baffle_angle:.1f}° · "
            f"SPL 40–100 Hz: {spl[band].min():.1f}–{spl[band].max():.1f} dB at {self.drive.Eg:.1f} V"
            f" per cabinet · {N} cabinet{'s' if N > 1 else ''}, {2 * N} drivers"
            f"{ui.warnings_html(v.warnings)}")


def main():
    ui.run(MainWindow)


if __name__ == "__main__":
    main()
