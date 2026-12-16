# The mathematics

Start with the first three notebooks to learn how a cone drives a box, how ducts carry sound and how sources interfere. The remaining three reproduce the app's calculations in Python so you can check a result or change the model.

| Page | Answers |
|---|---|
| [Build a sealed-box simulator](first.md) | Predict resonance, plot speed, impedance and SPL, then solve the same equations as a network |
| [Join two ducts at one mouth](paths.md) | Derive the transfer matrix, solve a split path and trace the loop in the Paraflex design |
| [Steer two sources](array.md) | Choose spacing and delay for rear cancellation and see how distance changes the result |
| [The cabinet simulation](cabinet.md) | What each element of the acoustic diagram is, how the network is solved, how to derive the eight isolated network curves |
| [The stack simulation](stack.md) | How the Stack tab places openings, applies the filters, and sums the sources outdoors and in a room, for the map and the mics |
| [Packed cabinets](packing.md) | How to reproduce Cabinet in Stack and verify agreement for every built-in layout |

The [model](../reference/model.md) page says what is simulated and what is not, without the formulas.

## Experiments to try

| Change one thing | Predict the result before running the cell |
|---|---|
| [Halve the box volume](first.md#predict-the-resonance-before-solving) | How far does the resonance move? |
| [Swap the paths](paths.md#read-the-result) | Which changes, the level or the phase? |
| [Move away from the array](array.md#test-a-real-listening-distance) | Does the rear null get deeper? |
| [Mute three cabinets](stack.md#drive-one-cabinet-and-listen-to-all-four) | Which openings still move? |
| [Put a mic on the ground](stack.md#does-the-ground-always-add-6-db) | When does pressure double? |
| [Move a mic across a room](stack.md#find-a-missing-resonance) | Where does the first axial mode disappear? |

## How the notebooks are checked

- Every build of this manual runs them: the plots and numbers are computed, not pasted.
- Their code is independent of drevezak's: NumPy for the algebra, SciPy for the Bessel and Struve functions.
- The sealed box checks power balance and two independent solutions. The ducts check symmetry and power transfer. The array checks cancellation and finite-distance residuals.
- Each of the last three notebooks ends by comparing its results with the app's own, from `docs/sphinx/_generated/math/*.json`. A WASM test, `crates/drevezak-wasm/tests/manual.test.mjs`, writes those files from the same calls the app makes. The build fails if a notebook and the app disagree.

## Running them yourself

The pages are MyST text notebooks, in `docs/sphinx/math/` of the source. Jupyter opens them with the `jupytext` package; they need `numpy`, `scipy` and `matplotlib`, and run from that folder.

```{toctree}
:hidden:

first
paths
array
cabinet
stack
packing
```
