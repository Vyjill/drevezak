---
file_format: mystnb
kernelspec:
  name: python3
  display_name: Python 3
---

# Build a sealed-box simulator

If you know complex numbers and a little Python, you can predict a loudspeaker's resonance and sound level with one division per frequency. We'll use the manual's example driver, seal the vents and progressively build the equations that the [cabinet solver](cabinet.md) handles as a matrix.

## What does one frequency tell us?

Imagine feeding a pure tone into the terminals and waiting for the starting transient to die away. In a linear system the cone moves at that same frequency. We only need two numbers per quantity, its amplitude and its phase relative to the drive.

Pack them into one complex number $X=|X|e^{j\phi}$. With the app's RMS convention the instantaneous value is

$$
x(t)=\sqrt{2}\,|X|\cos(\omega t+\phi), \qquad \omega=2\pi f.
$$

Differentiating a cosine advances it by a quarter turn and scales it by $\omega$. In complex arithmetic that's multiplication by $j\omega$. So if $v$ is cone velocity, displacement is $v/(j\omega)$ and acceleration is $j\omega v$. This turns a differential equation into algebra.

## Predict the resonance before solving

A cone moving outwards by $x$ increases the rear volume by $S_d x$. The air pressure falls. For a small adiabatic change the bulk modulus $K=\rho c^2$ gives the rear pressure relative to ambient,

$$
p_r=-K\frac{S_d x}{V}.
$$

Multiply by cone area again to get the restoring force. The box adds a spring of stiffness $K S_d^2/V$ to the suspension's $1/C_{ms}$. The datasheet's $V_{as}$ is precisely the volume that makes these equal. The combined stiffness is therefore $(1+V_{as}/V)/C_{ms}$.

At resonance the mass and spring forces cancel. Keeping the same moving mass gives a prediction you can check by hand,

$$
f_b=f_s\sqrt{1+V_{as}/V}.
$$

A box of volume $V_{as}$ raises the resonance by a factor of $\sqrt{2}$. An infinitely large box recovers $f_s$. Here $f_b$ means the sealed system's mechanical resonance. The Vented preset uses its tuning control for a different resonance, that of the port and box air.

```{code-cell} ipython3
import json
from pathlib import Path

import matplotlib.pyplot as plt
import numpy as np

project = json.loads(Path("../_generated/math/cabinet.json").read_text(encoding="utf-8"))["project"]
d = project["driver"]
rho, c = 1.205, 343.0
S, Vas = d["Sd"] * 1e-4, d["Vas"] * 1e-3  # cm² and litres to SI
V = project["values"]["volume"]
fs, Re = d["Fs"], d["Re"]
fb = fs * np.sqrt(1 + Vas / V)
print(f"{d['name']}, {V * 1000:g} L sealed, predicted resonance {fb:.2f} Hz")
```

## From volts to cone speed

For this first model ignore coil inductance, leakage and the air load on the front. Assume a rigid piston and uniform rear pressure. The coil supplies force $Bl\,i$ and its motion generates a voltage $Bl\,v$ opposing the drive. The two balances are

$$
E=R_e i+Bl\,v, \qquad
Bl\,i=\left(R_{ms}+j\omega M_{ms}+\frac{1+V_{as}/V}{j\omega C_{ms}}\right)v.
$$

Substitute $i=(E-Bl\,v)/R_e$. Moving the velocity term to the right reveals **electrical damping**. Even with zero applied voltage a moving cone drives current through the coil resistance, producing a braking force.

$$
v=\frac{Bl\,E/R_e}{
R_{ms}+(Bl)^2/R_e+j M_{ms}(\omega-\omega_b^2/\omega)
}.
$$

The numerator is force in newtons. Every denominator term is force per velocity. At $\omega_b=2\pi f_b$ only the two damping terms remain, so speed must peak there.

```{code-cell} ipython3
ws, wb = 2*np.pi*fs, 2*np.pi*fb
Cms = Vas / (rho*c**2*S**2)
M = 1 / (ws**2 * Cms)
R = ws*M / d["Qms"]
Bl = np.sqrt(ws*M*Re / d["Qes"])
E = project["drive"]["level"]
f = np.unique(np.r_[np.geomspace(5, 300, 400), fb])
w = 2*np.pi*f
v = (Bl*E/Re) / (R + Bl**2/Re + 1j*M*(w - wb**2/w))
i = (E - Bl*v) / Re
assert f[np.argmax(abs(v))] == fb
np.testing.assert_allclose(E*i.real, Re*abs(i)**2 + R*abs(v)**2)
print(f"Mechanical damping {R:.2f}, electrical damping {Bl**2/Re:.2f} N·s/m")
```

The second check accounts for average input power. The mass and springs return all the energy they store over a cycle. Only the coil and mechanical resistance dissipate energy here. Adding radiation loading would add an acoustic power term.

## Why the SPL curve looks different

The piston sweeps volume at rate $U=S_d v$. At distance $r$ in a hemisphere that flow spreads over $2\pi r^2$. In the compact-source model, the radial velocity close to the source is approximately $U/(2\pi r^2)$. The air's acceleration requires a pressure gradient $-j\omega\rho U/(2\pi r^2)$. Integrating the near-field gradient gives the $1/r$ pressure coefficient. The outgoing spherical wave carries that coefficient with a propagation delay,

$$
p(r)=\frac{j\omega\rho U}{2\pi r}e^{-j\omega r/c}.
$$

We use this as a first estimate of the sound produced by the computed motion. We have neglected its reaction on the cone, so this estimate alone cannot close a radiated power budget.

```{code-cell} ipython3
p = 1j*w*rho*S*v/(2*np.pi)  # 1 m, flight time removed
spl = 20*np.log10(abs(p)/20e-6)
fig, axes = plt.subplots(3, 1, figsize=(7, 5), sharex=True, layout="constrained")
for ax, y, label in zip(axes, [abs(v), abs(E/i), spl], ["Speed (m/s)", "Impedance (Ω)", "SPL (dB)"]):
    ax.semilogx(f, y)
    ax.axvline(fb, color="0.45", ls="--")
    ax.set_ylabel(label)
    ax.grid(alpha=0.25)
axes[-1].set_xlabel("Frequency (Hz)")
plt.show()
```

Read down the dashed line. Speed peaks, back EMF is greatest and current falls, so the input impedance peaks too. Pressure has an extra factor of frequency. Below resonance the spring dominates, $|v|$ grows like $f$ and $|p|$ like $f^2$. Doubling frequency gives roughly 12 dB more SPL. Above resonance mass dominates, speed falls like $1/f$ and the predicted pressure levels off.

**Try it.** Halve the volume and rerun. Predict the new frequency first. At a fixed frequency far below both resonances, what happens to excursion? The same force now acts against a stiffer spring, so displacement falls by the ratio of old to new total stiffness.

## Turn the calculation into a network

Use three unknowns, current, velocity and rear pressure. Keep the suspension in $Z_m=R_{ms}+j\omega M_{ms}+1/(j\omega C_{ms})$ and give the box its own equation. With outward motion positive, $j\omega C_A p_r=-S_d v$, where $C_A=V/(\rho c^2)$.

$$
\begin{bmatrix}
R_e & Bl & 0 \\
-Bl & Z_m & -S_d \\
0 & S_d & j\omega C_A
\end{bmatrix}
\begin{bmatrix}i\\v\\p_r\end{bmatrix}
=\begin{bmatrix}E\\0\\0\end{bmatrix}.
$$

```{code-cell} ipython3
def sealed(omega):
    """Solve for current, cone velocity and rear pressure at angular frequency omega."""
    s = 1j*omega
    Zm = R + s*M + 1/(s*Cms)
    A = [[Re, Bl, 0], [-Bl, Zm, -S], [0, S, s*V/(rho*c**2)]]
    return np.linalg.solve(A, [E, 0, 0])

current, speed, rear = np.array([sealed(omega) for omega in w]).T
np.testing.assert_allclose([current, speed], [i, v])
np.testing.assert_allclose(rear, -rho*c**2*S*v/(1j*w*V))
```

Now add a vent with outward flow $U_p$. Only the last balance changes to $S_d v+j\omega C_A p_r+U_p=0$. Add one equation relating $U_p$ to the pressure across the vent. The [full cabinet notebook](cabinet.md) takes this approach, eliminates current first and uses volume flow everywhere so drivers, ducts and chambers can share nodes.
