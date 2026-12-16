# The map

The sound field around the stack, seen from above, at one frequency and one height. For anyone looking for lobes, nulls and coverage.

## Reading it

The stack sits at the top of the map, firing down the screen, its front line dashed. X lines up with the front view above it.

- **Colours** are bands of 3 dB, from red (loud) through gray to blue (quiet). The legend under the map gives each band's level.
- **The scale holds still**: moving the frequency or the height does not move it, so a colour is the same level everywhere, and a quiet frequency shows as a bluer map. It changes when the stack does: cabinets, designs, filters, ground or room.
- **The top of the scale**, red, is the loudest the stack gets at least 1 m away from every source, over every frequency from 10 Hz to 1 kHz (by sixths of an octave), on the ground and at the openings' heights. Closer than 1 m, a point source's level climbs without bound, so it is left off the scale. Twelve 3 dB bands go down to blue; anything quieter is the last blue, anything louder (a peak between the frequencies sampled) the first red.
- **Right after a change**, the scale takes about a second to follow (it is computed in the background); until the first one comes, each map sets its own top.
- **Hover** for the level at the pointer, and its position: metres across, and in front of or behind the front line.
- **Footprints** show each cabinet from above, in its design's colour; dashed when muted. **Dots** are the openings. Click a footprint to select its cabinet.
- **Double-click** to put a mic there. See [Mics](mics.md).

Levels are in dB SPL, for each cabinet at its design's drive level, through its filters.

## Controls

Above the map:

| Control | Sets |
|---|---|
| **Frequency** | The frequency shown, 10 Hz to 1 kHz. The slider moves by semitones; ◀ and ▶ step by a third of an octave; or type a value. |
| **Height** | The height of the map's plane above the ground, 0 to 10 m, and under the ceiling in a room; the mics sit on it. Drag its line in the front view too. Ears are at about 1.2 m seated, 1.7 m standing. |
| **Range** | How far in front of the stack the map reaches, 5 to 200 m; it shows a quarter of that behind. Not in a room: the map then shows the room. |
| Ground menu | What surrounds the stack, below |
| **Map** / **3D** | The map from above, or the same field in 3D, below |

## In 3D

```{figure} ../_static/screenshots/stack-3d.png
:alt: The 3D view: four cabinets on the ground, two mics on stems, the map's plane coloured by the field around them.

The 3D view of the same stack: the map's plane at 1.2 m, the mics on it.
```

**3D**, at the right of the controls, shows the stack in space: the same field and controls, seen from any side.

- **Cabinets** are their designs' models, as the Cabinet tab's 3D view draws them, but closed: vents and mouths are openings, and each driver's front is a black disc. Each is outlined in its design's colour. A muted cabinet is see-through, its inside showing; the selected one glows, outlined in black (white in dark mode).
- **The map's plane** carries the map's colours, at the **Height** set above. The cabinets and mics show through it.
- **Mics** are balls on stems, at the plane's height.
- **The ground** is a grid, and a floor over a rigid ground; in a room, its walls are drawn as edges.

| Gesture | Does |
|---|---|
| Drag | Turns the view round the stack |
| Right-drag | Moves the view |
| Wheel | Zooms towards the pointer |
| Click a cabinet | Selects it |
| Double-click | Frames everything again: the stack and the mics, or the room |

The view keeps its angle while you change the stack; it frames everything again when the stack goes into a room or comes out. Mics and the room move only on the map.

## Ground

| Choice | Simulates | Use for |
|---|---|---|
| **Rigid ground** | A hard, flat ground: each source gets its mirror image under it | Outdoors on concrete, asphalt or packed earth. A centred ground mic 10 m ahead gives the same layout’s Cabinet SPL minus 20 dB. |
| **Free field** | Nothing reflects | The field of the cabinets alone, without the ground's interference |
| **Room (a box)** | A closed room, its walls set in the **Room** panel | Indoors. See [Rooms](room.md). |

Soft grounds (grass, loose earth), whose reflection depends on frequency and angle, are not modelled. At bass frequencies they reflect most of the sound, so **Rigid ground** is the closer choice; expect the real field to differ at grazing angles, far from the stack.

Over a rigid ground, a plane above the ground sees a dip where the direct sound and its reflection arrive half a period apart. Lower the plane to the ground and the dip goes.

## Coupling

The cabinets are solved together: the air in front of each opening is pushed by every other opening, and pushes back on its flow. This holds for the map and the mics, outdoors and in a room.

To see what the neighbours do, check **Disable coupling** in the [debug options](../reference/troubleshooting.md#debug-options) (the **debug** link at the toolbar's right end). Each cabinet is then solved alone with isolated piston loads.

| | Coupled (the default) | Disable coupling checked |
|---|---|---|
| Each opening's load | Its own, plus every other opening's (same cabinet or not), every image in the ground, and in a room the walls' and ceiling's reflections. Openings of one face, packed cabinets' included, add the air mass between them as pistons in a common flange, which a face standing on the ground shares with its image | A flanged piston in half-space, alone |
| Filters | Shape each cabinet's drive | Shape each cabinet's output |
| A muted cabinet | Gets no signal, but its cones and ports still move with the others' sound | Silent |

The largest change coupling makes, for four cabinets of each type's default preset side by side on the ground, measured on the ground 10 m ahead:

| Type | 20–120 Hz | 120–500 Hz |
|---|---|---|
| Sealed | 0.4 dB | 0.5 dB |
| Vented | 1.0 dB | 3.4 dB |
| 4th- and 6th-order bandpass | 2.5 to 3.1 dB | 0.8 to 1.4 dB |
| Rear-loaded and tapped horns, paraflex, X1, mirrored X1, MTB, F1 | 0.9 to 4.9 dB | 5.1 to 13.7 dB |

- **The ground** gives a good part of it below 120 Hz: in free field the change is 0.3 to 0.6 times as large.
- **The largest values** sit at the bottom of deep dips, which coupling deepens or shifts a little.
- **In a room** the walls and the ceiling load the openings too: in [the stack simulation's example](../math/stack.md#coupling-in-a-room), four vented boxes change about twice as much as outdoors.

The model behind it, step by step: [The stack simulation](../math/stack.md#coupling-the-openings-load-each-other).

## Time and accuracy

- The map is computed on a background thread: coarse while you drag or slide, fine 180 ms after you stop.
- If a computation fails, the map says why, in red.
- What is not simulated: the cabinets' faces as baffles for the sound sent out (only for the air mass between openings of one face), their directivity, shadow and diffraction, air absorption. See [The Stack tab](index.md#what-is-simulated).
