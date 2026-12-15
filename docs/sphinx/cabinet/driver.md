# Drivers

How to choose the driver, enter one from a datasheet, and keep your own library. For anyone simulating a driver other than the built-in ones.

Every cabinet of a project holds the same driver model, as many of them as the enclosure type's **Drivers** parameter says.

## Choosing a driver

The **Driver** panel's menu lists:
- **Built-in**: twelve 15", 18" and 21" drivers, from their datasheets. See [Built-in drivers](../reference/drivers.md).
- **My drivers**: your library, once you have saved or imported some.
- **… (this project)**: the project's own copy, when it matches neither list (a driver edited without saving, or a project from someone else).

Under the menu, a summary: Fs, Qts, Vas, Xmax and the cutout diameter. Hover the menu for the driver's note: where its values come from.

**The project stores the driver's values**, not a reference to the library. Editing or deleting a library driver never changes a saved project.

## Editing a driver

| Button | Opens the editor on |
|---|---|
| **Edit…** | The current driver |
| **New…** | A copy of the current driver, without a name |

The editor takes the datasheet's values:

| Field | Unit | Is |
|---|---|---|
| Fs | Hz | Free-air resonance |
| Re | Ω | Voice-coil DC resistance |
| Le | mH | Voice-coil inductance |
| Qes | | Electrical Q at Fs |
| Qms | | Mechanical Q at Fs |
| Vas | L | Air volume with the compliance of the suspension |
| Sd | cm² | Effective cone area |
| Xmax | mm | Linear excursion, one way |
| Pe | W | Rated power (AES or nominal) |
| Cutout | mm | Front-mount cutout diameter: the cabinets check that it fits the baffle |
| Depth | mm | Mounting depth behind the baffle: checked against the box |
| Displacement | L | Volume the driver takes inside the box: taken from the net volume |
| Note | | Free text: the source, which values are estimated |

Under the fields, the **derived values**, to check against the datasheet: Mms, Bl, Cms, Rms, Qts, Vd (Sd × Xmax) and EBP (Fs / Qes). A value typed in the wrong unit shows up there first, as an implausible Mms or Bl.

Every value must be greater than 0 and the driver needs a name; the editor lists what is missing.

| Button | Does |
|---|---|
| **Use** | Uses the driver in this project only |
| **Use and save** | Also saves it to **My drivers**, replacing a driver of the same name |
| **Cancel** | Closes without changing anything |

:::{tip}
Datasheets measure Thiele-Small parameters at small signal, and manufacturers round them. When a datasheet's Qts, Vas and Sd disagree with its Mms and Bl, trust the measured ones (Fs, Qes, Qms, Vas, Sd): drevezak derives the rest from them exactly.
:::

## Your library

- **Import…** adds the drivers of a `drivers.json` file, such as the prototypes' list or one exported from another machine. Drivers of the same name are replaced.
- **Remove** deletes the selected driver from **My drivers**. It only shows for your own drivers.

Where the library lives: local storage in the web version, `drivers.json` in the app's data folder on the desktop. See [Files and libraries](../reference/files.md#libraries).
