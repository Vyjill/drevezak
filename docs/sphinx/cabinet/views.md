# Section, diagram and 3D

The three views of a cabinet, and how they light each other up. For anyone checking what the solver actually simulates, or how the cabinet goes together.

## Acoustic diagram

The **Acoustic diagram** tab, top right, draws the network the solver gets, element by element, as Hornresp draws its schematics. It is generated from that network, so it always shows what is simulated, for every type, yours included.

- **The driver sits in the middle**: its front (cone) side branches to the left, its rear (magnet) side to the right.
- **Series elements** (ducts, tapered segments, vent losses, passive-radiator membranes) run along the wires; **shunt elements** (chambers, leakage, radiating openings) hang below their node.
- **Labels** give each element's name and live value: 118 L, 200 cm² × 30 cm, Ql 7.
- **Hover an element** for what its model is.

| Symbol | Element | Model |
|---|---|---|
| Box | Chamber | A lumped volume of air: one pressure inside, no standing waves |
| Narrow tube | Duct | A lossless tube solved exactly, so its pipe resonances show |
| Tapered trapezoid | Par segment | A tube whose area changes linearly along its length (a 2D wedge), solved exactly |
| Open end with an arrow | Radiator | An opening radiating into half-space, as a flanged piston of the same area: a circle, or a rectangle for a slot or a mouth |
| Resistor | Resistance | A loss: leakage, or a vent loss |
| Membrane | Membrane | Mass, compliance and resistance in series: a passive radiator |

A network that is not a tree from the driver (a user type with a loop) lists the extra connections under the drawing, as "Also connected: …". See [The model](../reference/model.md) for each element's physics.

## 3D view

```{figure} ../_static/screenshots/views.png
:alt: The section of a folded rear-loaded horn, its first chamber hovered, beside the 3D view with the same chamber lit.

The rear-loaded horn: hovering its chamber in the section lights it in the 3D view too.
```

The **3D** tab extrudes the section along the cabinet's width: panels and walls become slabs of their real thickness, ports translucent volumes, drivers a basket and a magnet behind a black disc, their front. The near side panel is left off, so the inside shows. A section drawn from above, as the paraflex's, is stood up.

| Mouse | Does |
|---|---|
| Left drag | Turns the view |
| Right drag | Moves the view |
| Wheel | Zooms |

The view keeps its angle while you change the design, and reframes when you change the enclosure type. It needs WebGL; without it, it says so.

## Linked views

The section, the diagram and the 3D view name the cabinet's parts the same way: each chamber, vent, line and driver is one part.

- **Hover a part in the section** to light up the elements that simulate it in the diagram, and its shape in the 3D view. The other parts dim.
- **Hover an element in the diagram** for the reverse: its part lights up in the section and in 3D.

A vent's leakage belongs to its chamber; its vent loss, duct and radiator to the vent.

In the [enclosure editor](../editor/index.md), the declaration under the cursor lights up the same way, and a click on a part jumps to its declaration.

## Full screen and images

The button in a view's top-right corner opens it over the main area, as for the [charts](charts.md#full-screen); the controls on the left stay usable. There:
- **Save PNG** saves what the view shows, its title on top, at twice the screen's resolution. In 3D, the angle you left it at.
- **Close**, or {kbd}`Esc`, goes back.
