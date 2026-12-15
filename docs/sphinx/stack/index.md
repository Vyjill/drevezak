# The Stack tab

Several cabinets placed together, and the sound field they make: seen from above at one frequency, and charted at mics. For anyone planning a stack or an array, outdoors or in a room.

```{figure} ../_static/screenshots/stack.png
:alt: The Stack tab: designs, cabinet and mics on the left; front view on top; map and mic charts below.

Four cabinets in a row, their field at 63 Hz over a rigid ground, and two mics.
```

## How it goes

1. **Designs**: list what can be placed. The current Cabinet-tab design is there already; add copies of others, built-in types, snapshots or project files. → [Designs](designs.md)
2. **Place** cabinets, then drag them in the front view. Faces snap together; set exact positions, setbacks, facing and rotation in the **Cabinet** panel. → [Placing cabinets](placing.md)
3. **Filter** each cabinet with a high- and a low-pass, as a DSP would. → [Filters](filters.md)
4. **Read the map**: the level all around the stack at one frequency, seen from above, over a rigid ground, in free field or in a room. → [The map](map.md), [Rooms](room.md)
5. **Put mics** where you want the full response: SPL, phase and group delay. → [Mics](mics.md)

Everything is saved in the project, with the Cabinet tab's design.

## What is simulated

- **Each design is solved alone**, as one cabinet, at the drive level it had in the Cabinet tab.
- **Each opening** (cone, port, slot, mouth) **radiates as a point source**, at its place in its cabinet. The sources add up, phase included, at every point of the map and at every mic.
- **The ground** is a mirror: each source gets its image under a rigid ground, so a cabinet on the ground gives, at 1 m in front, the level of the Cabinet tab's SPL chart. Or there is no ground (free field), or a closed room.
- **Filters** shape each cabinet's drive, magnitude and phase.

Left out:
- **Coupling between cabinets.** Exact for direct radiators, where an opening's output does not depend on its neighbours; approximate for horns and large mouths, whose loading changes when they are packed. The Cabinet tab's **Cabinets** count does include it, for identical cabinets packed together.
- **Directivity, shadowing and diffraction.** The cabinets are invisible to the sound: fine while they are small against the wavelength, which is the case for subwoofers.
- **Air absorption**, negligible at bass frequencies.
- **Soft grounds** (grass, loose earth): the ground is rigid, absent, or a room's floor.

See [The stack's sound field](../reference/model.md#the-stacks-sound-field) for the details, and [The stack simulation](../math/stack.md) for every computation, step by step.

## Performance

The map and the mics are computed on background threads, so the window stays responsive. While you drag a slider or a cabinet, the map is computed on a coarse grid; 180 ms after you stop, a fine one replaces it.

```{toctree}
:hidden:

designs
placing
filters
map
room
mics
```
