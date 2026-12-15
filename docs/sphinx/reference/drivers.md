# Built-in drivers

The drivers that ship with drevezak, and what each Thiele-Small parameter means. For anyone choosing a driver, or entering one from a datasheet.

## Parameters

| Parameter | Unit | Is |
|---|---|---|
| Fs | Hz | Free-air resonance of the cone on its suspension |
| Re | Ω | DC resistance of the voice coil |
| Le | mH | Voice-coil inductance |
| Qes | | Electrical Q at Fs: the motor's damping |
| Qms | | Mechanical Q at Fs: the suspension's losses |
| Qts | | Total Q, Qes · Qms / (Qes + Qms). Derived. |
| Vas | L | The volume of air as stiff as the suspension |
| Sd | cm² | Effective cone area |
| Xmax | mm | Linear excursion, one way |
| Pe | W | Rated power |
| Cutout | mm | Diameter of the baffle hole for front mounting |
| Depth | mm | Mounting depth behind the baffle |
| Displacement | L | Volume the driver takes inside the box |

Derived in the driver editor: **Mms** (moving mass), **Bl** (force factor), **Cms** (suspension compliance), **Rms** (mechanical resistance), **Vd** = Sd × Xmax (displaced volume) and **EBP** = Fs / Qes. EBP below about 50 suits sealed boxes, above about 100 vented ones; in between, either.

## The list

Values are the manufacturers' datasheets, or a published measurement where there is none; estimated values are flagged in the source column.

```{include} ../_generated/drivers.md
```

To add your own, see [Drivers](../cabinet/driver.md#editing-a-driver).
