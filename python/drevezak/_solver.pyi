from collections.abc import Sequence

import numpy as np
import numpy.typing as npt

FloatArray = npt.NDArray[np.float64]
ComplexArray = npt.NDArray[np.complex128]

GROUND: int

class Driver:
    re: float
    le: float
    bl: float
    mms: float
    cms: float
    rms: float
    sd: float
    xmax: float
    p_rated: float
    def __init__(self, *, re: float, le: float, bl: float, mms: float, cms: float, rms: float,
                 sd: float, xmax: float, p_rated: float) -> None: ...
    @staticmethod
    def from_thiele_small(*, fs: float, re: float, le: float, qes: float, qms: float, vas: float,
                          sd: float, xmax: float, p_rated: float, rho: float = 1.205,
                          c: float = 343.0) -> Driver: ...

class Network:
    node_count: int
    def __init__(self, *, rho: float = 1.205, c: float = 343.0) -> None: ...
    def __len__(self) -> int: ...
    def node(self) -> int: ...
    def chamber(self, node: int, volume: float) -> int: ...
    def branch(self, a: int, b: int, *, resistance: float = 0.0, mass: float = 0.0,
               compliance: float | None = None) -> int: ...
    def duct(self, a: int, b: int, area: float, length: float) -> int: ...
    def par(self, a: int, b: int, area_a: float, area_b: float, length: float) -> int: ...
    def radiator(self, node: int, area: float, name: str, count: int = 1, side: float | None = None) -> int: ...
    def driver(self, driver: Driver, front: int, rear: int, count: int = 1) -> int: ...
    def solve(self, freqs: Sequence[float] | FloatArray, eg: float) -> Solution: ...

class Solution:
    freqs: FloatArray
    pressure: ComplexArray
    flow: ComplexArray
    impedance: ComplexArray
    def current(self, element: int) -> ComplexArray: ...
    def excursion(self, element: int) -> FloatArray: ...
    def charts(self) -> Charts: ...

class Charts:
    spl: dict[str, FloatArray]
    power: dict[str, FloatArray]
    phase: FloatArray
    group_delay: FloatArray
    impedance: ComplexArray
    excursion: list[FloatArray]
    air_velocity: dict[str, FloatArray]
    max_spl: dict[str, FloatArray]
