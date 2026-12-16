# Placing cabinets

How to put cabinets where you want them: by dragging in the front view, or exactly in the **Cabinet** panel. For anyone building a stack, a row or a cardioid-style layout.

## The stack's frame

Positions are measured from the stack's front line, seen from the front:

| Axis | Runs | Zero |
|---|---|---|
| Across (X) | To the right, seen from the front | Anywhere: the first cabinet goes at 0 |
| Up (Y) | Up from the ground | The ground |
| Depth (Z) | Forward, towards the audience | The stack's front line |

A cabinet's position is the bottom-left corner of its box, seen from the front, and its **setback**: how far its frontmost face sits behind the front line.

## The front view

The front view shows the stack as the audience sees it, the ground hatched at the bottom.

- **Drag a cabinet** to move it. Its faces snap flush against, or level with, the other cabinets' edges and the ground, whatever their depths. Each axis snaps on its own.
- **Click a cabinet** to select it; click the background to deselect.
- **Hover a cabinet** for its design, size, placement and filters.
- **Gaps** to the neighbours show in millimetres around the selected cabinet.

What the drawing shows:

| Drawn as | Means |
|---|---|
| Filled dot | An opening facing the front |
| Hollow dot | An opening nearer the cabinet's back: it faces away |
| Dashed outline | A cabinet hidden behind another |
| Pale box, hollow gray dots | A muted cabinet |
| Red dashed outline | A cabinet overlapping another |
| Text in the box | The design's name, then how it is placed (turned round, on its side, set back) and its filters, when they fit |
| Dashed line across | The map's plane: drag its label to set its height |
| Walls and ceiling | In a room: where they cross the stack's front line |

## Keys

With a cabinet selected, and the focus not in a field:

| Key | Does |
|---|---|
| Arrows | Move it 10 mm |
| {kbd}`Shift` + arrows | Move it 100 mm |
| {kbd}`R` / {kbd}`Shift+R` | Turn it a quarter turn clockwise / anticlockwise |
| {kbd}`M` | Mute or unmute it |
| {kbd}`Delete` or {kbd}`Backspace` | Remove it |
| {kbd}`Esc` | Deselect it |

## The Cabinet panel

Click a cabinet for its card on the left, which unfolds if it was folded:

| Field | Sets |
|---|---|
| **Design** | Which design it is a cabinet of |
| **Facing** | **Forward**, or **Backward**: turned round, as the rear cabinet of a cardioid layout |
| **Rotation** | **Upright**, **90°: on its right side**, **180°: upside down** or **270°: on its left side**: quarter turns clockwise as seen from the front. It keeps its centre across and its bottom, so it stays on what it stands on. |
| **Muted** | Gets no signal; it keeps its place |
| **Left edge**, **Bottom** (mm) | Its position across and above the ground |
| **Setback** (mm) | How far its frontmost face sits behind the front line. For a cabinet turned round, that face is its back panel. |
| **Gaps**: **Left**, **Right**, **Below** (mm) | The space to the nearest neighbour at the same depth, or to the ground below. Type a gap to move the cabinet; a dash means nothing is on that side. |
| **Filters** | Its high- and low-pass. See [Filters](filters.md). |

Buttons:
- **Add beside**: a copy, flush against its right side.
- **Add on top**: a copy, on top of it.
- **Delete**: removes it.
- **Same filters on all N … cabinets**: copies its filters to every other cabinet of its design.
- **Unmute all**, when some are muted.

"Overlaps another cabinet" warns that two cabinets share space. The simulation still runs.

## Muting

A muted cabinet keeps its place, its footprint and its snapping, but gets no signal, and the mics' time of flight leaves it out. Its cones and ports still move a little with the others' sound, as a real one's do ([Coupling](map.md#coupling)); with coupling disabled, it is silent. It shows pale in the front view, dashed on the map. Use it to hear what one cabinet adds, or to try a layout with fewer cabinets without losing their places.

## Turning a cabinet round

**Backward** turns a cabinet about its vertical axis: its front faces away from the audience, and its openings (hollow dots) now radiate backwards. Rotation then applies as seen from the stack's front.

drevezak has no delay or polarity per cabinet yet. A cardioid layout's cancellation behind the stack needs both, so the map shows a reversed cabinet's contribution, not a tuned cardioid.
