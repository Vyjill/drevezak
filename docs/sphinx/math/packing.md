---
file_format: mystnb
kernelspec:
  name: python3
  display_name: Python 3
---

# Packed cabinets

For anyone comparing the Cabinet tab's **Cabinets** count with the Stack tab, or wondering how far either can be trusted for an array. Both model packed cabinets, in different ways. Until 2026-12-16 they disagreed by up to 12 dB below 120 Hz for four X1s. This page shows why, what fixed it, and how close they now come.

```{code-cell} ipython3
:tags: [remove-cell]

%config InlineBackend.figure_formats = ["svg"]
import matplotlib as mpl

mpl.rcParams.update({
    "figure.figsize": (7.5, 3.2), "figure.dpi": 96, "font.size": 9, "axes.grid": True,
    "grid.color": "#ddd", "axes.spines.top": False, "axes.spines.right": False,
    "axes.prop_cycle": mpl.cycler(color=["#1b64be", "#e8731a", "#2a9d6e", "#c0392b", "#7d5ba6"]),
    "svg.hashsalt": "drevezak",
})
```

## Two models of one array

| | Cabinet tab, N cabinets | Stack tab, coupled |
|---|---|---|
| Layout | Packed along the extrusion: side by side for a side section, stacked for a plan section | Where you place them |
| Network | One network, every volume, area and driver × N | One per cabinet, reduced to its radiators, all solved together |
| Separate openings | N times as many, each loaded on its own | Monopoles loading each other, and their ground images |
| Joined openings (slots, mouths) | One opening N times the area | One per cabinet, touching its neighbours |
| Ground | None: half-space through an infinite front wall | Rigid, by images |

Where both describe the same array (four cabinets packed along the extrusion, below 120 Hz, where the array is small against the wavelength), they should agree on what packing changes.

```{code-cell} ipython3
import json

import matplotlib.pyplot as plt
import numpy as np

rho, c = 1.205, 343.0
app = json.load(open("../_generated/math/packing.json", encoding="utf-8"))
f = np.array(app["freqs"])
print(f"{len(app['types'])} types, {len(f)} frequencies from {f[0]:g} to {f[-1]:g} Hz")
```

## What went wrong: a slot is not a circle

The count merges the X1's four slots into one opening of four times the area, and the opening's air mass, its end correction, sets the tuning. The radiator was a circular piston of that area. A long slot holds far less air at its end than a circle of the same area (see [Slots and mouths](cabinet.md#slots-and-mouths-rectangles)):

```{code-cell} ipython3
def end_circle(S):
    return 8 / (3 * np.pi) * np.sqrt(S / np.pi)

def end_rectangle(S, h):
    w = S / h
    d = np.hypot(w, h)
    return (2 * w * w * h * np.log((d + h) / w) + 2 * w * h * h * np.log((d + w) / h)
            + 2 / 3 * (w**3 + h**3 - d**3)) / (2 * np.pi * S)

def parts(n):
    els = app["x1"][n]["network"]["elements"]
    find = lambda kind, label: next(e for e in els if e["type"] == kind and e["label"] == label)
    return {name: (find("chamber", chamber), find("duct", name), find("radiator", name))
            for name, chamber in (("bottom slot", "cone chamber"), ("top slot", "magnet chamber"))}

print(f"{'X1 slot':<12} {'cabinets':>8} {'w × h (m)':>12} {'circle Δ':>9} {'rectangle Δ':>12}")
for n in ("1", "4"):
    for name, (_, duct, rad) in parts(n).items():
        S, h = rad["area"], rad["side"]
        print(f"{name:<12} {n:>8} {S / h:>6.2f} × {h:.2f} {end_circle(S):>8.3f} m {end_rectangle(S, h):>10.3f} m")
```

The top slot's duct is short, so the end correction is most of its air. With the circle it doubled when four cabinets merged; the slot's rectangle grows by a third. The circle put the array's magnet chamber about 10 Hz low, the bandpass moved, and the level changed by up to 12 dB.

## The fix: rectangles

Slots and joined mouths now radiate as rectangles, in the Cabinet tab and in the stack: the radiator carries the rectangle's side across the joining direction, and the count lengthens the rectangle. The tunings in the read-outs use the same end correction. Checked here against the app's read-outs, for one and four X1s, with the circle's tuning for comparison:

```{code-cell} ipython3
def tuning(chamber, duct, end):
    return c / (2 * np.pi) * np.sqrt(duct["area"] / (chamber["volume"] * (duct["length"] + end)))

print(f"{'chamber':<16} {'cabinets':>8} {'app':>9} {'rectangle':>10} {'circle':>8}")
for n in ("1", "4"):
    readouts = {r["label"]: r["value"] for r in app["x1"][n]["readouts"]}
    for name, (chamber, duct, rad) in parts(n).items():
        label = chamber["label"].capitalize()
        theirs = float(readouts[label].split("tuned ")[1].split(" ")[0])
        mine = tuning(chamber, duct, end_rectangle(rad["area"], rad["side"]))
        old = tuning(chamber, duct, end_circle(rad["area"]))
        assert abs(mine - theirs) <= 0.05, (label, n)
        print(f"{label:<16} {n:>8} {theirs:>6.1f} Hz {mine:>7.2f} Hz {old:>5.1f} Hz")
```

## How close the two models come

What packing four cabinets changes, in each model:
- **Cabinet tab:** the SPL of four cabinets less one cabinet's plus 12 dB (four in phase).
- **Stack:** coupled less decoupled for four cabinets, less the same for one cabinet alone. The single cabinet's term removes the ground's effect on its own openings, which the Cabinet tab does not model.

Cabinets packed along each type's extrusion, on rigid ground, a mic on the ground 10 m ahead; the largest difference between the two models in each band:

```{code-cell} ipython3
def db_gap(t):
    tab = np.array(t["tab"][1]) - np.array(t["tab"][0]) - 20 * np.log10(4)
    (one_alone, one_coupled), (four_alone, four_coupled) = (np.array(x) for x in t["stack"]["one"]), (np.array(x) for x in t["stack"]["four"])
    stack = (four_coupled - four_alone) - (one_coupled - one_alone)
    return tab, stack

bands = ((20, 60), (60, 120))
print(f"{'type':<46} {'packed':>7} " + " ".join(f"{a}–{b} Hz".rjust(10) for a, b in bands))
worst = {}
for t in app["types"]:
    tab, stack = db_gap(t)
    gaps = [np.abs(tab - stack)[(f >= a) & (f <= b)].max() for a, b in bands]
    worst[t["id"]] = max(gaps)
    print(f"{t['name']:<46} {t['axis']:>7} " + " ".join(f"{g:>7.1f} dB" for g in gaps))
```

```{code-cell} ipython3
:tags: [hide-input]

fig, axes = plt.subplots(1, 3, figsize=(11, 3), sharey=True, layout="constrained")
for ax, id_ in zip(axes, ("x1", "paraflex", "bandpass6")):
    t = next(t for t in app["types"] if t["id"] == id_)
    tab, stack = db_gap(t)
    ax.semilogx(f, tab, label="Cabinet tab")
    ax.semilogx(f, stack, label="Stack, coupled")
    ax.set(title=t["name"], xlabel="Hz")
    ax.set_xticks([20, 30, 50, 80, 120], ["20", "30", "50", "80", "120"])
axes[0].set_ylabel("what packing four changes (dB)")
axes[0].legend()
plt.show()
```

What still separates them, below 120 Hz:
- **Touching openings.** The stack takes each cabinet's part of a joined slot as a monopole loading its neighbours: that underestimates the air mass between parts that touch, slightly. The Cabinet tab's one long rectangle has it exactly, but ignores the panels between the parts. The plan sections, whose mouths stack end to end, differ most.
- **Separate openings.** The Cabinet tab loads the ports of packed cabinets each on its own, with no mutual radiation; the stack couples them. Packing changes a bandpass by about 1 dB in the stack, by nothing in the Cabinet tab.
- **The ground** under raised openings, which only the stack has, is removed here to first order only.

Above 120 Hz the array spans a sizeable part of a wavelength, and the deep dips of the slot and horn types shift by a few hertz between the models. Compare there with the Stack tab only.

```{code-cell} ipython3
:tags: [remove-cell]

assert max(worst.values()) < 3.5, worst
```
