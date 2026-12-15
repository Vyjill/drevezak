# Run drevezak

Where to get drevezak, and where each version keeps your data. For anyone opening it for the first time.

drevezak comes in two forms. They are the same app: same panels, same solver, same project files.

| | Web version | Desktop app |
|---|---|---|
| Runs in | A browser tab | Its own window (Windows, Linux) |
| Install | Nothing | An installer, or build it yourself |
| Your drivers and enclosure types | The browser's local storage | `drivers.json` and `enclosures.json` in the app's data folder |
| Open… and Save | The browser's file picker and downloads | The system's file dialogs |

## The web version

Open <https://vyjill.github.io/drevezak/> in a recent Chrome, Edge, Firefox or Safari. Everything runs in the page: the solver is compiled to WebAssembly, and nothing is sent to a server.

- **Your libraries live in the browser.** Clearing the site's data deletes your drivers and enclosure types. Projects are files: save them to keep them.
- **Save downloads the project.** Each Save writes a new download, named after the project.
- **Leaving with unsaved changes** asks the browser to confirm.

## The desktop app

The desktop app keeps your libraries as files in its data folder:

| System | Data folder |
|---|---|
| Linux | `~/.local/share/org.drevezak.app` |
| Windows | `%APPDATA%\org.drevezak.app` |

- **Installers** for Windows and Linux are built from the project's release tags. They are not signed: Windows SmartScreen warns on the first launch.
- **Building it yourself** needs Node 22, Rust, GNU make, the WebAssembly tools and Python ≥ 3.10 (for this manual). From the repository's root, `make gui` builds the app and `make web` serves the web version locally. The repository's `README.md` lists the prerequisites per system.

## What it needs

- **A window of at least 1100 × 700 pixels.** The desktop app does not shrink below that.
- **WebGL** for the 3D view. Without it, the view says so and everything else works.
- **No network.** Once loaded, neither version needs a connection.

## Next

- [Your first design](first-design.md) walks through a vented box in ten minutes.
- [The window](window.md) names every panel.
