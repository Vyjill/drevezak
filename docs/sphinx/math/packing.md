---
file_format: mystnb
kernelspec:
  name: python3
  display_name: Python 3
---

# Packed cabinets

For anyone comparing Cabinet with Stack. Both solve the same physical array. This notebook checks every built-in layout and shows how splitting a wide mouth between two cabinets affects tuning.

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

## Reproduce the Cabinet array in Stack

Pack the boxes along the extrusion. A side section gives a row, a plan gives a vertical stack and a front section gives a line extending backwards. Centre the array at $x=0$ on rigid ground with the front at $z=0$. Each cabinet has its own network. The [coupled solver](stack.md) includes the pressure from every opening and its ground image.

Put the mic on the ground 10 m ahead. Cabinet adds $20\log_{10}(10)=20$ dB for a 1 m reference. This preserves the path differences at 10 m. Moving the mic to 1 m changes those differences.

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

A long slot holds less air at its end than a circular piston of equal area. Compare their [end corrections](cabinet.md#slots-and-mouths-rectangles) for an X1 and a hypothetical continuous slot four times as wide.

```{code-cell} ipython3
def end_circle(S):
    return 8 / (3 * np.pi) * np.sqrt(S / np.pi)

def end_rectangle(S, h):
    w = S / h
    d = np.hypot(w, h)
    return (2 * w * w * h * np.log((d + h) / w) + 2 * w * h * h * np.log((d + w) / h)
            + 2 / 3 * (w**3 + h**3 - d**3)) / (2 * np.pi * S)

def parts():
    els = app["x1"]["1"]["network"]["elements"]
    find = lambda kind, label: next(e for e in els if e["type"] == kind and e["label"] == label)
    return {name: (find("chamber", chamber), find("duct", name), find("radiator", name))
            for name, chamber in (("bottom slot", "cone chamber"), ("top slot", "magnet chamber"))}

print(f"{'X1 slot':<12} {'cabinets':>8} {'w × h (m)':>12} {'circle Δ':>9} {'rectangle Δ':>12}")
for n in ("1", "4"):
    for name, (_, duct, rad) in parts().items():
        S, h = int(n) * rad["area"], rad["side"]
        print(f"{name:<12} {n:>8} {S / h:>6.2f} × {h:.2f} {end_circle(S):>8.3f} m {end_rectangle(S, h):>10.3f} m")
```

The top slot has a short duct, so its end correction strongly affects tuning. The read-outs describe one cabinet. In the coupled solve, adjacent rectangular mouths share a flange and load each other.

```{code-cell} ipython3
def tuning(chamber, duct, end):
    return c / (2 * np.pi) * np.sqrt(duct["area"] / (chamber["volume"] * (duct["length"] + end)))

readouts = {r["label"]: r["value"] for r in app["x1"]["1"]["readouts"]}
for name, (chamber, duct, rad) in parts().items():
    label = chamber["label"].capitalize()
    theirs = float(readouts[label].split("tuned ")[1].split(" ")[0])
    mine = tuning(chamber, duct, end_rectangle(rad["area"], rad["side"]))
    assert abs(mine - theirs) <= 0.05, label
    print(f"{label}: {mine:.2f} Hz")
```

## Check both tabs

Compare one and four cabinets at every frequency. The fixture rounds results to 12 significant digits.

```{code-cell} ipython3
for design in app["types"]:
    for n, key in enumerate(("one", "four")):
        mic = np.array(design["stack"]["rigid"][key][1])
        np.testing.assert_allclose(design["tab"][n], mic + 20, atol=1e-8, rtol=0)
    print(design["name"], design["axis"], "OK")
```

## Packed against one wide cabinet

The stack can check itself. Two one-driver X1s packed side by side are nearly one two-driver X1: the same chambers, and their slots end to end, apart from the two panels between them. In the stack, on rigid ground, a mic on the ground 10 m ahead:

```{code-cell} ipython3
split = app["split"]
bands = ((20, 60), (60, 120))
packed, wide = (np.array(split[k]["spl"]) for k in ("packed", "wide"))
print(f"widths: packed {split['packed']['width']:.3f} m, one wide cabinet {split['wide']['width']:.3f} m")
print(f"{'stack':<10} " + " ".join(f"{a}–{b} Hz".rjust(10) for a, b in bands))
for i, label in enumerate(("decoupled", "coupled")):
    gap = np.abs(packed[i] - wide[i])
    print(f"{label:<10} " + " ".join(f"{gap[(f >= a) & (f <= b)].max():>7.1f} dB" for a, b in bands))
```

```{code-cell} ipython3
:tags: [hide-input]

fig, ax = plt.subplots(layout="constrained")
for i, label in enumerate(("decoupled", "coupled")):
    ax.semilogx(f, packed[i] - wide[i], label=label)
ax.set(title="Two packed X1s less one two-driver X1 (dB)", xlabel="Hz")
ax.set_xticks([20, 30, 50, 80, 120], ["20", "30", "50", "80", "120"])
ax.legend()
plt.show()
```

Decoupled, each piece of slot is a short slot alone in a half-space: its air mass is too small, and the chambers tune high. Coupled, the pieces load each other and the two layouts come within the panels' difference.

```{code-cell} ipython3
:tags: [remove-cell]

assert np.abs(packed[1] - wide[1]).max() < 0.5
```
