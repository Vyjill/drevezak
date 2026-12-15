# The map

The sound field around the stack, seen from above, at one frequency and one height. For anyone looking for lobes, nulls and coverage.

## Reading it

The stack sits at the top of the map, firing down the screen, its front line dashed. X lines up with the front view above it.

- **Colours** are bands of 3 dB, from red (loud) through gray to blue (quiet). The legend under the map gives each band's level.
- **The top of the scale** is the loudest level found at least 1 m away from every source. Closer than that, a point source's level climbs without bound, so it is left off the scale.
- **Hover** for the level at the pointer, and its position: metres across, and in front of or behind the front line.
- **Footprints** show each cabinet from above, in its design's colour; dashed when muted. **Dots** are the openings. Click a footprint to select its cabinet.
- **Double-click** to put a mic there. See [Mics](mics.md).

Levels are in dB SPL, for each cabinet at its design's drive level, through its filters.

## Controls

Above the map:

| Control | Sets |
|---|---|
| **Frequency** | The frequency shown, 10 Hz to 1 kHz. The slider moves by semitones; ◀ and ▶ step by a third of an octave; or type a value. |
| **Height** | The height of the map's plane above the ground, 0 to 10 m, and under the ceiling in a room. Drag its line in the front view too. Ears are at about 1.2 m seated, 1.7 m standing. |
| **Range** | How far in front of the stack the map reaches, 5 to 200 m; it shows a quarter of that behind. Not in a room: the map then shows the room. |
| Ground menu | What surrounds the stack, below |

## Ground

| Choice | Simulates | Use for |
|---|---|---|
| **Rigid ground** | A hard, flat ground: each source gets its mirror image under it | Outdoors on concrete, asphalt or packed earth. A cabinet on the ground then gives, 1 m in front, the Cabinet tab's SPL. |
| **Free field** | Nothing reflects | The field of the cabinets alone, without the ground's interference |
| **Room (a box)** | A closed room, its walls set in the **Room** panel | Indoors. See [Rooms](room.md). |

Soft grounds (grass, loose earth), whose reflection depends on frequency and angle, are not modelled. At bass frequencies they reflect most of the sound, so **Rigid ground** is the closer choice; expect the real field to differ at grazing angles, far from the stack.

Over a rigid ground, a plane above the ground sees a dip where the direct sound and its reflection arrive half a period apart. Lower the plane to the ground and the dip goes.

## Time and accuracy

- The map is computed on a background thread: coarse while you drag or slide, fine 180 ms after you stop.
- If a computation fails, the map says why, in red.
- What is not simulated: coupling between cabinets, their directivity, shadow and diffraction, air absorption. See [The Stack tab](index.md#what-is-simulated).
