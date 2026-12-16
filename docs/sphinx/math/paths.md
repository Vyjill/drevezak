---
file_format: mystnb
kernerspec:
  name: python3
  display_name: Python 3
---

# Join two ducts at one mouth

If you can solve the [sealed box](first.md), you can model a folded path. Here we'll derive the duct equations, connect both sides of a cone to one mouth and check the result by measuring where the power goes.

## What should cancel?

Imagine a piston between two tubes. The tubes bend round and meet at a junction feeding a common load. When the piston pushes air into one tube it draws exactly as much out of the other.

- **Equal paths.** Symmetry gives opposite flows at the junction. The mouth is silent even though the piston moves.
- **Unequal paths.** A half wavelength of extra travel reverses the relative phase again. Expect reinforcement near $f=c/(2\Delta L)$. Reflections can move the response peak, so this is a frequency to investigate.

We'll prescribe the cone's RMS volume flow $Q$ in m³/s. This isolates what the paths do. A real driver's motion depends on the pressure difference we'll find at the end.

## Follow a wave down a tube

Take a slice of length $dx$ and cross section $S$. Positive volume flow $U$ points towards the mouth. The slice has mass $\rho S\,dx$ and air velocity $U/S$. Newton's law gives

$$
-S\,dp=\rho S\,dx\,j\omega U/S
\quad\Rightarrow\quad
\frac{dp}{dx}=-j\omega\frac{\rho}{S}U.
$$

Excess inflow compresses the slice. Its compliance is its volume divided by the bulk modulus, just like the sealed box. Hence

$$
-dU=j\omega\frac{S\,dx}{\rho c^2}p.
$$

Differentiate the first equation and insert the second. For constant area we get $p''+k^2p=0$, with $k=\omega/c$. For varying area keep $S$ inside the derivative to get the [horn equation](cabinet.md#par-segment).

Two waves satisfy the constant-area equation. With the time factor $e^{j\omega t}$, the wave travelling towards the mouth has spatial factor $e^{-jkx}$. The return wave reverses the velocity sign.

$$
p(x)=P_+ e^{-jkx}+P_- e^{jkx},\qquad
U(x)=\frac{P_+ e^{-jkx}-P_- e^{jkx}}{Z_c},
\qquad Z_c=\frac{\rho c}{S}.
$$

At the outlet $x=L$, adding and subtracting $Z_c U$ from $p$ separates the waves. Propagate each back to zero and recombine. For instance,

$$
p(0)=\tfrac12(p(L)+Z_c U(L))e^{jkL}
     +\tfrac12(p(L)-Z_c U(L))e^{-jkL}.
$$

Collect the cosine and sine terms. The two rows now tell us the inlet pressure and flow given the outlet state.

```{code-cell} ipython3
import numpy as np
import matplotlib.pyplot as plt

rho, c = 1.205, 343.0

def tube(f, length, area):
    """Map outlet pressure and flow to the inlet at f Hz for length in m and area in m²."""
    phase = 2*np.pi*f*length/c
    a, b = np.cos(phase), 1j*np.sin(phase)
    z = rho*c/area
    return np.array([[a, z*b], [b/z, a]])

S = 0.06
np.testing.assert_allclose(tube(c/2, 1, S), -np.eye(2), atol=1e-10)
np.testing.assert_allclose(tube(80, 0.3, S) @ tube(80, 0.7, S), tube(80, 1, S))
```

The first test sends a wave through half a wavelength. Both pressure and flow change sign. The second cuts a tube into pieces. At their join, pressure and volume flow are continuous, so the intermediate state drops out by matrix multiplication. With a step in area the same rule applies in this plane-wave model, though **particle velocity** $U/S$ changes.

## Close the loop

Call the common pressure $p$ and the flows arriving at the junction $u_1,u_2$. Write each tube matrix as $[A_i,B_i; C_i,D_i]$. Its second row gives the prescribed inlet flow. The load accepts $p/R$ and continuity requires it to take the sum of the two flows. These are our three equations.

$$
\begin{bmatrix}
C_1 & D_1 & 0 \\
C_2 & 0 & D_2 \\
-1/R & 1 & 1
\end{bmatrix}
\begin{bmatrix}p\\u_1\\u_2\end{bmatrix}
=\begin{bmatrix}Q\\-Q\\0\end{bmatrix}.
$$

Choose $R=\rho c/(2S)$, the impedance of a long outgoing tube with the combined area. This lets power escape without modelling an exterior piston. At a quarter wavelength $D_i=0$. Solving all three equations together avoids dividing by that entry. An ideal lossless loop can still have a trapped resonance. If both $D_i$ vanish, the equations cannot determine how the flow splits.

```{code-cell} ipython3
Q = 0.01
R = rho*c/(2*S)

def junction(f, long, short):
    """Solve two paths of lengths long and short in metres at f Hz. Return outlet flows."""
    t1, t2 = tube(f, long, S), tube(f, short, S)
    (a, b), (g, h) = t1
    (e, k), (m, n) = t2
    p, u1, u2 = np.linalg.solve([[g, h, 0], [m, 0, n], [-1/R, 1, 1]], [Q, -Q, 0])
    front, rear = a*p + b*u1, e*p + k*u2
    power_in = ((front - rear)*Q.conjugate()).real
    np.testing.assert_allclose(power_in, abs(p)**2/R, atol=1e-10)
    return u1, u2

np.testing.assert_allclose(sum(junction(80, 1, 1)), 0, atol=1e-14)
```

Why subtract the rear pressure? The piston delivers $Q$ on one face and $-Q$ on the other. Add their powers using $\operatorname{Re}(p U^*)$ for RMS quantities. The ducts store energy and return it each cycle. All average input power must reach the load. This check catches a reversed inlet sign even when a magnitude plot looks plausible.

## Read the result

```{code-cell} ipython3
long, short = 1.6, 0.4
target = c/(2*(long-short))
freq = np.linspace(1, 300, 900)
u1, u2 = np.array([junction(fr, long, short) for fr in freq]).T
fig, ax = plt.subplots(figsize=(7, 3.5), layout="constrained")
for flow, label in [(u1, "Long"), (u2, "Short"), (u1+u2, "Mouth")]:
    ax.plot(freq, abs(flow/Q), label=label)
ax.axvline(target, color="0.4", ls="--", label="Half-wave difference")
ax.set(xlabel="Frequency (Hz)", ylabel="Flow magnitude / cone flow")
ax.legend()
plt.show()
print(f"Half-wave difference at {target:.1f} Hz, largest mouth flow in sweep at {freq[abs(u1+u2).argmax()]:.1f} Hz")
```

At low frequency each tube transmits almost the same flow it receives. The two magnitudes approach one while the sum approaches zero. Adding magnitudes would predict two. Where the mouth flow exceeds the cone flow, check the pressure the piston must overcome before interpreting the peak as a gain at fixed voltage.

### Why is the biggest peak elsewhere?

Eliminate $p=R(u_1+u_2)$ from the first two equations and solve for the sum. Write $a=kL_1$, $b=kL_2$. With $R=Z_c/2$ the result simplifies to

$$
\frac{u_1+u_2}{Q}
=\frac{D_2-D_1}{D_1 D_2+R(C_1D_2+C_2D_1)}
=\frac{\cos b-\cos a}{\cos a\cos b+\tfrac{j}{2}\sin(a+b)}.
$$

Two lengths matter. At the half-wave **difference** the cosines have opposite signs, so the numerator reinforces. But the **sum** controls the imaginary part of the denominator. Near $3c/[2(L_1+L_2)]$ that part passes through zero and the cosine product is small. A modest numerator then produces a large response.

```{code-cell} ipython3
a, b = 2*np.pi*freq*long/c, 2*np.pi*freq*short/c
ratio = (np.cos(b)-np.cos(a))/(np.cos(a)*np.cos(b) + 0.5j*np.sin(a+b))
np.testing.assert_allclose(ratio, (u1+u2)/Q, atol=1e-12)
for fr in [target, 3*c/(2*(long+short))]:
    print(f"{fr:.1f} Hz, mouth flow / cone flow = {abs(sum(junction(fr, long, short))/Q):.2f}")
```

**Try it.** Exchange the two lengths. The mouth magnitude stays the same and its phase flips by half a turn wherever the flow is nonzero. Exchange the paths twice and you recover the original solution.

## Translate the Paraflex layout

The built-in `crates/drevezak-lang/enclosures/paraflex.dvz` uses this loop with extra elements. Trace the node names in the [enclosure editor](../editor/tutorial.md) and make these changes in order.

| In the design | Change to the equations |
|---|---|
| `long_path` | Multiply the four duct matrices in inlet-to-outlet order. The two mirror halves share end pressures and carry equal flows, so each section uses twice one half's area. |
| `cone_chamber` | Some of $Q$ compresses the chamber. Replace the first balance by $C_1 p+D_1 u_1+j\omega C_A(A_1p+B_1u_1)=Q$. |
| `short_path` | Use the bay area after subtracting the driver's displaced volume divided by the bay length. |
| `mouth_zone` and `mouth` | Feed $u_1+u_2$ through the final duct. For its matrix and radiator impedance $Z_r$, use $R\to (A Z_r+B)/(C Z_r+D)$ in the junction equation wherever the denominator is nonzero. |
| `woofer` | Make $Q$ an unknown. Add the [driver equation](cabinet.md#the-driver-as-a-pressure-source) relating the two inlet pressures to voltage and flow. |

For unequal side passages, keep separate flow variables. For more loops, [modified nodal analysis](cabinet.md#solving-modified-nodal-analysis) applies these balances at every node. A connection listed under **Also connected** closes a real acoustic path even when the diagram draws only the tree.
