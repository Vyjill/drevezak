---
file_format: mystnb
kernelspec:
  name: python3
  display_name: Python 3
---

# The stack simulation

For anyone who wants to check, reproduce or extend what the Stack tab's map and mics show. This notebook places four cabinets, filters them, and sums their openings as sources, outdoors and then in a room, with NumPy and SciPy only. The last section compares every number with the app's.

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


def solve(elements, f, eg):
    """Returns the element flows: one row per frequency, one column per element."""
    keys = ("node", "a", "b", "front", "rear")
    nodes = [n for n in dict.fromkeys(e[k] for e in elements for k in keys if k in e) if n != "ground"]
    row = {n: i for i, n in enumerate(nodes)}
    n = len(nodes) + len(elements)
    x = np.zeros((len(f), n), complex)
    for i, fr in enumerate(f):
        M, rhs = np.zeros((n, n), complex), np.zeros(n, complex)

        def add(r, col, value):
            if r is not None and col is not None:
                M[r, col] += value

        for j, e in enumerate(elements):
            u = len(nodes) + j
            kind, a, b, value = law(e, 2 * np.pi * fr, eg)
            pa, pb = row.get(a), row.get(b)
            if kind == "z":
                add(pa, u, 1), add(pb, u, -1), add(u, pa, 1), add(u, pb, -1), add(u, u, -value)
            elif kind == "t":
                (A, B), (C, D) = value
                add(pa, pb, C), add(pa, u, D), add(pb, u, -1), add(u, pa, 1), add(u, pb, -A), add(u, u, -B)
            else:
                add(pa, u, -1), add(pb, u, 1), add(u, pa, 1), add(u, pb, -1), add(u, u, value[1])
                rhs[u] = value[0]
        x[i] = np.linalg.solve(M, rhs)
    return x[:, len(nodes):]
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

A **rigid ground**, the plane $Y = 0$, reflects every source without loss: each source gets its mirror image at $(X, -Y, Z)$. A source on the ground and its image coincide, doubling the pressure: the half-space pressure of the Cabinet tab's charts. **Free field** leaves the images out.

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

The map is a horizontal plane at the chosen height, divided into cells; each cell gets the pressure at its centre, $x_i = x_0 + (x_1 - x_0)(i + \tfrac12)/n_x$. Its colours are 3 dB bands below a top: the loudest cell more than 1 m from every source, rounded up to a multiple of 3 dB. Closer cells are off the scale.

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

## Check against the app

The same numbers, from the app's own calls (`stackField` for the maps, `stackResponse` for the mics, `roomAcoustics` for the room's figures). The app returns the maps in single precision; the other numbers are stored to 12 significant digits.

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
```
