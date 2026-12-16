# Filters

Each cabinet has a high-pass and a low-pass, as a DSP puts before an amplifier channel. For anyone checking a crossover, protecting cones below the tuning, or aligning the phase of different cabinets.

## Setting a filter

```{figure} ../_static/screenshots/stack-filters.png
:alt: The Stack tab, the first of four cabinets selected, its Cabinet panel showing a 24 dB/oct Butterworth high-pass at 35 Hz and a 24 dB/oct Linkwitz-Riley low-pass at 90 Hz.

The same filters on all four cabinets: the mics' SPL now rolls off on both sides.
```

In the selected cabinet's panel, under **Filters**:

| Field | Sets |
|---|---|
| **High-pass** | Off, or a slope, then its corner frequency (Hz). Switching it on starts at 30 Hz. |
| **Low-pass** | Off, or a slope, then its corner frequency (Hz). Switching it on starts at 100 Hz. |

Slopes:

| Family | Slopes (dB/octave) | At the corner | Use |
|---|---|---|---|
| Linkwitz–Riley (LR) | 12, 24, 36, 48 | −6 dB | Crossovers: a high- and a low-pass at the same corner sum flat |
| Butterworth (BW) | 6, 12, 18, 24, 36, 48 | −3 dB | Protection high-passes, flattest passband |

**Same filters on all N … cabinets** copies the selected cabinet's filters to the other cabinets of its design.

The front view shows each cabinet's filters in its box when they fit ("HP LR24 30 Hz · LP BW12 100 Hz"), or else its passband ("30–100 Hz"); hover a cabinet for its filters.

## What they do

- **Magnitude and phase.** A filter multiplies the cabinet's openings' outputs by its response, phase rotation included. The map and the mics hear both.
- **Exact.** The cabinet is linear, so filtering its drive is the same as filtering what it radiates: no new solve is needed.
- **Analog prototypes.** At bass frequencies, a 48 kHz DSP's filter has the same response as its analog prototype.
- **Not in the Cabinet tab.** The Cabinet tab's charts show the unfiltered cabinet; filters belong to the cabinets placed in the stack.

Each cabinet still plays at its design's drive level: the filter only shapes it. Select a cabinet to check its loaded excursion and impedance. Cabinet shows vent speed for the unfiltered array.

drevezak has no delay, polarity, gain or parametric EQ per cabinet yet.
