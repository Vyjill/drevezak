---
file_format: mystnb
kernelspec:
  name: python3
  display_name: Python 3
---

# The stack simulation

For anyone who wants to check, reproduce or extend what the Stack tab's map and mics show. This notebook places four cabinets, filters them, and sums their openings as sources, outdoors and then in a room, with NumPy and SciPy only: first with each cabinet solved alone, then coupled, every opening loading every other one, as the app does by default. The last section compares every number with the app's.

The example: four default **Vented** boxes ([the cabinet notebook](cabinet.md)'s).

| Cabinet | Where | Filters |
|---|---|---|
| A | On the ground, left | High-pass Butterworth 12 dB/oct at 30 Hz, low-pass Linkwitz–Riley 24 dB/oct at 100 Hz |
| B | On the ground, right of A | The same |
| C | On top of A and B, laid on its side | The same |
| D | Turned round, 1 m behind A and B | Low-pass Butterworth 24 dB/oct at 80 Hz |

The map is at 63 Hz, 1.2 m above the ground. The mics are 10 m away: in front, to the right, behind.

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

## The principle: decoupled superposition

This is the app's model with **Coupling** off, and in a room; [Coupling](#coupling-the-openings-load-each-other) below is the one it uses outdoors with Coupling on.

1. **Each design is solved alone,** as one cabinet, at its own drive level: the network of the [cabinet notebook](cabinet.md).
2. **Each opening of each placed cabinet becomes a point source** (a monopole) whose strength is the opening's flow, times the cabinet's filters.
3. **The sources' pressures add** at each point: in the open air, with or without the ground's reflection, or in a room, from its modes.

Exact while a cabinet's neighbours do not change the load its openings see. That holds for direct radiators small against the wavelength; for a horn's large mouth the neighbours change its loading, and the sum is an approximation. The cabinets neither shadow nor scatter sound, and an opening radiates equally in every direction.

```{code-cell} ipython3
import json

import matplotlib.pyplot as plt
import numpy as np
from scipy.special import j0, j1, struve, y0, y1

rho, c = 1.205, 343.0
app = json.load(open("../_generated/math/stack.json", encoding="utf-8"))
design = app["designs"][0]
r = design["frequencies"]
f = np.logspace(np.log10(r["min"]), np.log10(r["max"]), r["points"])  # the mics' sweep
f_map = app["map"]["plane"]["frequency"]
print(f"mics: {len(f)} frequencies, {f[0]:g} to {f[-1]:g} Hz; map: {f_map} Hz")
```

The cabinet notebook's solver, condensed: elements, their laws, and the modified nodal analysis.

```{code-cell} ipython3
:tags: [hide-input]

def radiator(S, n, k):
    x = 2 * k * np.sqrt(S / n / np.pi)
    return rho * c / (S / n) * ((1 - 2 * j1(x) / x) + 1j * 2 * struve(1, x) / x) / n


def duct(S, L, k):
    zc, cs, sn = rho * c / S, np.cos(k * L), np.sin(k * L)
    return np.array([[cs, 1j * zc * sn], [1j * sn / zc, cs]])


def law(e, w, eg):
    t, k = e["type"], w / c
    if t == "chamber":
        return "z", e["node"], "ground", 1 / (1j * w * e["volume"] / (rho * c**2))
    if t == "radiator":
        return "z", e["node"], "ground", radiator(e["area"], e["count"], k)
    if t == "branch":
        C = e.get("compliance")
        Z = e["resistance"] + 1j * w * e["mass"] + (0 if C is None else 1 / (1j * w * C))
        return "z", e["a"], e["b"], Z
    if t == "duct":
        return "t", e["a"], e["b"], duct(e["area"], e["length"], k)
    d, n = e["driver"], e["count"]
    zeb = d["re"] / n + 1j * w * d["le"] / n
    zm = n * (d["rms"] + 1j * w * d["mms"] + 1 / (1j * w * d["cms"]))
    sd = n * d["sd"]
    return "s", e["front"], e["rear"], (eg * d["bl"] / (zeb * sd), d["bl"] ** 2 / (zeb * sd**2) + zm / sd**2)


def assemble(elements, fr, eg, held=False):
    """Returns the equations at fr (matrix, right-hand side) and the number of node pressures
    among the unknowns, which then hold one flow per element. If held, each radiator holds its
    node at the pressure its row's right-hand side gives (0 here), instead of its radiation load."""
    keys = ("node", "a", "b", "front", "rear")
    nodes = [n for n in dict.fromkeys(e[k] for e in elements for k in keys if k in e) if n != "ground"]
    row = {n: i for i, n in enumerate(nodes)}
    n = len(nodes) + len(elements)
    M, rhs = np.zeros((n, n), complex), np.zeros(n, complex)

    def add(r, col, value):
        if r is not None and col is not None:
            M[r, col] += value

    for j, e in enumerate(elements):
        u = len(nodes) + j
        kind, a, b, value = law(e, 2 * np.pi * fr, eg)
        if held and e["type"] == "radiator":
            value = 0
        pa, pb = row.get(a), row.get(b)
        if kind == "z":
            add(pa, u, 1), add(pb, u, -1), add(u, pa, 1), add(u, pb, -1), add(u, u, -value)
        elif kind == "t":
            (A, B), (C, D) = value
            add(pa, pb, C), add(pa, u, D), add(pb, u, -1), add(u, pa, 1), add(u, pb, -A), add(u, u, -B)
        else:
            add(pa, u, -1), add(pb, u, 1), add(u, pa, 1), add(u, pb, -1), add(u, u, value[1])
            rhs[u] = value[0]
    return M, rhs, len(nodes)


def solve(elements, f, eg):
    """Returns the element flows: one row per frequency, one column per element."""
    flows = []
    for fr in f:
        M, rhs, k = assemble(elements, fr, eg)
        flows.append(np.linalg.solve(M, rhs)[k:])
    return np.array(flows)
```

## Each design's openings

The design's network says how much air leaves through each radiator; its layout says where each opening is. A radiator with several openings (the two ports) shares its flow equally between them.

```{code-cell} ipython3
elements = app["network"]["elements"]
cabinet = app["cabinets"][0]
size = np.array(cabinet["size"])  # outer width, height, depth
radiator_of = {e["name"]: j for j, e in enumerate(elements) if e["type"] == "radiator"}
openings = cabinet["openings"]
share = {o["name"]: 1 / sum(p["name"] == o["name"] for p in openings) for o in openings}


def opening_flows(f):
    """Returns each opening's flow (m³/s rms, out of the cabinet): one row per opening."""
    U = solve(elements, f, app["voltage"])
    return np.array([U[:, radiator_of[o["name"]]] * share[o["name"]] for o in openings])


flows, flows_map = opening_flows(f), opening_flows([f_map])[:, 0]
for o, u in zip(openings, flows_map):
    print(f"{o['name']:<5} at {np.round(o['at'], 3)} m: |U| = {abs(u) * 1e3:.2f} L/s at {f_map} Hz")
```

## Placing the openings

Two frames, both in metres:

- **The cabinet's:** $x$ across from its left edge seen from the front, $y$ up from its bottom, $z$ forward from its front face, so the box spans $-d \le z \le 0$.
- **The stack's:** $X$ to the right seen from the front, $Y$ up from the ground, $Z$ forward, towards the audience.

A cabinet of outer size $(w, h, d)$, placed with its box's bottom-left corner seen from the front at $(X_0, Y_0)$ and its frontmost face at $Z = -s$ (the setback), maps its point $(x, y, z)$ in three steps:

1. **Turned round** (a cardioid's rear cabinet): it turns about its vertical centre line, so that its back panel faces forward: $(x, y, z) \to (w - x,\ y,\ -d - z)$.
2. **Quarter turns** $q$, clockwise seen from the front, keeping its bottom-left corner in place: $(u, v) \to (v,\ w - u)$ for one turn, $(w - u,\ h - v)$ for two, $(h - v,\ u)$ for three. On its side, its width and height swap.
3. **Moved into place:** $(X, Y, Z) = (X_0 + u,\ Y_0 + v,\ -s + z)$.

```{code-cell} ipython3
def place(pl, size, p):
    """Returns point p of a cabinet of outer size `size` placed as pl, in the stack's frame."""
    w, h, d = size
    u, v, z = (w - p[0], p[1], -d - p[2]) if pl["reversed"] else p
    u, v = {0: (u, v), 1: (v, w - u), 2: (w - u, h - v), 3: (h - v, u)}[pl["rotation"] % 4]
    return np.array([pl["x"] + u, pl["y"] + v, -pl["setback"] + z])


placements = [pl for pl in app["placements"] if not pl["muted"]]  # a muted cabinet gives none
at = np.array([place(pl, size, o["at"]) for pl in placements for o in openings])
owner = np.repeat(np.arange(len(placements)), len(openings))
for (X, Y, Z), k, o in zip(at, owner, openings * len(placements)):
    print(f"{'ABCD'[k]} {o['name']:<5} X = {X:6.3f}  Y = {Y:5.3f}  Z = {Z:6.3f}")
```

```{code-cell} ipython3
:tags: [hide-input]

fig, (front, top) = plt.subplots(1, 2, figsize=(8, 3.4), layout="constrained")
for pl, name in zip(placements, "ABCD"):
    w, h, d = (size[1], size[0], size[2]) if pl["rotation"] % 2 else size
    box = dict(fill=False, lw=1, ec="#555", ls="--" if pl["reversed"] else "-")
    front.add_patch(plt.Rectangle((pl["x"], pl["y"]), w, h, **box))
    top.add_patch(plt.Rectangle((pl["x"], -pl["setback"] - d), w, d, **box))
    front.text(pl["x"] + w / 2, pl["y"] + h - 0.08, name, ha="center", color="#555")
for ax, (i, j), labels in [(front, (0, 1), ("X (m)", "Y (m)")), (top, (0, 2), ("X (m)", "Z (m)"))]:
    for name, colour in [("cone", "#1b64be"), ("port", "#e8731a")]:
        mask = np.array([o["name"] == name for o in openings] * len(placements))
        ax.scatter(at[mask, i], at[mask, j], s=18, color=colour, label=name, zorder=3)
    ax.set(xlabel=labels[0], ylabel=labels[1], aspect="equal")
front.set(title="Front view (D, dashed, is behind)", ylim=(-0.1, 1.45))
top.set(title="Top view (the audience is at the top)", ylim=(-1.9, 0.3))
front.legend(fontsize=7, loc="upper right")
plt.show()
```

## Filters

Each cabinet's high- and low-pass, as a DSP puts them before its amplifier, are analog prototypes: at bass frequencies a 48 kHz DSP's filters respond the same. With $s = j f/f_c$:

- **Butterworth** of order $n$, low-pass: its $n$ poles are evenly spread on the left half of the unit circle,

$$
H(s) = \prod_{k=1}^{n} \frac{1}{s - p_k}, \qquad p_k = e^{\,j\pi(2k + n - 1)/(2n)}
$$

- **High-pass:** the low-pass at $1/s$.
- **Linkwitz–Riley** of order $2m$: a Butterworth of order $m$, squared. $-6$ dB at the corner, so that a high- and a low-pass at the same corner sum flat.

The cabinet's network is linear, so filtering its drive filters everything the drive causes: each opening's flow is multiplied by $G(f) = H_\text{high}(f)\,H_\text{low}(f)$, phase included. No new solve is needed.

```{code-cell} ipython3
def butterworth(n, s):
    poles = np.exp(1j * np.pi * (2 * np.arange(1, n + 1) + n - 1) / (2 * n))
    return 1 / np.prod(s[..., None] - poles, axis=-1)


def response(flt, f, high):
    """Returns the response of filter flt (as the app stores it) at f, as a high- or low-pass."""
    s = 1j * np.asarray(f, float) / flt["frequency"]
    if high:
        s = 1 / s
    if flt["kind"] == "linkwitz-riley":
        return butterworth(flt["order"] // 2, s) ** 2
    return butterworth(flt["order"], s)


def gain(pl, f):
    g = np.ones(np.shape(f), complex)
    if pl["highpass"]:
        g = g * response(pl["highpass"], f, high=True)
    if pl["lowpass"]:
        g = g * response(pl["lowpass"], f, high=False)
    return g


at_corner = abs(response(placements[0]["lowpass"], [100.0], high=False)[0])
print(f"LR24 at its corner: {20 * np.log10(at_corner):.2f} dB")
```

```{code-cell} ipython3
:tags: [hide-input]

ff = np.logspace(1, np.log10(500), 300)
fig, (mag, ph) = plt.subplots(1, 2, figsize=(8, 3), layout="constrained")
for pl, label in [(placements[0], "A, B, C: HP BW12 30 Hz, LP LR24 100 Hz"), (placements[3], "D: LP BW24 80 Hz")]:
    g = gain(pl, ff)
    mag.semilogx(ff, 20 * np.log10(np.abs(g)), label=label)
    ph.semilogx(ff, np.degrees(np.angle(g)))
mag.set(title="Filter gain (dB)", ylim=(-40, 3), xlabel="Hz")
ph.set(title="Filter phase (°)", ylim=(-180, 180), xlabel="Hz")
mag.legend(fontsize=7)
plt.show()
```

## In the open air

A monopole of flow $U$ in free field gives, at distance $r$:

$$
p = \frac{j\omega\rho}{4\pi}\,U\,\frac{e^{-jkr}}{r}
$$

A **rigid ground**, the plane $Y = 0$, reflects every source without loss: each source gets its mirror image at $(X, -Y, Z)$. A source on the ground and its image coincide, doubling the pressure: the half-space pressure of a point source. **Free field** leaves the images out.

Summing over the openings $o$, each with its cabinet's filter gain $G_o$:

$$
p(\mathbf{r}) = \frac{j\omega\rho}{4\pi} \sum_o G_o U_o \left(\frac{e^{-jkr_o}}{r_o} + \frac{e^{-jkr'_o}}{r'_o}\right)
$$

$r_o$ is the distance to the opening, $r'_o$ to its image. Distances below 5 cm count as 5 cm: the field at a source itself is infinite. The app computes the sines and cosines with a polynomial, accurate to $10^{-11}$ and several times faster on WASM.

```{code-cell} ipython3
def sources(U, f):
    """Returns the flows of the sources at frequencies f, through their cabinet's filters:
    U holds each opening's flows over f, one row per opening; the result one row per source."""
    G = np.array([gain(pl, f) for pl in placements])
    return np.tile(U, (len(placements), 1)) * G[owner]


def open_air(f, U, points, ground):
    """Returns the pressure (Pa rms) at each of points, for sources at `at` of flows U at f."""
    k = 2 * np.pi * f / c
    images = [at, at * [1, -1, 1]] if ground == "rigid" else [at]
    total = 0
    for src in images:
        r = np.maximum(np.linalg.norm(points[:, None, :] - src[None, :, :], axis=-1), 0.05)
        total = total + (np.exp(-1j * k * r) / r) @ U
    return 1j * 2 * np.pi * f * rho / (4 * np.pi) * total
```

### The map

The map is a horizontal plane at the chosen height, divided into cells; each cell gets the pressure at its centre, $x_i = x_0 + (x_1 - x_0)(i + \tfrac12)/n_x$. Its colours are 3 dB bands below a top: the loudest cell more than 1 m from every source, rounded up to a multiple of 3 dB. Closer cells are off the scale. The app holds one top for every frequency and height (`stackScale`): the highest of these tops from 10 Hz to 1 kHz by sixths of an octave, on the ground and at the openings' heights, on cells of 15 cm within 2.5 m of the openings (the whole room in a room).

```{code-cell} ipython3
def cells(lo_hi, n):
    return lo_hi[0] + (lo_hi[1] - lo_hi[0]) * (np.arange(n) + 0.5) / n


def plane_points(plane):
    xs, zs = cells(plane["x"], plane["nx"]), cells(plane["z"], plane["nz"])
    X, Z = np.meshgrid(xs, zs)  # one row per z
    return np.column_stack([X.ravel(), np.full(X.size, plane["height"]), Z.ravel()])


def top_level(spl, points, src):
    far = (np.linalg.norm(points[:, None, :] - src[None, :, :], axis=-1) >= 1).all(axis=1)
    return np.nanmax(spl[far])


plane = app["map"]["plane"]  # the app's grid: 40 × 50 cells of 0.75 m
grid = plane_points(plane)
U63 = sources(flows_map[:, None], [f_map])[:, 0]


def level(p):
    return 20 * np.log10(np.abs(p) / 2e-5)


maps = {g: level(open_air(f_map, U63, grid, g)) for g in ("rigid", "none")}
top = top_level(maps["rigid"], grid, at)
print(f"top of the scale: {top:.1f} dB, drawn as {np.ceil(top / 3) * 3:.0f} dB")
far = np.linalg.norm(grid[:, [0, 2]], axis=1) > 10
excess = np.median(maps["rigid"][far] - maps["none"][far])
print(f"rigid ground over free field, beyond 10 m: {excess:+.1f} dB (median)")
```

The app's cells are coarse while the map is far out; the drawings below use cells of 0.25 m.

```{code-cell} ipython3
:tags: [hide-input]

from matplotlib.colors import BoundaryNorm, ListedColormap

BANDS = ["#b40426", "#ca3c37", "#dd5f4c", "#ed8165", "#f6a384", "#f5c3ac", "#ddddde",
         "#b7cffa", "#96b8ff", "#7b9ef8", "#6282ea", "#4d67d7", "#3b4cc0"]


def draw(ax, spl, plane, top, title):
    """Draws map spl of plane in 3 dB bands below top, the stack at the top firing down."""
    ceiling = np.ceil(top / 3) * 3
    levels = ceiling - 3 * np.arange(len(BANDS), -1, -1)  # lower levels take the last band
    image = ax.imshow(spl.reshape(plane["nz"], plane["nx"]), origin="upper",
                      extent=(*plane["x"], plane["z"][1], plane["z"][0]),
                      cmap=ListedColormap(BANDS[::-1]), norm=BoundaryNorm(levels, len(BANDS)))
    ax.set(title=title, xlabel="X (m)", ylabel="Z (m), towards the audience")
    ax.grid(False)
    return image, levels[::2]


fine = {**plane, "nx": 120, "nz": 150}
fine_grid = plane_points(fine)
fig, axes = plt.subplots(1, 2, figsize=(9, 5), layout="constrained")
for ax, (g, title) in zip(axes, [("rigid", "Rigid ground"), ("none", "Free field")]):
    spl = level(open_air(f_map, U63, fine_grid, g))
    image, ticks = draw(ax, spl, fine, top_level(spl, fine_grid, at), f"{title}, {f_map} Hz, {plane['height']} m high")
    fig.colorbar(image, ax=ax, ticks=ticks, label="dB", shrink=0.8)
plt.show()
```

At 63 Hz the wavelength, 5.4 m, is long against the openings' heights, so far from the stack each image arrives almost in phase with its source: the rigid ground adds close to 6 dB. Nearer the stack, the paths to source and image differ more and the gain is smaller.

The app offers these two grounds. A soft ground (grass, earth), whose reflection depends on frequency and angle, is not modelled.

## Mics

A mic's response is the pressure at one point over the frequency range.

- **SPL:** $20\log_{10}(|p|/p_\text{ref})$.
- **Phase, with the time of flight taken out:** a measurement compensates the delay to the nearest source, $t_f = \min_o |\mathbf r - \mathbf r_o| / c$ (direct paths only), else that delay would swamp the phase: $\varphi = \arg\big(p\,e^{j\omega t_f}\big)$.
- **Group delay:** $-d\varphi/d\omega$, unwrapped and differentiated as in the cabinet notebook.

```{code-cell} ipython3
w = 2 * np.pi * f
U_sweep = sources(flows, f)  # one row per source, one column per frequency


def mic(points, pressure):
    """Returns SPL, phase (°), group delay (ms) and flight time (ms) at each of points,
    from `pressure(i)`, the pressure at f[i] at every point."""
    p = np.array([pressure(i) for i in range(len(f))]).T  # one row per point
    flight = np.linalg.norm(points[:, None, :] - at[None, :, :], axis=-1).min(axis=1) / c
    angle = np.angle(p * np.exp(1j * w * flight[:, None]))
    delay = -np.gradient(np.unwrap(angle, axis=1), w, axis=1) * 1e3
    return 20 * np.log10(np.abs(p) / 2e-5), np.degrees(angle), delay, flight * 1e3


mics = np.array(app["mics"]["at"], float)
outdoors = {g: mic(mics, lambda i, g=g: open_air(f[i], U_sweep[:, i], mics, g)) for g in ("rigid", "none")}
```

```{code-cell} ipython3
:tags: [hide-input]

fig, (lev, gd) = plt.subplots(1, 2, figsize=(9, 3.2), layout="constrained")
for m, (label, colour) in enumerate([("M1, in front", "#1b64be"), ("M4, right", "#2a9d6e"), ("M7, behind", "#c0392b")]):
    lev.semilogx(f, outdoors["rigid"][0][m], color=colour, label=f"{label}, rigid ground")
    lev.semilogx(f, outdoors["none"][0][m], color=colour, ls=":", lw=1)
    gd.semilogx(f, outdoors["rigid"][2][m], color=colour)
lev.set(title="SPL at the mics (dB); dotted: free field", xlabel="Hz", ylim=(40, 95))
gd.set(title="Group delay, time of flight removed (ms)", xlabel="Hz")
lev.legend(fontsize=7)
plt.show()
```

## Coupling: the openings load each other

By default the cabinets are solved together (the debug option **Disable coupling** solves each alone, as above): the pressure in front of each opening is what every opening's flow makes there, and it pushes back on that opening's flow. A neighbour's port, a cabinet's own cone, the ground's image all change the load each opening works against.

**1. Each design reduced to its openings.** Hold radiator $j$'s node at pressure $\pi_j$ in place of its radiation load: the network being linear, the radiators' flows are

$$
\mathbf U = V\,\mathbf b - \mathbf A\,\boldsymbol\pi
$$

with $\mathbf b$ the flows at 1 V with every radiator at ambient pressure, and column $j$ of $\mathbf A$ minus the flows for 1 Pa at radiator $j$. One solve of the network with one right-hand side per radiator, plus the drive's, gives both.

```{code-cell} ipython3
radiators = [j for j, e in enumerate(elements) if e["type"] == "radiator"]


def ports(f):
    """Returns A (one R × R matrix per frequency) and b (one row of R per frequency)."""
    A, b = [], []
    for fr in f:
        M, rhs, k = assemble(elements, fr, 1.0, held=True)
        unit = np.zeros((len(rhs), len(radiators)), complex)
        for i, j in enumerate(radiators):
            unit[k + j, i] = 1  # radiator j's row: its node at 1 Pa
        x = np.linalg.solve(M, np.column_stack([rhs, unit]))[k + np.array(radiators)]
        b.append(x[:, 0])
        A.append(-x[:, 1:])
    return np.array(A), np.array(b)
```

**2. The radiation matrix.** Each opening is a monopole, as above. Opening $l$'s flow gives at opening $k$ the pressure $\frac{j\omega\rho}{4\pi}\frac{e^{-jkr}}{r}$, plus its image's over a rigid ground; distances count as at least 5 cm, and at least the two openings' mean equivalent radius $\sqrt{S/\pi}$. An opening's own load:

- **resistance** $\rho c k^2/4\pi$, a monopole's: what the openings put out is then exactly what their field carries away (drevezak's tests check it on a far sphere);
- **reactance** that of the flanged pistons it stands for, in parallel, sharing its area: its radiator's count times its share, at least 1. Each port here has its own point, so each point is one piston. Two ports drawn at a single point would be two pistons there. Either way the radiator keeps the air mass the Cabinet tab's tunings count. Slots and mouths are [rectangles](cabinet.md#slots-and-mouths-rectangles) there, and here: the vented box's ports are circles.

Two openings of one flat face also load each other through the air between them, and there the face is a flange. Their mutual load keeps the monopoles' resistance, but takes the reactance of two pistons in a common flange, the theory the openings' own reactances come from:

- **The face** of an opening is the nearest face of its cabinet's box. Packed cabinets make one face: the faces of two cabinets count as one when they lie in one plane and touch along an edge, both within 2 cm. A slit that narrow between two cabinets is too stiff for the air to move through at bass frequencies.
- **Each opening is a rectangle** in its face: a slot or a joined mouth its side across the extrusion by the rest along it, anything else a square of its area. The vented box's ports and cones are circles, so squares here.
- **Their mutual reactance** is that of two flanged rectangular pistons $A$ and $B$, $\operatorname{Im} \frac{j\omega\rho}{2\pi S_A S_B} \int_A\!\int_B \frac{e^{-jkR}}{R}$. The integrand splits into $1/R$ and the smooth rest. The $1/R$ part is closed: along each axis the pair's integral is a signed sum of four single segments', so in the plane it is a signed sum of 16 [single rectangles'](cabinet.md#slots-and-mouths-rectangles). The rest goes by Gauss–Legendre over the offsets from $A$ to $B$, weighted by how much the two overlap at each offset: a trapezoid along each axis.
- **Farther apart** than their two diagonals added, the two are points in one flange: $\operatorname{Im} \frac{j\omega\rho}{2\pi} \frac{e^{-jkr}}{r}$. That is within a few percent there, and saves the app the integral.
- **Over a rigid ground**, a face standing on it (its lowest cabinet within 2 cm of it) and its mirror image make one flange: the images of its openings load them as mirrored pistons in that flange, an opening's own image too. A slot at the foot of the face and its image make one slot of twice the height. A face lying on the ground, facing it, already has the ground for flange: there the images add their resistance only. In this example every face stands on the ground.

So a mouth cut into touching pieces keeps the whole mouth's air mass, as packed cabinets cut a joined one ([the cabinet count](packing.md)).

```{code-cell} ipython3
def whole(x, y):
    """Returns ∬∬ 1/R over an x × y rectangle twice, closed."""
    if x == 0 or y == 0:
        return 0.0
    d = np.hypot(x, y)
    return 2 * x * x * y * np.log((d + y) / x) + 2 * x * y * y * np.log((d + x) / y) + 2 / 3 * (x**3 + y**3 - d**3)


t48, w48 = np.polynomial.legendre.leggauss(48)


def pair_integral(a, b, d, k):
    """Returns ∫_A∫_B e^(−jkR)/R over rectangle A (sides a, centred at 0) and B (sides b, at d)."""
    def lengths(i):  # B's low edge from A's, then the four segments' lengths and signs
        lo = d[i] - b[i] / 2 + a[i] / 2
        return [(lo + b[i], 1), (lo, -1), (lo + b[i] - a[i], -1), (lo - a[i], 1)]

    static = sum(sx * sy * whole(abs(x), abs(y)) for x, sx in lengths(0) for y, sy in lengths(1)) / 4

    def offsets(i):  # Gauss–Legendre nodes over the trapezoid's pieces, split at 0, and their weights
        out, weight = [], []
        outer, inner, top = (a[i] + b[i]) / 2, abs(a[i] - b[i]) / 2, min(a[i], b[i])
        knots = [(d[i] - outer, 0.0), (d[i] - inner, top), (d[i] + inner, top), (d[i] + outer, 0.0)]
        for (x0, w0), (x1, w1) in zip(knots, knots[1:]):
            for lo, hi in [(x0, 0.0), (0.0, x1)] if x0 < 0 < x1 else [(x0, x1)]:
                if hi > lo:
                    x = lo + (hi - lo) * (t48 + 1) / 2
                    out.append(x)
                    weight.append((w0 + (w1 - w0) * (x - x0) / (x1 - x0)) * w48 * (hi - lo) / 2)
        return np.concatenate(out), np.concatenate(weight)

    (u, wu), (v, wv) = offsets(0), offsets(1)
    R = np.hypot(u[:, None], v[None, :])
    rest = np.where(R > 0, (np.exp(-1j * k * R) - 1) / np.where(R > 0, R, 1), -1j * k)
    return static + wu @ rest @ wv


def face_reactance(fr, p, q):
    """Returns the reactance (Pa per m³/s) between patches p and q of one face at fr."""
    k, d = 2 * np.pi * fr / c, q["centre"] - p["centre"]
    r = np.hypot(*d)
    if r > np.hypot(*p["size"]) + np.hypot(*q["size"]):
        return fr * rho * np.cos(k * r) / r
    return fr * rho * pair_integral(p["size"], q["size"], d, k).real / np.prod(p["size"]) / np.prod(q["size"])
```

Each opening's face, in the stack's frame: the cabinet's face turned as the cabinet is, then merged with the faces it touches.

```{code-cell} ipython3
def gaps(p):  # from p to each face of the box: left, right, bottom, top, back, front
    return np.abs([p[0], size[0] - p[0], p[1], size[1] - p[1], p[2] + size[2], -p[2]])


def stack_face(pl, p, face):
    """Returns the cabinet's face `face`, through its point p, as placed by pl: axis × 2 + 1 if it faces +."""
    out = np.zeros(3)
    out[face // 2] = 1 if face % 2 else -1
    n = place(pl, size, np.add(p, out)) - place(pl, size, p)
    axis = int(np.argmax(np.abs(n)))
    return 2 * axis + int(n[axis] > 0)


others = {0: [1, 2], 1: [0, 2], 2: [0, 1]}
boxes = [np.sort([place(pl, size, [0, 0, -size[2]]), place(pl, size, size * [1, 1, 0])], axis=0) for pl in placements]
root = list(range(6 * len(placements)))  # faces: cabinet × 6 + stack face


def find(i):
    while root[i] != i:
        i = root[i]
    return i


for i in range(len(root)):
    for j in range(i + 1, len(root)):
        (bi, fi), (bj, fj) = divmod(i, 6), divmod(j, 6)
        if fi != fj:
            continue
        axis, side = fi // 2, fi % 2
        lap = [min(boxes[bi][1][a], boxes[bj][1][a]) - max(boxes[bi][0][a], boxes[bj][0][a]) for a in others[axis]]
        if abs(boxes[bi][side][axis] - boxes[bj][side][axis]) <= 0.02 and min(lap) >= -0.02 and max(lap) > 0.02:
            root[find(i)] = find(j)

lowest = {}
for i in range(len(root)):
    lowest[find(i)] = min(lowest.get(find(i), np.inf), boxes[i // 6][0][1])


def footing(r, F):
    """Returns how face F, merged as r, meets the ground: None if clear, "lying", or which patch coordinate is the height."""
    if lowest[r] > 0.02 or F == 3:
        return None
    return "lying" if F == 2 else (0 if F < 2 else 1)


patches = []
for n, pl in enumerate(placements):
    for o in openings:
        F = stack_face(pl, o["at"], int(np.argmin(gaps(o["at"]))))
        side = np.sqrt(elements[radiator_of[o["name"]]]["area"] * share[o["name"]])
        r = find(6 * n + F)
        patches.append({"face": r, "centre": place(pl, size, o["at"])[others[F // 2]], "size": [side, side], "footing": footing(r, F)})
face_pairs = [(i, j) for i in range(len(patches)) for j in range(i + 1, len(patches)) if patches[i]["face"] == patches[j]["face"]]
for (n, o), p in zip([(n, o) for n in range(len(placements)) for o in openings], patches):
    print(f"{'ABCD'[n]} {o['name']:<5} face {p['face']:>2}, height at coordinate {p['footing']}")
```

A radiator with several openings (the two ports) splits its flow by their shares, and takes their pressures' average, weighted the same: $Z_{IJ} = \sum_{k \in I} \sum_{l \in J} s_k s_l\, z_{kl}$. The matrix is symmetric (reciprocity).

```{code-cell} ipython3
op_radiator = [radiators.index(radiator_of[o["name"]]) for o in openings]  # per opening of a cabinet
radiator_all = np.array([k * len(radiators) + r for k in range(len(placements)) for r in op_radiator])
share_all = np.array([share[o["name"]] for o in openings] * len(placements))
area_all = np.array([elements[radiator_of[o["name"]]]["area"] * share[o["name"]] for o in openings] * len(placements))
pistons_all = np.array([max(elements[radiator_of[o["name"]]]["count"] * share[o["name"]], 1) for o in openings] * len(placements))
into = np.zeros((len(at), len(radiators) * len(placements)))
into[np.arange(len(at)), radiator_all] = share_all  # opening → its radiator, by its share


def radiation(fr, ground):
    """Returns the radiation matrix Z of every radiator of every placed cabinet at fr."""
    k, jwr = 2 * np.pi * fr / c, 1j * 2 * np.pi * fr * rho / (4 * np.pi)
    a = np.sqrt(area_all / np.pi)
    floor = np.maximum(0.05, (a[:, None] + a[None, :]) / 2)

    def g(src):
        r = np.maximum(np.linalg.norm(at[:, None, :] - src[None, :, :], axis=-1), floor)
        return jwr * np.exp(-1j * k * r) / r

    z = g(at)
    np.fill_diagonal(z, rho * c * k**2 / (4 * np.pi) + 1j * radiator(area_all, pistons_all, k).imag)
    for i, j in face_pairs:
        z[i, j] = z[j, i] = z[i, j].real + 1j * face_reactance(fr, patches[i], patches[j])
    if ground == "rigid":
        image = g(at * [1, -1, 1])
        for i, j in [(i, i) for i in range(len(patches))] + face_pairs:
            up = patches[i]["footing"]
            if up == "lying":
                image[i, j] = image[j, i] = image[i, j].real
            elif up is not None:
                mirrored = dict(patches[j], centre=patches[j]["centre"] * np.where(np.arange(2) == up, -1, 1))
                image[i, j] = image[j, i] = image[i, j].real + 1j * face_reactance(fr, patches[i], mirrored)
        z = z + image
    return into.T @ z @ into
```

**3. Solved together.** With $\boldsymbol\pi = \mathbf Z\,\mathbf U$, the flows of all the radiators solve, at each frequency,

$$
(\mathbf I + \mathbf A\,\mathbf Z)\,\mathbf U = \mathbf V \odot \mathbf b
$$

$\mathbf A$ block-diagonal, one block per cabinet. The filters now scale each cabinet's drive $V$, not its flows: the cabinets are no longer independent. A muted cabinet gets no drive, but its openings still move with the others' pressure, and radiate.

```{code-cell} ipython3
def coupled(f, Z):
    """Returns each opening's flow (one row per source, one column per frequency), solved
    together, Z(fr) giving the radiation matrix at fr."""
    A, b = ports(f)
    V = app["voltage"] * np.array([gain(pl, f) for pl in placements])
    n = len(radiators) * len(placements)
    U = np.zeros((n, len(f)), complex)
    for i, fr in enumerate(f):
        blocks = np.kron(np.eye(len(placements)), A[i])
        U[:, i] = np.linalg.solve(np.eye(n) + blocks @ Z(fr), (V[:, i, None] * b[i]).ravel())
    return U[radiator_all] * share_all[:, None]


coupled_mics = {
    g: mic(mics, lambda i, U=coupled(f, lambda fr: radiation(fr, g)), g=g: open_air(f[i], U[:, i], mics, g))
    for g in ("rigid", "none")
}
coupled_map = level(open_air(f_map, coupled([f_map], lambda fr: radiation(fr, "rigid"))[:, 0], grid, "rigid"))
```

```{code-cell} ipython3
:tags: [hide-input]

fig, ax = plt.subplots(layout="constrained")
for m, (label, colour) in enumerate([("M1, in front", "#1b64be"), ("M4, right", "#2a9d6e"), ("M7, behind", "#c0392b")]):
    ax.semilogx(f, coupled_mics["rigid"][0][m] - outdoors["rigid"][0][m], color=colour, label=label)
ax.set(title="Coupled minus decoupled, rigid ground (dB)", xlabel="Hz")
ax.legend(fontsize=7)
plt.show()
```

```{code-cell} ipython3
:tags: [remove-cell]

# the largest change at the three mics, which the text below quotes
change = {g: np.abs(np.asarray(coupled_mics[g][0]) - np.asarray(outdoors[g][0])).max() for g in ("rigid", "none")}
assert (f"{change['rigid']:.1f}", f"{change['none']:.1f}") == ("0.8", "0.5"), change
```

Here the four vented boxes change by at most 0.8 dB, and by 0.5 dB in free field: on the ground, the openings' images add the rest. Bandpasses, horns and slot-loaded designs change more; [Coupling](../stack/map.md#coupling) gives each kind's change. Neither model takes the cabinets' faces as baffles for the sound they send out: decoupled, each opening gets a half-space load at any height; coupled, a raised opening's resistance is a monopole's, plus its image's and its neighbours'. Coupled, a face is a flange only for the air mass between its openings.

### Drive one cabinet and listen to all four

Try a measurement at 63 Hz. Disconnect the signal to B, C and D while holding their terminal voltages at zero. This models ideal voltage amplifiers on mute. Unplugging a driver would leave its coil open and change the electrical damping.

For two identical single-opening boxes, call the internal admittance $a$, self load $z$ and mutual load $m$. The second box gets zero drive, so its equation reads

$$
(1+az)U_2=-amU_1.
$$

Even with zero input voltage, the second diaphragm moves. In phase the two boxes each see $z+m$ and in opposite phase they see $z-m$. This is why a delay between the drives can change the load on each driver.

For the four vented boxes we can measure the effect numerically. Solve with **one column per independent drive**. Column A is the response of every radiator to 1 V on A alone. A later choice of complex voltages just weights and sums the columns, as long as frequency, geometry, environment and cabinet parameters stay fixed.

```{code-cell} ipython3
def drive_columns(fr, ground):
    """Return opening flows per volt at fr Hz, one column per cabinet, for the chosen ground."""
    admittance, free = ports([fr])
    identity = np.eye(len(placements))
    blocks = np.kron(identity, admittance[0])
    rhs = np.kron(identity, free[0, :, None])
    system = np.eye(len(blocks)) + blocks @ radiation(fr, ground)
    response = np.linalg.solve(system, rhs)
    return response[radiator_all] * share_all[:, None]

rigid = drive_columns(f_map, "rigid")
volts = app["voltage"] * np.array([gain(pl, np.array([f_map]))[0] for pl in placements])
direct = coupled([f_map], lambda fr: radiation(fr, "rigid"))[:, 0]
np.testing.assert_allclose(rigid @ volts, direct, atol=1e-14)
for i, name in enumerate("ABCD"):
    peak = np.max(abs(rigid[owner == i, 0]))
    print(f"{name}, largest opening flow with A alone driven: {peak*1000:.5f} L/s")
```

### Does the ground always add 6 dB?

Hold the flows fixed first. At a mic on the ground the direct and image distances are equal for **every** opening. The pressure doubles, even for an elevated stack. At ear height the two paths generally differ. Now let the ground change the flows too.

```{code-cell} ipython3
probe = mics[:1].copy()
probe[:, 1] = 0
free_flow = drive_columns(f_map, "none")[:, 0]
p_free = open_air(f_map, free_flow, probe, "none")[0]
p_image = open_air(f_map, free_flow, probe, "rigid")[0]
p_loaded = open_air(f_map, rigid[:, 0], probe, "rigid")[0]
np.testing.assert_allclose(p_image, 2*p_free)
print(f"Image at fixed flow: {20*np.log10(abs(p_image/p_free)):+.3f} dB")
print(f"Additional change from loading: {20*np.log10(abs(p_loaded/p_image)):+.3f} dB")
```

This separates two places to check when changing the boundary model. The propagation function takes sound to the listener. The radiation matrix takes it back to every opening. Changing only the first gives the middle measurement.

## In a room

A closed rectangular room (a shoebox): walls at $x_0, x_1$, $z_0, z_1$, floor at 0, ceiling at $H$; size $L_x, L_y, L_z$, volume $V$. It may be turned by $\theta$ about the vertical axis through the stack's origin: a point $(X, Z)$ of the stack is at $(X\cos\theta + Z\sin\theta,\ Z\cos\theta - X\sin\theta)$ in the room's frame.

### Modes

With rigid walls the room's modes are

$$
\psi_{lmn}(\mathbf r) = \cos k_l(x - x_0)\,\cos k_m y\,\cos k_n(z - z_0), \qquad
k_l = \frac{l\pi}{L_x},\ k_m = \frac{m\pi}{L_y},\ k_n = \frac{n\pi}{L_z}
$$

and the pressure of sources $U_o$ at $\mathbf r_o$ is their sum:

$$
p(\mathbf r) = j\omega\rho \sum_{lmn} \frac{\psi_{lmn}(\mathbf r) \sum_o U_o\,\psi_{lmn}(\mathbf r_o)}{V \Lambda_{lmn}\,\big(k_{lmn}^2 - k^2 + jk\,g_{lmn}\big)}
$$

$k_{lmn}^2 = k_l^2 + k_m^2 + k_n^2$, and $\Lambda_{lmn}$ is the mean of $\psi^2$ over the room: $1/\Lambda = \varepsilon_l\varepsilon_m\varepsilon_n$, with $\varepsilon = 1$ for a zero index and 2 otherwise. Without damping ($g = 0$), it is the room's exact Green's function: it equals the sum over all image sources.

### Find a missing resonance

Why cosines? At a rigid wall the normal air velocity vanishes. The [momentum equation](paths.md#follow-a-wave-down-a-tube) then gives zero normal pressure gradient. In one dimension $a\cos(k_x x)+b\sin(k_x x)$ satisfies that condition at zero only if $b=0$ for $k_x>0$. At the opposite wall we need $\sin(k_x L_x)=0$. This gives the integer indices above, including the spatially constant solution at index zero.

Take a 6 m axis. The first axial mode fits half a wavelength between the walls. Its frequency is $c/(2L_x)$ and its pressure changes sign at the centre. The source and receiver each contribute one factor of the mode shape. Either can make the resonance disappear.

```{code-cell} ipython3
def axial(x_source, x_mic, length=6):
    """Return the first axial mode's source and receiver product for positions in metres."""
    return np.cos(np.pi*x_source/length) * np.cos(np.pi*x_mic/length)

x_axis = np.linspace(0, 6, 301)
fig, ax = plt.subplots(layout="constrained")
for xs in [0, 1.5, 3]:
    ax.plot(x_axis, axial(xs, x_axis), label=f"Source at {xs:g} m")
ax.set(xlabel="Mic position (m)", ylabel="Signed mode weight", title=f"First axial mode, {c/12:.1f} Hz")
ax.legend()
plt.show()
np.testing.assert_allclose(axial(3, x_axis), 0, atol=1e-15)
np.testing.assert_allclose(axial(0, 1), -axial(0, 5))
```

Move the mic from 1 to 5 m. This mode alone keeps its magnitude and flips phase. A measured SPL trace can still change because the other modes add with different phases. A centre mic suppresses every odd axial index along this axis. Try the second mode by doubling both cosine arguments and predict the two new nodes before plotting.

### Absorption

Each wall's absorption coefficient $\alpha$ makes it a small real admittance $\beta = \alpha/8$ (random incidence). By Morse's first-order perturbation, each mode then gets the damping

$$
g_{lmn} = \sum_{\text{axes}} \varepsilon_i\,\frac{\beta_\text{low} + \beta_\text{high}}{L_i}
$$

$\beta_\text{low}$ and $\beta_\text{high}$ being the admittances of the axis's two walls. An oblique mode then decays as Sabine's formula says; axial and tangential ones, which miss some walls, more slowly. This holds for fairly hard walls ($\alpha$ up to about 0.3); $\alpha$ does not depend on frequency.

The panel's figures follow from the absorption, $A = \sum_i S_i\alpha_i$ the absorption area:

$$
T = \frac{24 \ln 10\, V}{c\,A}, \qquad f_S = 2000\sqrt{\frac{T}{V}}
$$

$T$ is Sabine's reverberation time; $f_S$, Schroeder's frequency, divides the low range where single modes dominate from the range where they overlap.

### Convergence

The sum converges slowly near a source, where the field is infinite. Each mode is weighted by $e^{-k_{lmn}^2 s^2/2}$: that spreads every source into a Gaussian of width $s$. Away from it, such a source gives the point source's field times $e^{-k^2s^2/2}$, which is divided back out. The result is exact from about $3s$ off a source; closer, it is finite.

- **Maps:** $s = 0.25$ m.
- **Mics:** a third of the distance from the mics to the nearest source, between 0.25 and 1.5 m.
- In both, $s \le 2.5/k$, and the sum keeps the modes with $k_{lmn}^2 \le k^2 + 18.4/s^2$, where the weight has fallen below $10^{-4}$ of the correction.

```{code-cell} ipython3
room = app["room"]["box"]
x0, z0 = room["x"][0], room["z"][0]
L = np.array([room["x"][1] - x0, room["height"], room["z"][1] - z0])
V = L.prod()
ab = room["absorption"]
alpha = [(ab["left"], ab["right"]), (ab["floor"], ab["ceiling"]), (ab["front"], ab["back"])]
th = np.radians(room["rotation"])


def local(p):
    """Returns stack-frame points p in the room's frame, its low corner at the origin."""
    X, Y, Z = np.asarray(p, float).T
    return np.column_stack([np.cos(th) * X + np.sin(th) * Z - x0, Y, np.cos(th) * Z - np.sin(th) * X - z0])


def axis(Li, lo, hi, cut2, s):
    """Returns the modes of one axis of length Li, its walls absorbing lo and hi: wavenumbers,
    Gaussian weights, damping ε·β/L, and ε."""
    i = np.arange(int(np.sqrt(cut2) * Li / np.pi) + 1)
    ki, eps = i * np.pi / Li, np.where(i == 0, 1.0, 2.0)
    return ki, np.exp(-(ki**2) * s**2 / 2), eps * (lo + hi) / 8 / Li, eps


def weights(f, s):
    """Returns W = e^(−k²s²/2)·ε_l·ε_m·ε_n / (V·(k_lmn² − k² + jk·g_lmn)) for every mode (l, m, n)
    at f with sources of width s, zero past the cut, and each axis's wavenumbers."""
    k = 2 * np.pi * f / c
    cut2 = k**2 + 18.4 / s**2
    (kx, wx, gx, ex), (ky, wy, gy, ey), (kz, wz, gz, ez) = (
        axis(Li, lo, hi, cut2, s) for Li, (lo, hi) in zip(L, alpha)
    )
    l, m, n = np.ix_(range(len(kx)), range(len(ky)), range(len(kz)))  # broadcast over the modes
    K2 = kx[l] ** 2 + ky[m] ** 2 + kz[n] ** 2
    g = gx[l] + gy[m] + gz[n]
    W = wx[l] * wy[m] * wz[n] * ex[l] * ey[m] * ez[n] / (V * (K2 - k**2 + 1j * k * g))
    W[K2 > cut2] = 0
    return W, (kx, ky, kz)


def drive(U, ks):
    """Returns Σ_o U_o·ψ_lmn(r_o), the sources being at `at`."""
    src = local(at)
    sx, sy, sz = (np.cos(np.outer(ki, src[:, a])) for a, ki in enumerate(ks))
    return np.einsum("o,lo,mo,no->lmn", U, sx, sy, sz)


def strength(f, s):
    k = 2 * np.pi * f / c
    return 1j * 2 * np.pi * f * rho * np.exp(k**2 * s**2 / 2)


def in_room(f, U, points, s):
    """Returns the pressure (Pa rms) at room-frame points, the sources at `at` of flows U."""
    W, ks = weights(f, s)
    px, py, pz = (np.cos(np.outer(ki, points[:, a])) for a, ki in enumerate(ks))
    total = np.einsum("lmn,li,mi,ni->i", W * drive(U, ks), px, py, pz, optimize=True)
    return strength(f, s) * total


def in_room_plane(f, U, y, xs, zs, s):
    """Returns the pressure on the plane at height y over room-frame xs × zs, one row per z.
    The modes separate: the sum runs over the heights first, then along z, then across."""
    W, (kx, ky, kz) = weights(f, s)
    B = np.einsum("lmn,m->ln", W * drive(U, (kx, ky, kz)), np.cos(ky * y))
    return strength(f, s) * (np.cos(np.outer(xs, kx)) @ B @ np.cos(np.outer(kz, zs))).T


A = sum(V / Li * (lo + hi) for Li, (lo, hi) in zip(L, alpha))
T = 24 * np.log(10) * V / (c * A)
fS = 2000 * np.sqrt(T / V)
print(f"V = {V:.0f} m³, T = {T:.2f} s, Schroeder frequency {fS:.1f} Hz")
```

The room's map, its grid in the room's own frame, then the mics:

```{code-cell} ipython3
room_plane = app["room"]["map"]["plane"]  # 32 × 40 cells of 0.5 m
s_map = min(0.25, 2.5 / (2 * np.pi * f_map / c))
xs, zs = cells(room_plane["x"], room_plane["nx"]) - x0, cells(room_plane["z"], room_plane["nz"]) - z0
room_map = level(in_room_plane(f_map, U63, room_plane["height"], xs, zs, s_map)).ravel()
room_grid = plane_points(room_plane) - [x0, 0, z0]
room_top = top_level(room_map, room_grid, local(at))

room_mics = np.array(app["room"]["mics"]["at"], float)
here = local(room_mics)
near = max(np.linalg.norm(here[:, None, :] - local(at)[None, :, :], axis=-1).min(), 0.05)


def width(f):
    return min(np.clip(near / 3, 0.25, 1.5), 2.5 / (2 * np.pi * f / c))


indoors = mic(room_mics, lambda i: in_room(f[i], U_sweep[:, i], here, width(f[i])))
```

```{code-cell} ipython3
:tags: [hide-input]

fine_room = {**room_plane, "x": [0, L[0]], "z": [0, L[2]], "nx": 64, "nz": 80}
fx, fz = cells(fine_room["x"], 64), cells(fine_room["z"], 80)
spl = level(in_room_plane(f_map, U63, room_plane["height"], fx, fz, s_map)).ravel()
fig = plt.figure(figsize=(9.5, 4.6), layout="constrained")
left, right = fig.subfigures(1, 2, width_ratios=[1, 1.3])
ax = left.subplots()
image, ticks = draw(ax, spl, fine_room, room_top, f"In the room, {f_map} Hz\n(room frame, turned {room['rotation']}°)")
left.colorbar(image, ax=ax, ticks=ticks, label="dB", shrink=0.8)
for (X, Y, Z), name in zip(here, ["M1", "M2"]):
    ax.plot(X, Z, "k^", ms=5)
    ax.annotate(name, (X, Z), textcoords="offset points", xytext=(4, 4), fontsize=8)
lev = right.subplots()
lev.semilogx(f, indoors[0][0], label="M1 in the room")
lev.semilogx(f, outdoors["rigid"][0][0], color="gray", lw=1, label="M1 outdoors, rigid ground")
lev.axvline(fS, color="#c0392b", ls="--", lw=1)
lev.annotate("Schroeder", (fS, 96), xytext=(3, 0), textcoords="offset points", color="#c0392b", fontsize=8)
lev.set(title="SPL at M1 (dB)", xlabel="Hz", ylim=(50, 100))
lev.legend(fontsize=7, loc="lower left")
plt.show()
```

In the room the response swings by 10 dB and more from one frequency to the next: below the Schroeder frequency, single modes; above it, many overlapping ones. Outdoors it is smooth.

### Coupling in a room

The radiation matrix becomes the open air's over a rigid floor (above), plus what the room adds: its Green's function less the direct sound and the floor's image. That difference is finite even at an opening itself, but its modal sum converges no faster than the whole. Ewald's split solves it. With $\eta = 1/(s\sqrt2)$ and $b = ks/\sqrt2$, the free field splits into

$$
\frac{e^{-jkr}}{4\pi r} = g_\text{long}(r) + g_\text{short}(r), \qquad
g_\text{short}(r) = \frac{\operatorname{Re}\big[e^{-jkr}\,\operatorname{erfc}(\eta r - jb)\big]}{4\pi r}
$$

- $g_\text{long}$ is the field of a Gaussian source of width $s$, finite at $r = 0$: $\big[\tfrac{2\eta}{\sqrt\pi}e^{b^2} - jk\,\operatorname{erfc}(jb)\big]/4\pi$. The modal sum, weighted as for the maps, gives it for every image of a source at once.
- $g_\text{short}$ falls like $e^{-r^2/2s^2}$: past $5s$ it is taken as zero. Only the images that near need it.

So, between openings $k$ and $l$, with every image $i$ of $l$ in the room's rigid walls at distance $r_i$ from $k$:

$$
\frac{z^\text{room}_{kl}}{j\omega\rho} = e^{k^2s^2/2}\sum_{lmn} W_{lmn}\,\psi_{lmn}(\mathbf r_k)\,\psi_{lmn}(\mathbf r_l)
- g_\text{long}(r_\text{direct}) - g_\text{long}(r_\text{floor})
+ \sum_{i \ne \text{direct, floor}} g_\text{short}(r_i)
$$

with $s$ = 1 m, at most $2.5/k$. Near images are those of rigid walls: lightly damped walls barely change them.

```{code-cell} ipython3
from scipy.special import erfc


def split(k, s):
    """Returns g_long and g_short for wavenumber k and sources of width s."""
    eta, b, reach = 1 / (s * np.sqrt(2)), k * s / np.sqrt(2), 5 * s

    def short(r):
        r = np.asarray(r, float)
        exact = np.real(np.exp(-1j * k * r) * erfc(eta * r - 1j * b)) / (4 * np.pi * np.maximum(r, 1e-300))
        return np.where(r > reach, 0, exact)

    def long(r):
        r = np.asarray(r, float)
        at_zero = (2 * eta / np.sqrt(np.pi) * np.exp(b**2) - 1j * k * erfc(1j * b)) / (4 * np.pi)
        g = np.exp(-1j * k * r) / (4 * np.pi * np.maximum(r, 1e-300))
        return np.where(r * eta < 1e-6, at_zero, g - short(r))

    return long, short


def images(src, pt, reach):
    """Returns the distances from room-frame point pt to the images of src in the room's rigid
    walls within reach, but src itself and its mirror image in the floor."""
    M = [int(reach / (2 * Li)) + 1 for Li in L]
    axes = [np.concatenate([u + 2 * np.arange(-m, m + 1) * Li, -u + 2 * np.arange(-m, m + 1) * Li]) - x
            for u, x, Li, m in zip(src, pt, L, M)]
    d = np.sqrt(sum(a**2 for a in np.meshgrid(*axes, indexing="ij")))
    d[M[0], M[1], M[2]] = d[M[0], 3 * M[1] + 1, M[2]] = np.inf  # src, and its mirror in the floor (index m on y's mirrored half)
    return d[d <= reach]


here_open = local(at)  # the openings in the room's frame
near_images = [[images(here_open[l], here_open[k], 5.0) for l in range(len(at))] for k in range(len(at))]
assert min((r.min() for row in near_images for r in row if r.size), default=1) > 0.05  # no opening against a wall


def reflections(fr):
    """Returns what the room adds to the open air over a rigid floor, between every two openings at fr."""
    k = 2 * np.pi * fr / c
    s = min(1.0, 2.5 / k)
    long, short = split(k, s)
    W, ks = weights(fr, s)
    psi = np.einsum("lo,mo,no->lmno", *(np.cos(np.outer(ki, here_open[:, a])) for a, ki in enumerate(ks)))
    psi = psi.reshape(-1, len(at))
    z = np.exp(k**2 * s**2 / 2) * psi.T @ (W.reshape(-1, 1) * psi)
    floor = here_open * [1, -1, 1]
    z -= long(np.linalg.norm(here_open[:, None] - here_open[None], axis=-1))
    z -= long(np.linalg.norm(here_open[:, None] - floor[None], axis=-1))
    z += [[short(r[r <= 5 * s]).sum() for r in row] for row in near_images]
    return 1j * 2 * np.pi * fr * rho * z


def room_radiation(fr):
    return radiation(fr, "rigid") + into.T @ reflections(fr) @ into


U_room = coupled(f, room_radiation)
indoors_coupled = mic(room_mics, lambda i: in_room(f[i], U_room[:, i], here, width(f[i])))
U63_room = coupled([f_map], room_radiation)[:, 0]
room_map_coupled = level(in_room_plane(f_map, U63_room, room_plane["height"], xs, zs, s_map)).ravel()
```

```{code-cell} ipython3
:tags: [hide-input]

fig, ax = plt.subplots(layout="constrained")
for m, label in enumerate(["M1", "M2"]):
    ax.semilogx(f, indoors_coupled[0][m] - indoors[0][m], label=label)
ax.axvline(fS, color="#c0392b", ls="--", lw=1)
ax.set(title="In the room: coupled minus decoupled (dB)", xlabel="Hz")
ax.legend(fontsize=7)
plt.show()
```

```{code-cell} ipython3
:tags: [remove-cell]

# the largest change at the two mics, which the text below quotes
room_change = np.abs(np.asarray(indoors_coupled[0]) - np.asarray(indoors[0])).max()
assert f"{room_change:.1f}" == "1.8", room_change
```

In this room the four boxes change by up to 1.8 dB at the mics, against 0.8 dB outdoors: the walls and the ceiling load the openings, as the ground does.

## Check against the app

The same numbers, from the app's own calls (`stackField` for the maps, `stackResponse` for the mics, `roomAcoustics` for the room's figures). The app returns the maps in single precision; the other numbers are stored to 12 significant digits. Coupled, the two agree to about 10⁻⁶ dB rather than 10⁻¹⁰: the app integrates the smooth part of each pair of openings with a few Gauss–Legendre points, this notebook with 48.

```{code-cell} ipython3
def check(name, mine, theirs, tolerance, wrap=False):
    gap = np.abs(np.asarray(mine, float) - np.asarray(theirs, float))
    if wrap:  # 179.9999° and −179.9999° are 0.0002° apart
        gap = np.abs((gap + 180) % 360 - 180)
    assert gap.max() <= tolerance, (name, gap.max())
    print(f"{name:<44} {gap.max():.1e}")


check("source positions (m)", at, [s["at"] for s in app["map"]["sources"]], 1e-9)
check("map, rigid ground (dB)", maps["rigid"], app["map"]["spl"], 1e-4)
check("top of the map (dB)", top, app["map"]["top"], 1e-4)
for g in ("rigid", "none"):
    for m, theirs in enumerate(app["mics"][g]["points"]):
        spl, phase, delay, flight = (x[m] for x in outdoors[g])
        check(f"M{3 * m + 1} {g}: SPL (dB)", spl, theirs["spl"], 1e-8)
        check(f"M{3 * m + 1} {g}: phase (°)", phase, theirs["phase"], 1e-6, wrap=True)
        check(f"M{3 * m + 1} {g}: group delay (ms)", delay, theirs["groupDelay"], 1e-6)
        check(f"M{3 * m + 1} {g}: time of flight (ms)", flight, theirs["flight"], 1e-9)
for g in ("rigid", "none"):
    for m, theirs in enumerate(app["coupled"][g]["points"]):
        spl, phase, delay, flight = (x[m] for x in coupled_mics[g])
        check(f"coupled M{3 * m + 1} {g}: SPL (dB)", spl, theirs["spl"], 5e-6)
        check(f"coupled M{3 * m + 1} {g}: phase (°)", phase, theirs["phase"], 5e-5, wrap=True)
        check(f"coupled M{3 * m + 1} {g}: group delay (ms)", delay, theirs["groupDelay"], 5e-5)
check("coupled map, rigid ground (dB)", coupled_map, app["coupled"]["map"]["spl"], 1e-4)
acoustics = app["room"]["acoustics"]
check("room: volume (m³), T (s), Schroeder (Hz)", [V, T, fS],
      [acoustics["volume"], acoustics["reverberation"], acoustics["schroeder"]], 1e-8)
check("room: map (dB)", room_map, app["room"]["map"]["spl"], 1e-4)
check("room: top of the map (dB)", room_top, app["room"]["map"]["top"], 1e-4)
for m, theirs in enumerate(app["room"]["mics"]["points"]):
    spl, phase, delay, flight = (x[m] for x in indoors)
    check(f"room M{m + 1}: SPL (dB)", spl, theirs["spl"], 1e-7)
    check(f"room M{m + 1}: phase (°)", phase, theirs["phase"], 1e-5, wrap=True)
    check(f"room M{m + 1}: group delay (ms)", delay, theirs["groupDelay"], 1e-5)
check("room, coupled: map (dB)", room_map_coupled, app["room"]["coupled"]["map"]["spl"], 1e-4)
for m, theirs in enumerate(app["room"]["coupled"]["mics"]["points"]):
    spl, phase, delay, flight = (x[m] for x in indoors_coupled)
    check(f"room, coupled M{m + 1}: SPL (dB)", spl, theirs["spl"], 5e-6)
    check(f"room, coupled M{m + 1}: phase (°)", phase, theirs["phase"], 5e-5, wrap=True)
    check(f"room, coupled M{m + 1}: group delay (ms)", delay, theirs["groupDelay"], 5e-5)
```
