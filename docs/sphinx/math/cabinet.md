---
file_format: mystnb
kernelspec:
  name: python3
  display_name: Python 3
---

# The cabinet simulation

For anyone who wants to check, reproduce or extend what the Cabinet tab computes. This notebook builds the default **Vented** box from its parameters, solves it, and derives each of the eight charts, with NumPy and SciPy only. The last section compares every number with the app's.

The example: 150 L net, tuned to 32 Hz by two Ø120 mm round ports, one RCF LF18G401, 2.83 V, one cabinet, 10 to 500 Hz.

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

## Conventions

- **Steady state, one frequency at a time.** Every quantity is a complex rms phasor $X$: the signal is $x(t) = \operatorname{Re}\big(\sqrt2\,X e^{j\omega t}\big)$.
- **Acoustic variables:** pressure $p$ (Pa) and volume velocity $U$ (m³/s). An acoustic impedance is $Z = p/U$ (Pa·s/m³).
- **SI everywhere**; only the charts convert (dB, °, ms, mm).
- **Air:** $\rho = 1.205$ kg/m³, $c = 343$ m/s; wavenumber $k = \omega/c$.

```{code-cell} ipython3
import json

import matplotlib.pyplot as plt
import numpy as np
from scipy.special import j0, j1, struve, y0, y1

rho, c = 1.205, 343.0
app = json.load(open("../_generated/math/cabinet.json", encoding="utf-8"))
project = app["project"]
r = project["frequencies"]  # 72 points per octave
f = np.logspace(np.log10(r["min"]), np.log10(r["max"]), r["points"])
w = 2 * np.pi * f
k = w / c
eg = project["drive"]["level"]  # V rms at the terminals
print(f"{len(f)} frequencies, {f[0]:g} to {f[-1]:g} Hz, {eg} V")
```

## The driver

### From the datasheet

The datasheet gives Thiele–Small parameters. The model needs the moving mass, the suspension's compliance and loss, and the force factor:

$$
C_{ms} = \frac{V_{as}}{\rho c^2 S_d^2}, \qquad
M_{ms} = \frac{1}{(2\pi f_s)^2 C_{ms}}, \qquad
R_{ms} = \frac{2\pi f_s M_{ms}}{Q_{ms}}, \qquad
Bl = \sqrt{\frac{2\pi f_s M_{ms} R_e}{Q_{es}}}
$$

They invert the definitions: $f_s = 1/(2\pi\sqrt{M_{ms}C_{ms}})$, $Q_{ms} = \omega_s M_{ms}/R_{ms}$, $Q_{es} = \omega_s M_{ms} R_e/(Bl)^2$, and $V_{as}$ is the volume of air as stiff as the suspension.

```{code-cell} ipython3
ts = project["driver"]  # as the app stores it: Le in mH, Vas in L, Sd in cm², Xmax in mm
fs, Re, Le = ts["Fs"], ts["Re"], ts["Le"] * 1e-3
Qes, Qms, Vas, Sd = ts["Qes"], ts["Qms"], ts["Vas"] * 1e-3, ts["Sd"] * 1e-4
Xmax, Pe = ts["Xmax"] * 1e-3, ts["Pe"]

ws = 2 * np.pi * fs
Cms = Vas / (rho * c**2 * Sd**2)
Mms = 1 / (ws**2 * Cms)
Rms = ws * Mms / Qms
Bl = np.sqrt(ws * Mms * Re / Qes)
print(f"Mms = {Mms * 1e3:.1f} g, Cms = {Cms * 1e3:.4f} mm/N, "
      f"Rms = {Rms:.2f} N·s/m, Bl = {Bl:.2f} T·m")
```

### The driver as a pressure source

Two equations hold the driver: the voice coil's, then the cone's. $v$ is the cone's velocity, $U = S_d v$ the flow it pushes into the front, $p_f$ and $p_r$ the pressures on its front and rear, and the voice coil's inductance $L_e$ a plain inductor:

$$
\begin{aligned}
e_g &= Z_{eb}\, i + Bl\, v, & Z_{eb} &= R_e + j\omega L_e \\
Bl\, i &= Z_m v + S_d\,(p_f - p_r), & Z_m &= R_{ms} + j\omega M_{ms} + \frac{1}{j\omega C_{ms}}
\end{aligned}
$$

Eliminating the current $i$ leaves the air's view of the driver, a pressure source $p_s$ behind an impedance $Z_s$:

$$
p_f - p_r = \underbrace{\frac{Bl\,e_g}{Z_{eb}S_d}}_{p_s}
- \underbrace{\left(\frac{(Bl)^2}{Z_{eb}S_d^2} + \frac{Z_m}{S_d^2}\right)}_{Z_s} U
$$

Once $U$ is known, the current follows: $i = (e_g - Bl\,U/S_d)/Z_{eb}$.

$n$ identical drivers wired in parallel on the same air act as one driver with $R_e/n$, $L_e/n$, $Bl$, $n M_{ms}$, $C_{ms}/n$, $n R_{ms}$ and $n S_d$.

```{code-cell} ipython3
def parallel(d, n):
    """Returns n drivers d wired in parallel, on the same air, as one."""
    scale = {"re": 1 / n, "le": 1 / n, "mms": n, "cms": 1 / n, "rms": n, "sd": n, "pRated": n}
    return {key: value * scale.get(key, 1) for key, value in d.items()}


def source(d, eg, w):
    """Returns driver d at e_g volts as the air sees it: p_s, Z_s, and Z_eb."""
    zeb = d["re"] + 1j * w * d["le"]
    zm = d["rms"] + 1j * w * d["mms"] + 1 / (1j * w * d["cms"])
    ps = eg * d["bl"] / (zeb * d["sd"])
    zs = d["bl"] ** 2 / (zeb * d["sd"] ** 2) + zm / d["sd"] ** 2
    return ps, zs, zeb


driver = {"re": Re, "le": Le, "bl": Bl, "mms": Mms, "cms": Cms, "rms": Rms,
          "sd": Sd, "xmax": Xmax, "pRated": Pe}
```

## The components

A cabinet is a network: **nodes**, each at one acoustic pressure, joined by **elements**, each carrying one flow. Node `ground` is the open air, at $p = 0$. Six kinds of element:

| Element | Models | Enters the equations as |
|---|---|---|
| Chamber | A closed volume of air | An impedance to ground |
| Branch | A resistance, mass and compliance in series: losses, membranes | An impedance between two nodes |
| Duct | A straight tube, exact at every frequency | A two-port (ABCD matrix) |
| Par segment | A tube whose area grows linearly, exact | A two-port |
| Radiator | Openings into the open air: cones, vents, mouths | An impedance to ground |
| Driver | Drivers in parallel, cone front on one node, magnet side on another | A pressure source with an impedance |

### Chamber

The air in a closed box compresses uniformly: an acoustic compliance $C_A$, the volume divided by the air's bulk modulus $\rho c^2$:

$$
Z = \frac{1}{j\omega C_A}, \qquad C_A = \frac{V}{\rho c^2}
$$

Lumped: it holds while the box is small against the wavelength. Its standing waves are not modelled.

```{code-cell} ipython3
def chamber(volume, w):
    return 1 / (1j * w * volume / (rho * c**2))
```

### Branch

$$
Z = R + j\omega M + \frac{1}{j\omega C}
$$

The compliance is optional (none: the branch passes a steady flow). The built-in types use branches for Small's box losses, which only vented chambers get:

- **Leakage**, from the chamber to the open air: $R_L = Q_L / (\omega_b C_{AB})$, with $C_{AB}$ the chamber's compliance and $\omega_b$ its tuning. Default $Q_L = 7$.
- **Vent loss**, in series with the vent: $R_P = \omega_b M_{AP} / Q_P$, with $M_{AP} = \rho L_\text{eff}/S$ the vent's acoustic mass. Default $Q_P = 100$.

```{code-cell} ipython3
def branch(R, M, C, w):
    return R + 1j * w * M + (0 if C is None else 1 / (1j * w * C))
```

### Duct

Plane waves in a lossless straight tube of area $S$ and length $L$. Its ABCD matrix maps pressure and flow at its output (end 2) to its input (end 1), the flow running from 1 to 2 at both ends:

$$
\begin{pmatrix} p_1 \\ U_1 \end{pmatrix} =
\begin{pmatrix} \cos kL & jZ_c \sin kL \\ \dfrac{j}{Z_c}\sin kL & \cos kL \end{pmatrix}
\begin{pmatrix} p_2 \\ U_2 \end{pmatrix},
\qquad Z_c = \frac{\rho c}{S}
$$

At low frequency ($kL \ll 1$), $B \approx j\omega\,\rho L/S$ is the mass of the air plug and $C \approx j\omega\, SL/(\rho c^2)$ its compliance. Exact at every frequency, it also gives a line's standing waves.

```{code-cell} ipython3
def duct(S, L, k):
    zc = rho * c / S
    cs, sn = np.cos(k * L), np.sin(k * L)
    return np.array([[cs, 1j * zc * sn], [1j * sn / zc, cs]])
```

### Par segment

A tube whose area changes linearly with length: constant depth and a width growing linearly, as in a folded horn's panels (Hornresp's "Par" horn). Webster's horn equation governs it:

$$
\frac{1}{S}\frac{d}{dx}\!\left(S\frac{dp}{dx}\right) + k^2 p = 0
$$

Measure $x$ from the apex where the area would vanish, so that $S \propto x$. The equation becomes $p'' + p'/x + k^2 p = 0$, Bessel's equation of order 0. With Euler's equation, $j\omega\rho\,u = -dp/dx$, and $J_0' = -J_1$:

$$
p(x) = A\,J_0(kx) + B\,Y_0(kx), \qquad
U(x) = -\frac{jS(x)}{\rho c}\big(A\,J_1(kx) + B\,Y_1(kx)\big)
$$

Write $W(x)$ for the matrix that maps $(A, B)$ to $(p, U)$ at $x$. From the input at $x_1 = L\,S_1/(S_2 - S_1)$ to the output at $x_2 = x_1 + L$:

$$
\begin{pmatrix} p_1 \\ U_1 \end{pmatrix} = W(x_1)\,W(x_2)^{-1} \begin{pmatrix} p_2 \\ U_2 \end{pmatrix}
$$

A narrowing segment is the widening one traversed backwards: $\begin{pmatrix} D & B \\ C & A \end{pmatrix}/(AD - BC)$. Areas within 0.01 % of each other make a plain duct.

```{code-cell} ipython3
def par(S1, S2, L, k):
    if abs(S1 - S2) <= 1e-4 * S2:
        return duct(S1, L, k)
    if S2 < S1:
        (A, B), (C, D) = par(S2, S1, L, k)
        return np.array([[D, B], [C, A]]) / (A * D - B * C)

    def W(x, S):
        g = -1j * S / (rho * c)
        return np.array([[j0(k * x), y0(k * x)], [g * j1(k * x), g * y1(k * x)]])

    x1 = L * S1 / (S2 - S1)
    return W(x1, S1) @ np.linalg.inv(W(x1 + L, S2))
```

The Vented box has no Par segment. A check: a Par segment barely wider at its end than at its start tends to the duct of the mean area.

```{code-cell} ipython3
kk = 2 * np.pi * 120 / c
for growth in [1e-1, 1e-2, 1e-3]:
    P = par(0.02, 0.02 * (1 + growth), 0.8, kk)
    D = duct(0.02 * (1 + growth / 2), 0.8, kk)
    print(f"area +{growth:.0e}: relative difference {np.abs(P - D).max() / np.abs(D).max():.1e}")
```

### Radiator

Each opening radiates into half-space, as a circular piston of the same area set in an infinite wall (flanged). With $a = \sqrt{S/\pi}$:

$$
Z = \frac{\rho c}{S}\Big[R_1(2ka) + j X_1(2ka)\Big], \qquad
R_1(x) = 1 - \frac{2J_1(x)}{x}, \qquad
X_1(x) = \frac{2H_1(x)}{x}
$$

$H_1$ is the Struve function. At low frequency $R_1 \approx (ka)^2/2$ and $X_1 \approx 8ka/(3\pi)$: a mass, the air plug of length $8a/(3\pi) \approx 0.849\,a$ the opening drags along. That is the opening's outer end correction, so the duct leading to it does not get one.

$n$ identical openings of total area $S$ each have area $S/n$, radiate on their own (no mutual coupling), and are in parallel: $Z = Z_\text{one}(S/n)/n$.

The app sums $R_1$'s power series below $x = 2$, where the closed form cancels, and $H_1$'s power series below $x = 18.5$ (an asymptotic expansion above). It agrees with SciPy to about $10^{-13}$ in the bass.

```{code-cell} ipython3
def radiator(S, n, k):
    one = S / n
    x = 2 * k * np.sqrt(one / np.pi)
    return rho * c / one * ((1 - 2 * j1(x) / x) + 1j * 2 * struve(1, x) / x) / n
```

```{code-cell} ipython3
:tags: [hide-input]

ka = np.logspace(-2, 1, 300)
fig, ax = plt.subplots()
ax.loglog(ka, 1 - 2 * j1(2 * ka) / (2 * ka), label="$R_1$ (resistance)")
ax.loglog(ka, 2 * struve(1, 2 * ka) / (2 * ka), label="$X_1$ (reactance)")
ax.loglog(ka, ka**2 / 2, ":", color="gray", label="$(ka)^2/2$")
ax.loglog(ka, 8 * ka / (3 * np.pi), "--", color="gray", label=r"$8ka/3\pi$")
ax.set(xlabel="ka", ylabel="normalised impedance", ylim=(1e-4, 2),
       title="Flanged piston: radiation impedance over ρc/S")
ax.legend()
plt.show()
```

Below $ka \approx 0.5$ the opening is a mass with a small resistance rising as $f^2$: that resistance is all the power it radiates. Above $ka \approx 2$ it is a resistance $\rho c/S$.

### Slots and mouths: rectangles

Round ports and cones are circles. A slot, or a mouth that spans the cabinet's width, is a rectangle: `slot(...)` vents and `joined` open ends in the [language](../editor/language.md), and the slots and mouths of the built-in types. Their radiator carries a **side** $h$: the rectangle's extent across the direction packed cabinets join it in. The other side is $w = S/h$.

A flanged piston of any shape, moving as one, has (Rayleigh's integral, averaged over the piston):

$$
Z = \frac{j\omega\rho}{2\pi S^2} \iint_S \iint_S \frac{e^{-jkR}}{R}\, dA\, dA', \qquad R = |\mathbf{r} - \mathbf{r}'|
$$

For a $w \times h$ rectangle the four-fold integral depends only on $\mathbf{r} - \mathbf{r}' = (u, v)$, weighted by how often that offset occurs, $(w - |u|)(h - |v|)$. In polar coordinates the radial integral is closed: with $m_n(R) = \int_0^R r^n e^{-jkr} dr$,

$$
\iint_S \iint_S \frac{e^{-jkR}}{R} = 4 \int_0^{\pi/2} \Big[ wh\, m_0 - (w \sin\theta + h \cos\theta)\, m_1 + \sin\theta \cos\theta\, m_2 \Big]_{R = \rho(\theta)} d\theta
$$

$\rho(\theta)$ is $w/\cos\theta$ below the diagonal and $h/\sin\theta$ above it. The app integrates over $\theta$ by Gauss–Legendre panels in a variable that keeps long slots smooth. This notebook uses 2000 plain Gauss–Legendre points per half instead, and checks the resistance once more from the far field's power, which shares nothing with it:

$$
\operatorname{Re} Z = \frac{\rho c k^2}{4\pi^2} \int_\text{half-space} D^2\, d\Omega, \qquad
D = \operatorname{sinc}\Big(\frac{kw}{2}\sin\theta\cos\varphi\Big)\operatorname{sinc}\Big(\frac{kh}{2}\sin\theta\sin\varphi\Big)
$$

```{code-cell} ipython3
from numpy.polynomial.legendre import leggauss

GL = leggauss(2000)

def rectangle(w, h, k):
    """Radiation impedance of a flanged w × h piston at wavenumbers k."""
    x, wt = GL
    total = 0
    for lo, hi, below in ((0, np.arctan2(h, w), True), (np.arctan2(h, w), np.pi / 2, False)):
        th = (hi - lo) / 2 * x + (hi + lo) / 2
        cs, sn = np.cos(th), np.sin(th)
        R = (w / cs if below else h / sn)[None, :]
        jk = 1j * np.asarray(k, float)[:, None]
        e = np.exp(-jk * R)
        m0 = (1 - e) / jk
        m1 = (1 - e * (1 + jk * R)) / jk**2
        m2 = (2 - e * (2 + 2 * jk * R + (jk * R) ** 2)) / jk**3
        total = total + (hi - lo) / 2 * ((w * h * m0 - (w * sn + h * cs) * m1 + cs * sn * m2) @ wt)
    return 1j * np.asarray(k) * c * rho / (2 * np.pi * (w * h) ** 2) * 4 * total

def far_resistance(w, h, k, n=1600):
    x, wt = leggauss(n)
    T, P = np.meshgrid((x + 1) * np.pi / 4, (x + 1) * np.pi / 4, indexing="ij")
    D = np.sinc(k * w / 2 * np.sin(T) * np.cos(P) / np.pi) * np.sinc(k * h / 2 * np.sin(T) * np.sin(P) / np.pi)
    return rho * c * k**2 / np.pi**2 * (np.pi / 4) ** 2 * wt @ (D**2 * np.sin(T)) @ wt

kx = 2 * np.pi * 120 / c
print(f"1.14 × 0.08 m slot at 120 Hz: Re Z {rectangle(1.14, 0.08, [kx])[0].real:.6f}, "
      f"from the far field {far_resistance(1.14, 0.08, kx):.6f} Pa·s/m³")
```

At low frequency the reactance is again a mass, an end correction $\Delta$, now with a closed form. With $d = \sqrt{w^2 + h^2}$:

$$
\Delta = \frac{1}{2\pi S}\Big[2w^2h \ln\frac{d + h}{w} + 2wh^2 \ln\frac{d + w}{h} + \tfrac{2}{3}\big(w^3 + h^3 - d^3\big)\Big]
$$

A square's is within 1.2 % of the circle's. A long slot's is far smaller: an equal-area circle would put its air in a lump that a slot spreads out.

```{code-cell} ipython3
:tags: [hide-input]

def end_rectangle(w, h):
    d = np.hypot(w, h)
    return (2 * w * w * h * np.log((d + h) / w) + 2 * w * h * h * np.log((d + w) / h)
            + 2 / 3 * (w**3 + h**3 - d**3)) / (2 * np.pi * w * h)

aspect = np.logspace(0, 2, 200)
ratio = end_rectangle(aspect, 1.0) / (8 / (3 * np.pi) * np.sqrt(aspect / np.pi))
fig, ax = plt.subplots()
ax.semilogx(aspect, ratio)
for a_, label in ((1.14 / 0.08, "an X1 slot"), (4.56 / 0.08, "four, joined")):
    ax.plot(a_, end_rectangle(a_, 1.0) / (8 / (3 * np.pi) * np.sqrt(a_ / np.pi)), "o", color="#e8731a")
    ax.annotate(label, (a_, end_rectangle(a_, 1.0) / (8 / (3 * np.pi) * np.sqrt(a_ / np.pi))),
                xytext=(6, 4), textcoords="offset points")
ax.set(xlabel="w / h", ylabel="Δ rectangle / Δ circle", ylim=(0.3, 1.05),
       title="End correction of a flanged rectangle, against a circle of its area")
plt.show()
```

$n$ separate rectangles are in parallel, $Z = Z_\text{one}/n$, as circles are. Joined ones are one rectangle $n$ times as long: [Packed cabinets](packing.md) shows why that matters.

### Driver

The pressure source of [the driver as a pressure source](#the-driver-as-a-pressure-source), between the node on the cone's front and the node on its rear.

### Vents

A vent is not an element of its own but three: its loss branch, a duct, and a radiator at the mouth.

- **The duct** is the tube's length plus the inner end correction of an unflanged pipe, $0.614\,a$, $a$ being the radius of a circle of one vent's area.
- **The radiator** supplies the outer end correction, $8a/(3\pi)$, through its mass (a slot's: $\Delta$ of [its rectangle](#slots-and-mouths-rectangles)).
- **The tuning** is the Helmholtz resonance of the chamber's compliance with the vents' mass:

$$
f_b = \frac{c}{2\pi}\sqrt{\frac{S}{V L_\text{eff}}}, \qquad L_\text{eff} = L + \Big(0.614 + \frac{8}{3\pi}\Big)a
$$

$S$ is the vents' total area. The Vented type takes the tuning as its parameter and solves for the length:

$$
L = \frac{c^2 S}{\omega_b^2 V} - \Big(0.614 + \frac{8}{3\pi}\Big)a
$$

```{code-cell} ipython3
v = project["values"]
V, fb, nports, d = v["volume"], v["fb"], v["ports"], v["port_d"]
wb = 2 * np.pi * fb
S1 = np.pi * d**2 / 4  # one port
S = nports * S1
a = np.sqrt(S1 / np.pi)
INNER, OUTER = 0.614, 8 / (3 * np.pi)

L = c**2 * S / (wb**2 * V) - (INNER + OUTER) * a
L_duct = L + INNER * a
L_eff = L_duct + OUTER * a
CAB = V / (rho * c**2)
RL = 7 / (wb * CAB)  # leakage, Ql = 7
RP = wb * rho * L_eff / S / 100  # vent loss, Qp = 100

readout = next(r["value"] for r in app["readouts"] if r["label"] == "Port")
print(f"port length {L * 1e3:.0f} mm (the read-out: {readout})")
print(f"duct {L_duct * 1e3:.1f} mm, effective {L_eff * 1e3:.1f} mm")
print(f"RL = {RL:.0f} Pa·s/m³, RP = {RP:.1f} Pa·s/m³")
```

## The network of the Vented box

Four nodes besides `ground`, seven elements. The cone's front radiates outside; its rear loads the box, from which the ports lead out.

```{code-cell} ipython3
elements = [
    {"type": "driver", "front": "outside", "rear": "box", "driver": driver, "count": 1},
    {"type": "radiator", "node": "outside", "area": Sd, "count": 1, "name": "cone"},
    {"type": "chamber", "node": "box", "volume": V},
    {"type": "branch", "a": "box", "b": "ground", "resistance": RL, "mass": 0.0},
    {"type": "branch", "a": "box", "b": "port inlet", "resistance": RP, "mass": 0.0},
    {"type": "duct", "a": "port inlet", "b": "port mouth", "area": S, "length": L_duct},
    {"type": "radiator", "node": "port mouth", "area": S, "count": nports, "name": "port"},
]

# the app's network, as its acoustic diagram shows it: the same, value for value
for mine, theirs in zip(elements, app["network"]["elements"], strict=True):
    assert mine["type"] == theirs["type"]
    for key, value in mine.items():
        if key == "driver":
            assert all(np.isclose(value[p], theirs["driver"][p], rtol=1e-10) for p in value)
        elif isinstance(value, float):
            assert np.isclose(value, theirs[key], rtol=1e-10), (theirs["label"], key)
for e in app["network"]["elements"]:
    print(f"{e['label']:<20} {e['type']}")
```

## Solving: modified nodal analysis

The unknowns are the pressure of every node but `ground`, and the flow of every element: here $4 + 7 = 11$. There are as many equations:

- **One per node:** the flows leaving it sum to zero. Air is neither made nor lost at a junction.
- **One per element:** its own law, in the direction of its flow:

| Element | Flow $u$ | Equation | Flows leaving its nodes |
|---|---|---|---|
| Impedance $Z$ from $a$ to $b$ (chamber, branch, radiator) | from $a$ to $b$ | $p_a - p_b - Z u = 0$ | $+u$ at $a$, $-u$ at $b$ |
| Two-port from $a$ to $b$ (duct, Par) | out of end $b$ | $p_a - A p_b - B u = 0$ | $C p_b + D u$ at $a$, $-u$ at $b$ |
| Driver, front $f$, rear $r$ | into $f$ | $p_f - p_r + Z_s u = p_s$ | $-u$ at $f$, $+u$ at $r$ |

Chambers and radiators go to `ground`, whose pressure is not an unknown: its row and column drop out.

Why flows as unknowns rather than plain nodal analysis: a duct's admittance form needs $1/B$, infinite where the duct is a whole number of half-wavelengths long ($\sin kL = 0$). The ABCD form stays finite there, so the system stays regular.

For the Vented box, $M x = b$, with the unknowns $x$ in this order: the pressures of the nodes outside, box, port inlet and port mouth, then the flows of the driver, cone, box, leakage, port loss, duct and port. $b$ is zero but for $p_s$ in the driver's row, the fifth. Blank cells are zeros:

$$
\left(\begin{array}{cccc|ccccccc}
 &  &  &  & -1 & 1 &  &  &  &  &  \\
 &  &  &  & 1 &  & 1 & 1 & 1 &  &  \\
 &  &  & C &  &  &  &  & -1 & D &  \\
 &  &  &  &  &  &  &  &  & -1 & 1 \\ \hline
1 & -1 &  &  & Z_s &  &  &  &  &  &  \\
1 &  &  &  &  & -Z_\text{cone} &  &  &  &  &  \\
 & 1 &  &  &  &  & -Z_\text{box} &  &  &  &  \\
 & 1 &  &  &  &  &  & -R_L &  &  &  \\
 & 1 & -1 &  &  &  &  &  & -R_P &  &  \\
 &  & 1 & -A &  &  &  &  &  & -B &  \\
 &  &  & 1 &  &  &  &  &  &  & -Z_\text{port}
\end{array}\right)
\begin{pmatrix} p_\text{outside} \\ p_\text{box} \\ p_\text{inlet} \\ p_\text{mouth} \\ \hline U_\text{driver} \\ U_\text{cone} \\ U_\text{box} \\ U_\text{leak} \\ U_\text{loss} \\ U_\text{duct} \\ U_\text{port} \end{pmatrix}
$$

The code builds it the same way for any list of elements, then solves it at each frequency. The app does it by Gaussian elimination with partial pivoting; `numpy.linalg.solve` runs LAPACK's LU factorisation, the same algorithm.

```{code-cell} ipython3
def law(e, w, eg):
    """Returns how element e enters the equations at angular frequency w:
    its kind ("z", "t" or "s"), its two nodes, and its impedance, matrix or source."""
    t, k = e["type"], w / c
    if t == "chamber":
        return "z", e["node"], "ground", chamber(e["volume"], w)
    if t == "radiator":
        return "z", e["node"], "ground", radiator(e["area"], e["count"], k)
    if t == "branch":
        Z = branch(e["resistance"], e["mass"], e.get("compliance"), w)
        return "z", e["a"], e["b"], Z
    if t == "duct":
        return "t", e["a"], e["b"], duct(e["area"], e["length"], k)
    if t == "par":
        return "t", e["a"], e["b"], par(e["area_a"], e["area_b"], e["length"], k)
    ps, zs, _ = source(parallel(e["driver"], e["count"]), eg, w)
    return "s", e["front"], e["rear"], (ps, zs)


def solve(elements, f, eg):
    """Returns the node pressures {name: array over f}, and the element flows:
    one row per frequency, one column per element."""
    keys = ("node", "a", "b", "front", "rear")
    names = dict.fromkeys(e[key] for e in elements for key in keys if key in e)
    nodes = [n for n in names if n != "ground"]
    row = {n: i for i, n in enumerate(nodes)}  # ground has none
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
                add(pa, u, 1), add(pb, u, -1)
                add(u, pa, 1), add(u, pb, -1), add(u, u, -value)
            elif kind == "t":
                (A, B), (C, D) = value
                add(pa, pb, C), add(pa, u, D), add(pb, u, -1)
                add(u, pa, 1), add(u, pb, -A), add(u, u, -B)
            else:
                ps, zs = value
                add(pa, u, -1), add(pb, u, 1)
                add(u, pa, 1), add(u, pb, -1), add(u, u, zs)
                rhs[u] = ps
        x[i] = np.linalg.solve(M, rhs)
    return dict(zip(nodes, x[:, : len(nodes)].T)), x[:, len(nodes):]


pressure, U = solve(elements, f, eg)
```

## From flows to charts

Each radiator's flow is what leaves the cabinet through it. The cone's is `U[:, 1]`, the ports' `U[:, 6]`; the driver's own flow is `U[:, 0]`.

### SPL at 1 m

A small source of flow $U$ radiating into half-space gives, at distance $r$:

$$
p = \frac{j\omega\rho\,U}{2\pi r}\,e^{-jkr}
$$

The chart takes $r = 1$ m and leaves out the travel time $e^{-jk}$, so that its phase is the source's own. The outlets add as if they were at one point: path differences between cone and port, the baffle step and directivity are left out.

$$
L_p = 20\log_{10}\frac{|p|}{p_\text{ref}}, \qquad p_\text{ref} = 20\ \mu\text{Pa}
$$

```{code-cell} ipython3
radiators = [i for i, e in enumerate(elements) if e["type"] == "radiator"]
p_out = {elements[i]["name"]: 1j * w * rho * U[:, i] / (2 * np.pi) for i in radiators}
p_total = sum(p_out.values())


def db(p):
    return 20 * np.log10(np.abs(p) / 2e-5)


spl = db(p_total)
```

### Acoustic power

The power an opening radiates is the real part of its radiation impedance times its flow squared: $W = \operatorname{Re}(Z)\,|U|^2$ with rms phasors. The chart shows it as the SPL it would give at 1 m in half-space. The intensity there is $I = W/(2\pi r^2)$, and a plane wave's $p^2 = \rho c\,I$:

$$
L_W = 10\log_{10}\frac{\rho c\,W}{2\pi\,p_\text{ref}^2}
$$

Unlike the SPL, the total adds powers, not pressures: below the tuning, where cone and port cancel in the SPL, both still radiate.

```{code-cell} ipython3
W = {}
for i in radiators:
    e = elements[i]
    W[e["name"]] = radiator(e["area"], e["count"], k).real * np.abs(U[:, i]) ** 2


def power_db(W):
    return 10 * np.log10(np.maximum(W, 1e-30) * rho * c / (2 * np.pi) / 2e-5**2)


power = power_db(sum(W.values()))
```

### Phase and group delay

$$
\varphi = \arg p, \qquad \tau_g = -\frac{d\varphi}{d\omega}
$$

The phase is unwrapped first (2π jumps removed, as `numpy.unwrap` does), then differentiated on the uneven frequency grid: second-order central differences inside, one-sided at both ends (`numpy.gradient`).

```{code-cell} ipython3
phase = np.degrees(np.angle(p_total))
group_delay = -np.gradient(np.unwrap(np.angle(p_total)), w) * 1e3  # ms
```

### Electrical impedance

Each driver element draws $i = (e_g - Bl\,U/S_d)/Z_{eb}$; the amplifier sees $Z = e_g / \sum i$. The chart shows it per cabinet: with $N$ packed cabinets (**Cabinets** in the Drive panel), the network holds them all, every driver in parallel, and the chart multiplies by $N$.

```{code-cell} ipython3
drivers = [i for i, e in enumerate(elements) if e["type"] == "driver"]
current = 0
for i in drivers:
    dd = parallel(elements[i]["driver"], elements[i]["count"])
    _, _, zeb = source(dd, eg, w)
    current = current + (eg - dd["bl"] * U[:, i] / dd["sd"]) / zeb
Z = eg / current * project["drive"]["cabinets"]
```

### Cone excursion

The flow is the cone's area times its velocity, $U = S_d\,j\omega\,x$; the chart gives the peak excursion of the rms phasor:

$$
x_\text{peak} = \frac{\sqrt2\,|U|}{\omega S_d}
$$

```{code-cell} ipython3
excursion = []  # mm, one curve per driver element
for i in drivers:
    sd = elements[i]["driver"]["sd"] * elements[i]["count"]
    excursion.append(np.sqrt(2) * np.abs(U[:, i]) / (w * sd) * 1e3)
```

### Air velocity in the vents

The mean speed through each vent other than the cone, rms: $v = |U|/S$, with $S$ the radiator's total area. Ports start to chuff and compress above about 17 m/s; the solver does not model either.

```{code-cell} ipython3
air_velocity = {elements[i]["name"]: np.abs(U[:, i]) / elements[i]["area"] for i in radiators}
```

### Max SPL

The model is linear: doubling $e_g$ doubles every pressure and flow. So the level at which a limit is reached follows from the level at $e_g$:

- **Xmax limit:** the level at which the first driver reaches its $X_\text{max}$: $L_p + 20\log_{10}\min_k (X_{\max,k} / x_k)$.
- **Thermal limit:** the level at the voltage that puts the rated power into one driver's $R_e$, $\sqrt{P_e R_e}$; drivers in parallel each see the full voltage: $L_p + 20\log_{10}\big(\min_k \sqrt{P_{e,k} R_{e,k}} / e_g\big)$.

The lower curve is what the cabinet can play. Port compression and driver non-linearity, which set in before either, are not modelled.

```{code-cell} ipython3
one = [elements[i]["driver"] for i in drivers]  # one driver of each element
headroom = np.min([dd["xmax"] / (x * 1e-3) for dd, x in zip(one, excursion)], axis=0)
xmax_limit = spl + 20 * np.log10(headroom)
v_rated = min(np.sqrt(dd["pRated"] * dd["re"]) for dd in one)
thermal_limit = spl + 20 * np.log10(v_rated / eg)
```

### Drive level and cabinet count

- **Volts:** $e_g$ is the level. **Watts into Re:** $e_g = \sqrt{P R_e / n}$, $n$ drivers per cabinet in parallel.
- **$N$ packed cabinets** make one network: every volume, driver and vent multiplied by $N$, the vents still radiating on their own. Slots and mouths of packed cabinets join into one opening, a rectangle $N$ times as long. The charts show the whole array; the impedance is per cabinet.

### The eight charts

```{code-cell} ipython3
:tags: [hide-input]

fig, axes = plt.subplots(2, 4, figsize=(11, 5), sharex=True, layout="constrained")
ax = axes.flat
ax[0].semilogx(f, spl, label="combined")
for name, p in p_out.items():
    ax[0].semilogx(f, db(p), lw=1, label=name)
ax[0].set(title="SPL at 1 m (dB)", ylim=(50, 105))
ax[0].legend(fontsize=7)
ax[1].semilogx(f, power, label="combined")
for name, Wo in W.items():
    ax[1].semilogx(f, power_db(Wo), lw=1, label=name)
ax[1].set(title="Acoustic power (dB, as SPL at 1 m)", ylim=(50, 105))
ax[2].semilogx(f, phase)
ax[2].set(title="Phase (°)", ylim=(-180, 180))
ax[3].semilogx(f, group_delay)
ax[3].set(title="Group delay (ms)")
ax[4].semilogx(f, np.abs(Z))
ax[4].set(title="Impedance per cabinet (Ω)")
ax[5].semilogx(f, excursion[0])
ax[5].axhline(Xmax * 1e3, color="#c0392b", ls="--", lw=1)
ax[5].set(title="Cone excursion (mm peak)")
ax[6].semilogx(f, air_velocity["port"], color="#2a9d6e")
ax[6].axhline(17, color="#c0392b", ls="--", lw=1)
ax[6].set(title="Air velocity in the vents (m/s rms)")
ax[7].semilogx(f, xmax_limit, label="Xmax limit")
ax[7].semilogx(f, thermal_limit, color="gray", label="thermal limit")
ax[7].set(title="Max SPL (dB)", ylim=(90, 135))
ax[7].legend(fontsize=7)
for a in axes[1]:
    a.set_xlabel("Hz")
for a in axes.flat:
    a.set_xticks([10, 20, 50, 100, 200, 500], ["10", "20", "50", "100", "200", "500"])
plt.show()
```

## Check against the app

The same curves, from the app's own call (`evaluate`, as the Cabinet tab makes it). The largest difference over the 406 frequencies, in each chart's unit:

```{code-cell} ipython3
ch = app["charts"]
port = next(o for o in ch["outlets"] if o["name"] == "port")
checks = {
    "SPL (dB)": (spl, ch["spl"]),
    "acoustic power (dB)": (power, ch["power"]),
    "phase (°)": (phase, ch["phase"]),
    "group delay (ms)": (group_delay, ch["groupDelay"]),
    "|impedance| (Ω)": (np.abs(Z), ch["impedance"]),
    "impedance phase (°)": (np.degrees(np.angle(Z)), ch["impedancePhase"]),
    "cone excursion (mm)": (excursion[0], ch["excursion"][0]),
    "port air velocity (m/s)": (air_velocity["port"], port["airVelocity"]),
    "Xmax limit (dB)": (xmax_limit, ch["xmaxLimit"]),
    "thermal limit (dB)": (thermal_limit, ch["thermalLimit"]),
}
for name, (mine, theirs) in checks.items():
    theirs = np.array(theirs)
    gap = np.abs(mine - theirs)
    if "phase" in name:  # 179.9999° and −179.9999° are 0.0002° apart
        gap = np.abs((gap + 180) % 360 - 180)
    assert gap.max() <= 1e-8 * max(1, np.abs(theirs).max()), name
    print(f"{name:<26} {gap.max():.1e}")
```

The differences are the rounding of the app's numbers, stored to 12 significant digits.

The rectangles of [Slots and mouths](#slots-and-mouths-rectangles): the app's radiation impedance, read off a driver loaded by one opening (p / U at its node), against `rectangle`:

```{code-cell} ipython3
pistons = app["pistons"]
kp = 2 * np.pi * np.array(pistons["freqs"]) / c
for o in pistons["openings"]:
    h = o["side"]
    mine = rectangle(o["area"] / h, h, kp)
    theirs = np.array([complex(*z) for z in o["z"]])
    gap = np.abs(mine - theirs) / np.abs(theirs)
    assert gap.max() <= 1e-8, (o["area"], h)
    print(f"{o['area'] / h:.2f} × {h:.2f} m: largest relative difference {gap.max():.1e}")
```
