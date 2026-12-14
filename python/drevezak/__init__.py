"""drevezak: loudspeaker-cabinet simulator, Python bindings for scripting and tests.

The solver is native code (Rust, crate drevezak-core) exposed as `drevezak._solver`.
Build a `Network` of nodes and elements, `solve()` it over a frequency list, then read
the `Solution` or its `charts()`. SI units, except in `Charts`.
"""
from ._solver import GROUND, Charts, Driver, Network, Solution

__all__ = ["GROUND", "Charts", "Driver", "Network", "Solution"]
