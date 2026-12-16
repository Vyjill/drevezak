# Mics

A mic charts the whole response at one spot: SPL, phase and group delay over the frequency range. For anyone comparing seats, or aligning the phase of different cabinets at a listening position.

## Placing mics

- **Double-click the map** to put a mic there.
- **Add a mic** in the **Mics** panel puts one 10 m from the stack (less if the map is smaller): M1 on axis, each next one 30° further round.
- **Drag a mic** on the map to move it.
- **The Mics panel** sets each one exactly: **Across** and **In front**, in metres from the centre of the stack's front line. **✕** removes it.

Mics sit on the map's plane: changing its **Height** moves them all, so the map and the mics always show the same level. Up to eight mics, named M1 to M8; each keeps its colour.

## The charts

Once there is a mic, three charts appear beside the map, one line per mic, over the Cabinet tab's [frequency range](../cabinet/drive.md#frequency-range). A dashed line marks the map's frequency.

| Chart | Shows |
|---|---|
| **SPL at the mics (dB)** | The level at each mic: every opening of every cabinet, through its filters, with the map's ground or room |
| **Phase (°)** | The phase at each mic, less the time sound takes from the nearest opening |
| **Group delay (ms)** | The group delay at each mic, less that same time of flight. Spikes at deep nulls are clipped. |

They open full screen and zoom like the Cabinet tab's charts, and take the same [smoothing](../cabinet/charts.md#smoothing). See [Full screen](../cabinet/charts.md#full-screen).

## Why the time of flight is left out

At 15 m, sound takes about 44 ms to arrive: the raw phase would wrap dozens of times, and the group delay would be mostly travel. drevezak removes the time from the nearest opening still sounding, as a measurement system's delay compensation does.

- The phase between cabinets at one mic is untouched: two cabinets arriving apart still show it.
- Far away and on axis, one cabinet's group delay then equals its Cabinet tab chart.
- In a room, the reflections arrive later than the direct sound and stay in.

## Phase in a room

Above the room's Schroeder frequency (the Room panel gives it), the phase turns faster than the curves' 72 points per octave can follow: the raw phase looks like noise, and the turns it shows, raw or [smoothed](../cabinet/charts.md#smoothing), fall short of the room's. In the default room, from 60 to 120 Hz, it shows 8.5 turns where 8 times the points show 12.7, and still rising. Below that frequency, where the modes stand apart, the count holds to about a turn.

## Typical uses

- **Coverage**: mics at several seats, and compare the SPL curves.
- **Phase alignment**: mute all but one design, note its phase at a mic, then the other; adjust setbacks or filters until they agree around the crossover.
- **Room modes**: one mic, then move it a metre: the dips move with it.
