# Files and libraries

What a project file holds, where drivers and enclosure types are kept, and how private designs work. For anyone sharing designs, backing them up, or moving to another machine.

## Projects

**New**, **Open…**, **Save** and **Save as…** in the **File** menu ({kbd}`Ctrl+N`, {kbd}`Ctrl+O`, {kbd}`Ctrl+S`, {kbd}`Ctrl+Shift+S`). New and Open ask before dropping unsaved changes.

A project file is JSON, named `….drevezak.json` by default. It holds everything on screen:

| Part | Holds |
|---|---|
| Enclosure | The current type, and the values of every type you have touched: switching type and back loses nothing |
| Sources | The source of each of your own types the project uses |
| Driver | The driver's own values, not a reference to a library |
| Drive, losses, range | As set in the left panel |
| Snapshots | Each with its full design, driver included |
| Overlay | Whether the 1 / 2 / 4 / 8 overlay is on |
| Stack | Designs, cabinets and their placements and filters, the map's settings, the room, the mics |

So **a project opens the same anywhere**: it needs neither your driver library nor your enclosure library.

**Versions.** The file carries a format version (3 today). A file from an older drevezak opens, missing parts taking their defaults. A file from a newer one is refused, with a message, rather than opened wrong.

Undo history is not saved.

## Libraries

Your drivers and your enclosure types are libraries, shared by all your projects:

| | Web version | Desktop app |
|---|---|---|
| Drivers | Local storage | `drivers.json` in the data folder |
| Enclosure types | Local storage | `enclosures.json` in the data folder |

Data folder: `~/.local/share/org.drevezak.app` on Linux, `%APPDATA%\org.drevezak.app` on Windows.

- **Drivers**: **Use and save** in the driver editor adds one; **Import…** adds a whole `drivers.json`; **Remove** deletes one. A `drivers.json` is a list of drivers with the keys of the driver editor (`name`, `Fs`, `Re`, `Le`, `Qes`, `Qms`, `Vas`, `Sd`, `Xmax`, `Pe`, `cutout`, `depth`, `displacement`, `note`), in the editor's units.
- **Enclosure types**: **Save** in the enclosure editor adds or replaces one; **Remove**, in the Enclosure panel, deletes one (projects that use it keep their copy).
- **Moving to another machine**: on the desktop, copy the two files. The web version has no export yet: open a project that uses the driver or the type, then **Edit… → Use and save** the driver, and **Edit… → Save** the type.
- **In a browser, clearing the site's data deletes both libraries.** Projects you saved as files are safe.

## Sharing

- **Send the project file.** It carries the driver and the sources of your enclosure types.
- **An enclosure type alone** is its source text: copy it from the editor, and paste it into a new enclosure on the other side.

## Private designs

For project files built from plans you may not publish, such as a designer's drawings shared for personal builds. They stay out of the repository and only your own builds show them.

1. Put the project files (`*.json`, saved by the app) in a folder named `drevezak-private` next to the repository, or set the `DREVEZAK_PRIVATE` environment variable to another folder.
2. Build or run the app from source (`make web` or `make gui`): the **File** menu lists them under **Private designs**, and the Stack tab's **Add a design…** lists them.
3. Choosing one opens it as an untitled project.

- The files are built into that copy of the app: **do not share a build made with them**.
- The published web version and the release installers have none.
- `make web` reloads when a listed file changes; a new file needs a restart.
