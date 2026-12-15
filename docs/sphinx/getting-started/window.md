# The window

What each part of the window is called and what it does, with links to the pages that cover it. For finding your way around.

```{figure} ../_static/screenshots/cabinet.png
:alt: The Cabinet tab: toolbar at the top, controls on the left, section and acoustic diagram, read-outs, then eight charts.

The Cabinet tab, on a vented box.
```

## Toolbar

From left to right:

| Control | Does | More |
|---|---|---|
| **Cabinet** / **Stack** | Switches between designing one cabinet and placing several together | [Stack tab](../stack/index.md) |
| **Enclosure** | The enclosure type: built-in types, then yours under "Yours" | [Enclosure types](../enclosures/index.md) |
| **New enclosure…** | Opens the editor on a new type, from a template | [Enclosure editor](../editor/index.md) |
| **Edit enclosure…** | Opens the editor on the current type, if it is one of yours | |
| **Load preset…** | Sets every parameter of the type to a named preset | [Parameters and presets](../cabinet/enclosure.md#parameters-and-presets) |
| **New**, **Open…**, **Save**, **Save as…** | Project files | [Files and libraries](../reference/files.md) |
| **Private designs…** | Only in builds that have a private folder | [Private designs](../reference/files.md#private-designs) |
| **Undo**, **Redo** | Every change, up to 200 steps back | [Keyboard and mouse](../reference/shortcuts.md) |
| File name | The project's file, "Untitled" before the first save; • marks unsaved changes | |
| **Documentation** | Opens this manual inside the app | |
| **Help** | A one-page summary, and the licences | |

The enclosure controls only show on the Cabinet tab.

## Cabinet tab

**Left panel**, top to bottom:
- the enclosure type's description;
- **Driver**: the driver in every cabinet ([Drivers](../cabinet/driver.md));
- the type's parameters, by group ([Parameters](../cabinet/enclosure.md));
- **Drive** and **Losses**: how hard it is driven, how many cabinets, the frequency range, Small's losses ([Drive, range and losses](../cabinet/drive.md));
- **Comparison**: snapshots ([Snapshots](../cabinet/compare.md)).

**Main area:**
- **Section**, top left: the cabinet drawn to scale, with drag handles ([Section](../cabinet/enclosure.md#the-section-and-its-handles)).
- **Acoustic diagram** or **3D**, top right: what the solver gets, or the cabinet in volume ([Views](../cabinet/views.md)).
- **Read-outs and warnings**, across the middle ([Read-outs](../cabinet/enclosure.md#read-outs-and-warnings)).
- **Charts**, at the bottom: eight response charts ([Charts](../cabinet/charts.md)).

## Stack tab

```{figure} ../_static/screenshots/stack.png
:alt: The Stack tab: designs, cabinet and mics on the left; front view on top; map and mic charts below.

The Stack tab: four cabinets in a row, their sound field at 63 Hz, and two mics.
```

**Left panel:** **Designs** (what can be placed), **Cabinet** (the selected cabinet, exactly), **Mics**, and **Room** when the stack is in a room.

**Main area:** the front view, where cabinets are dragged; the map of the sound field seen from above; the mics' charts once there are mics. See [The Stack tab](../stack/index.md).

## Dialogs

- **The enclosure editor** covers most of the window: code on the left, a live preview on the right ([Enclosure editor](../editor/index.md)).
- **The driver editor** opens from **Edit…** or **New…** in the Driver panel ([Drivers](../cabinet/driver.md#editing-a-driver)).
- **Documentation** and **Help** close with {kbd}`Esc` or their **Close** button.

## Light and dark

The app, its charts and this manual follow the system's light or dark setting. The manual also has its own switch, at the top of each page.
