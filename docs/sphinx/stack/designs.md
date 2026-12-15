# Designs

The **Designs** panel lists what can be placed in the stack: each design is one cabinet design, with its driver and drive. For anyone mixing different cabinets in one stack.

## The list

Each design has:
- a **colour**, shared by its cabinets in the front view and their footprints on the map;
- a **name**: type over it to rename it;
- what it is: its type and driver, and how many of its cabinets are placed;
- **Place**, which puts a cabinet of it on the ground, to the right of the others;
- **✕**, which removes the design and all its cabinets.

**The live design**, marked "Live: …", is the Cabinet tab's current design: it follows every change made there. A new project's stack starts with it. The other designs are copies, frozen when they were added.

Up to eight designs. The last one cannot be removed.

## Adding a design

**Add a design…** ({kbd}`Ctrl+P` in the Stack tab) opens the design browser: see [Browsing designs](../cabinet/enclosure.md#browsing-designs) for its tree, search and preview. Its **Add to stack** adds a frozen copy of:

| Design | With |
|---|---|
| **Current design**, under This project | The Cabinet tab's design, as it is now |
| A preset of a built-in type, or of your own | The current driver, drive and losses |
| A snapshot, a private design, or **From a project file…** | Their own driver, drive and losses, unless **Keep the current driver and drive** is ticked |

To change a frozen design, change the Cabinet tab's design to match, then add a new copy; or set the Cabinet tab to it and use the live design.

## Problems

- **"Does not build: …"**: the design has an error, and its cabinets are left out of the map and the mics. **Place** is disabled.
- **"Some openings have no position: put at the front's centre"**: a design of your own whose open ends do not say where they are. The stack puts them at the centre of the cabinet's front. Give them an `at` clause in the enclosure's source: see [Openings in a stack](../editor/language.md#openings-in-a-stack).

## Where openings are

The stack needs to know where each opening sits in its cabinet. The built-in types run in the stack through their versions written in the [enclosure language](../editor/language.md), which place every opening: cones at their drivers, ports and slots at their mouths, lines at their ends. The front view draws them as dots.
