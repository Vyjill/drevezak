# The mathematics

For anyone who wants to know exactly how a number on screen is computed: to check it, reproduce it, or change the model. Each page is a notebook: formulas, then the NumPy and SciPy code that applies them to a worked example, then the result.

| Page | Answers |
|---|---|
| [The cabinet simulation](cabinet.md) | What each element of the acoustic diagram is, how the network is solved, how each of the Cabinet tab's eight charts follows from the solution |
| [The stack simulation](stack.md) | How the Stack tab places openings, applies the filters, and sums the sources outdoors and in a room, for the map and the mics |
| [Packed cabinets](packing.md) | Why the Cabinet tab's cabinet count and the coupled stack once disagreed for slot designs, and how close they now come |

The [model](../reference/model.md) page says what is simulated and what is not, without the formulas.

## How the notebooks are checked

- Every build of this manual runs them: the plots and numbers are computed, not pasted.
- Their code is independent of drevezak's: NumPy for the algebra, SciPy for the Bessel and Struve functions.
- Each one ends by comparing its results with the app's own, from `docs/sphinx/_generated/math/*.json`. A WASM test, `crates/drevezak-wasm/tests/manual.test.mjs`, writes those files from the same calls the app makes. The build fails if a notebook and the app disagree.

## Running them yourself

The pages are MyST text notebooks, in `docs/sphinx/math/` of the source. Jupyter opens them with the `jupytext` package; they need `numpy`, `scipy` and `matplotlib`, and run from that folder.

```{toctree}
:hidden:

cabinet
stack
packing
```
