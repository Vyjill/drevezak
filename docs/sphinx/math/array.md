---
file_format: mystnb
kernelspec:
  name: python3
  display_name: Python 3
---

# Steer two sources

For readers designing arrays, this experiment predicts where two sources cancel, then tests the prediction at finite distance. Delay, gain and polarity here are **Python experiments**. The Stack tab currently offers high-pass and low-pass filters and mute.

## Start with a path difference

Place two identical monopoles in free space along one axis. Put the front one at zero and the rear one at $-d$. Measure angle $\theta$ from the forward direction. A distant listener in front hears the rear source travel an extra $d$. Behind, it travels $d$ less. Broadside the distances approach equality.

At a listener distance $r$ from the front source the rear path is

$$
r_2=\sqrt{r^2+d^2+2rd\cos\theta}
\approx r+d\cos\theta.
$$

The approximation keeps the first term in the path difference and treats the spreading factors as equal. Check both approximations later. In particular a small distance error can still be a large fraction of a wavelength.

Give the rear source relative amplitude $g$, polarity $s=\pm1$ and delay $\tau$. A time shift replaces $t$ by $t-\tau$ in our sinusoid, hence the factor $e^{-j\omega\tau}$. Divide the combined pressure by the front source's pressure alone to obtain the **array factor**

$$
A(\theta,f)=1+s g\,e^{-j\omega(\tau+d\cos\theta/c)}.
$$

Always add complex pressures before converting to decibels. Two equal inputs can give twice the pressure (+6.02 dB), zero, or anything between.

## Design a rear null

Behind the pair, $\cos\theta=-1$. Delay the nearer rear source by $d/c$ to make the arrivals coincide. Reverse its polarity and set $g=1$. The two terms now cancel at every frequency in this ideal far field.

In front the two delays add. For constructive interference we need half a period of total delay to undo the polarity reversal. At design frequency $f_0$,

$$
2d/c=1/(2f_0), \qquad d=c/(4f_0).
$$

```{code-cell} ipython3
import numpy as np
import matplotlib.pyplot as plt

c, f0 = 343.0, 80.0
d = c/(4*f0)
tau = d/c
print(f"Spacing {d:.3f} m, rear delay {tau*1000:.3f} ms")

def pair(f, theta, delay=tau, gain=1.0, polarity=-1):
    """Return pressure relative to the front alone at angle theta in radians.
    Apply delay in seconds, linear gain and polarity to the rear source.
    """
    dt = delay + d*np.cos(theta)/c
    return 1 + polarity*gain*np.exp(-2j*np.pi*f*dt)

np.testing.assert_allclose(pair(f0, [0, np.pi/2, np.pi]), [2, 1+1j, 0], atol=1e-14)
np.testing.assert_allclose(pair(2*f0, 0), 0, atol=1e-14)
```

The second assertion catches a design trap. Keeping that rear null costs us **all forward output at twice the design frequency**. A polarity reversal contributes half a turn at every frequency. A delay contributes twice as many turns when frequency doubles.

```{code-cell} ipython3
theta = np.linspace(-np.pi, np.pi, 721)
fig = plt.figure(figsize=(8, 3.6), layout="constrained")
polar = fig.add_subplot(121, projection="polar")
response = fig.add_subplot(122)
polar.set_theta_zero_location("N")
polar.set_theta_direction(-1)
for f in [20, 80, 160]:
    polar.plot(theta, abs(pair(f, theta)), label=f"{f} Hz")
polar.set_rticks([0.5, 1, 1.5, 2])
polar.legend(loc="upper center", bbox_to_anchor=(0.5, -0.12), ncol=3, fontsize=8)
freq = np.linspace(1, 200, 400)
for angle in [0, 90, 180]:
    response.plot(freq, abs(pair(freq, np.radians(angle))), label=f"{angle}°")
response.set(xlabel="Frequency (Hz)", ylabel="Pressure / single source", ylim=(-0.05, 2.1))
response.legend()
plt.show()
```

Both plots use the same linear pressure scale. Normalising each polar trace to its own peak would hide the loss of bass. When $\omega d/c$ is small, expand $e^{-jx}\approx1-jx$. Then $A\approx j\omega d(1+\cos\theta)/c$. The pattern approaches a cardioid while its amplitude halves with each octave down.

## Test a real listening distance

Keep the point sources and restore the exact path lengths and $1/r$ spreading. The common source strength still divides out. Behind the pair the phases still align before polarity inversion, but the rear source is louder. The residual magnitude relative to the front alone is $d/(r-d)$ for $r>d$.

```{code-cell} ipython3
def finite_pair(f, theta, r, gain=1.0):
    """Apply linear rear gain and return pressure relative to the front alone at radius r > d."""
    r2 = np.sqrt(r*r + d*d + 2*r*d*np.cos(theta))
    return 1 - gain*r/r2 * np.exp(-2j*np.pi*f*(tau + (r2-r)/c))

for r in [5, 10, 50]:
    back = abs(finite_pair(f0, np.pi, r))
    np.testing.assert_allclose(back, d/(r-d))
    print(f"{r:2} m behind: {20*np.log10(back):6.2f} dB relative to front alone")
```

**Try it.** At 10 m behind, set `gain=(10-d)/10` in `finite_pair`. This restores a null there. What happens at 50 m? A gain chosen to correct spherical spreading at one point cannot correct it at every distance.

## From complex pressure to a moving wave

Freeze time at four points in a cycle. Keep the physical travel phase everywhere. Removing a different flight time at each grid point, as one might for independent mic charts, would erase the propagation we want to see.

```{code-cell} ipython3
x = np.linspace(-8, 8, 801)
r1, r2 = np.hypot(x, 1), np.hypot(x+d, 1)  # line 1 m to the side
k = 2*np.pi*f0/c
p = np.exp(-1j*k*r1)/r1 - np.exp(-1j*k*(r2+d))/r2
fig, ax = plt.subplots(figsize=(7, 3), layout="constrained")
for n in range(4):
    ax.plot(x, np.real(p*np.exp(1j*n*np.pi/2)), label=f"{n}/4 cycle")
ax.plot(x, abs(p), "k--", lw=1, label="Peak envelope")
ax.plot(x, -abs(p), "k--", lw=1)
ax.set(xlabel="Position along array (m), forward to the right", ylabel="Relative pressure")
ax.legend(ncol=3, fontsize=8)
plt.show()
```

These snapshots use the peak pressure of one source at 1 m as the unit. For absolute pressure in pascals from RMS phasors, multiply the real part by $\sqrt{2}$. The dashed envelope stays fixed. At a null the phase is undefined, so a phase plot alone can make a very quiet region look dramatic.

## What changes with real cabinets?

The calculation assumed equal source flows before the chosen delay and inversion. Equal terminal voltages need not produce equal flows. Each cone and port sees pressure from all the others.

In the [stack notebook](stack.md), apply any drive factors **before** the coupled solve. Sum the resulting opening flows with their individual propagation factors. To isolate a discrepancy, first compare one free-field source at two distances, then two prescribed sources, then switch on loading, ground and room reflections one at a time.
