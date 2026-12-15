# Rooms

A closed rectangular room around the stack, with an absorption coefficient for each surface. For anyone checking how a club, a hall or a living room shapes the bass.

Choose **Room (a box)** in the map's ground menu: the **Room** panel appears on the left, and the map shows the room's floor plan.

```{figure} ../_static/screenshots/stack-room.png
:alt: The Stack tab with Room (a box): the Room panel on the left, the room's floor plan on the map, and ragged mic responses.

The same stack in a 16 × 20 × 6 m room: the modes break the map into patches and the mics' curves into peaks and dips.
```

## The room's walls

The walls are set in metres from the stack's front line, along the room's own axes:

| Field | Is |
|---|---|
| **Left wall**, **Right wall** | Across; the left one usually negative |
| **Front wall** | The wall behind the stack: negative, from its front line |
| **Back wall** | The far wall, in front of the stack |
| **Height** | Floor to ceiling |
| **Rotation** (°) | Turns the room, clockwise seen from above |

The default room is 16 × 20 m, 6 m high, its front wall 2 m behind the stack. Every side must stay between 1 and 300 m.

On the map:
- **Drag the walls** to move the room around the stack.
- **Drag the round handle** by the back wall to turn it ({kbd}`Shift`: by 15°).

Turning the room turns it about the stack's centre: the stack keeps its place in the room and faces another way, into a corner or along a side wall.

**Centre on the stack** moves the side walls so that the stack is halfway between them.

## Absorption

Each surface (floor, ceiling, front, back, left and right walls) has an **absorption coefficient**, from 0 (it reflects everything) to 1 (it reflects nothing), at bass frequencies.

| Surface | Typical bass coefficient |
|---|---|
| Concrete, brick, tiles | 0.01 to 0.03 |
| Wooden floor on joists | about 0.15 |
| Plasterboard on studs | 0.1 to 0.3 |
| Heavy curtains, thin absorbers | 0.05 to 0.15: they hardly work in the bass |

These are rough values from the literature; a datasheet or a measurement does better. The defaults are 0.02 for the floor and 0.15 elsewhere.

The model holds for fairly hard surfaces, up to about 0.3; above, the panel warns that the damping gets approximate. The coefficients do not depend on frequency.

Under the fields, the panel gives:
- the room's **volume**;
- its **reverberation time**, from Sabine's formula;
- its **Schroeder frequency**: below it, single modes dominate, and the response at a seat swings by 10 dB or more from one frequency to the next.

## What to expect

- **Deep, narrow dips and peaks** on the mics' charts: the room's modes. They move with the mic, not only with the stack.
- **Cabinets must be inside the room**: with one outside, the map fails and says why. A mic outside is named, and left out until you move it in.
- **Phase and group delay** at a mic still leave out only the direct sound's time of flight, from the nearest opening: the reflections stay in.

See [Rooms in the model](../reference/model.md#rooms) for how the room is solved.
