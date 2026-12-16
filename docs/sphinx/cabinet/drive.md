# Drive, range and losses

How hard the cabinets are driven, how many there are, which frequencies are charted, and which losses are simulated. For anyone reading levels off the charts, or comparing with another simulator.

## Drive

| Control | Sets |
|---|---|
| **Level**, in **V rms** | The voltage at each cabinet's terminals. 2.83 V is 1 W into 8 Ω, the datasheet sensitivity condition. |
| **Level**, in **W into Re** | Power into the DC resistance of one cabinet's drivers in parallel. drevezak converts it to volts: V = √(P · Re / n), n drivers per cabinet. Use the driver's rated power to see the cabinet's limits. |
| **Cabinets** | 1, 2, 4, 8 or 16 identical cabinets, packed together, each driven at this level |

The read-outs show both forms: "Drive per cabinet: 2.83 V, 1.7 W into Re".

**Several cabinets** are simulated as one big cabinet with n times the drivers, volumes and openings, so each cabinet's air loads the others, as when they are packed together.
- The charts show the whole array: SPL rises by 6 dB per doubling at low frequencies, where the cabinets couple.
- The impedance chart is one cabinet's, as one amplifier channel per cabinet sees it.
- Slots and mouths that span a cabinet's whole width join with their neighbours into one larger opening. Their tuning drops a little as the array grows: the read-outs give the array's tunings.

See [Arrays of cabinets](../reference/model.md#arrays-of-cabinets) for how the array is built.

**Overlay 1 / 2 / 4 / 8 cabinets on SPL** draws the SPL of those four counts on the SPL chart, in grays, to see how the array gains with size. See [Snapshots and the overlay](compare.md).

## Frequency range

**Range (Hz)** sets the charts' frequencies: type both ends, or drag the two thumbs of the slider under them.

- From 1 Hz to 20 kHz, at least an octave wide. If the two ends come closer than that, the one you did not move gives way.
- The slider stops at round values (1, 1.2, 1.5, 2, 2.5, 3, 4, 5, 6, 8 × 10ⁿ); typed values can be anything.
- Curves have 72 points per octave, so a wide range costs a little more time per update.

The default is 10 to 500 Hz. The model is meant for the bass: above a few hundred hertz it leaves out what dominates there. See [Limits](../reference/model.md#limits).

The Stack tab's mics use the same range.

## Losses

A real box leaks and its ports lose energy. drevezak follows Small's definitions: each loss is a Q, the ratio of stored to lost energy at the chamber's tuning. Lower is lossier.

The **Losses** card closes the **Parameters** group: like the dimensions, they describe how the cabinet is built.

| Loss | Default | Range | Simulated as |
|---|---|---|---|
| **Leakage** (Ql) | 7 | 1–50 | A resistance from each vented chamber to the outside air |
| **Vent loss** (Qp) | 100 | 5–500 | A resistance in series with each vent |

- Untick a loss to leave it out; ticking it again restores its default.
- Ql = 7 is the typical measured value; WinISD defaults to 10, so drevezak's peaks come out slightly lower out of the box. Qp = 100 is a good port.
- **Sealed chambers get no leakage**: they are airtight by design. Chambers simulated as tapered segments (the cone chambers of the mirrored double X1 and the MTB) get none either.
- The acoustic diagram shows each loss as a resistor labelled with its Q.

See [Losses](../reference/model.md#losses) for the formulas and how the horn and paraflex types place theirs.
