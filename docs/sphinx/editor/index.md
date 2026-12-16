# The enclosure editor

Write your own enclosure type in drevezak's description language, with a live preview. For anyone whose cabinet is not one of the built-in types.

```{figure} ../_static/screenshots/editor.png
:alt: The enclosure editor: code on the left, section, 3D view and acoustic diagram on the right.

The editor on the slot-vented template, the cursor in the vent's declaration: the vent lights up in every view.
```

## Opening it

| In the Enclosure panel | Opens |
|---|---|
| **New…** | A new type, starting from the sealed-box template |
| **Edit…** | The current type, when it is one of yours |
| **Edit a copy…** | On a built-in type: a new type of yours, the built-in type written in the language, with the current values. Its id and name get "copy" (`vented_copy`, "Copy of Vented (bass reflex)"): change them before saving if you like |

A new enclosure can start from any of these, with **Start from…**:
- three templates: **Sealed box**, **Vented box, round ports**, **Slot-vented box**;
- every built-in type, as **Built-in: …**: the same type, written in the language. Give it an id of its own before saving.

## The window

**Left: the code**, with its errors under it. Each error names its line and column: click it to jump there. Errors also show in the text, underlined.

**Right: the preview**, built with the project's driver, drive and losses:
- the section (its handles do not drag here);
- the 3D view;
- the acoustic diagram;
- the read-outs and warnings.

The preview rebuilds 150 ms after you stop typing. While the code has errors, it keeps the last good build, faded.

**Linked parts.** The declaration under the cursor lights up its part in the section, the 3D view and the diagram. Hover a part in the preview to mark its declaration; click it to jump there.

## Help while typing

| Feature | How |
|---|---|
| **Completions** | Come as you type a name, after a `.` (fields), after a number (units), after `from`, `to`, `at`, `front`, `rear` (nodes) and `moves` (parameters). {kbd}`Ctrl+Space` asks anywhere. {kbd}`Tab` or {kbd}`Enter` accepts. |
| **Argument hints** | Typing `(` or `,` in a call shows the function's arguments, the current one stressed. {kbd}`Ctrl+Shift+Space` reopens them, {kbd}`Esc` closes them. |
| **Hover** | Over a name: its declaration, its `##` doc and its current value. Over a built-in, a keyword, a clause, a field or a unit: its documentation. |
| **Search** | {kbd}`Ctrl+F` |
| **Undo**, **redo** | {kbd}`Ctrl+Z`, {kbd}`Ctrl+Shift+Z`, inside the editor |

Everything hover shows is also in the [language reference](reference.md).

## Saving

**Save** ({kbd}`Ctrl+S`) checks the code, then:
1. adds the type to your library, which the **Enclosure** menu lists under **Yours**;
2. copies its source into the project;
3. switches the project to it, as one undo step.

The editor stays open, so you can save, look at the charts behind, and go on.

- **The id** is the word after `enclosure` on the second line. It cannot be a built-in type's id: the editor says so in red and refuses to save.
- **Saving a new type over an id of yours** replaces that type in your library; the editor warns before you save.
- **Close** ({kbd}`Esc`) asks before dropping unsaved text.

## Where your types live

- **In the project**: a project file carries the source of every type it uses, so it opens on another machine, or after you delete the type from your library.
- **In your library**: local storage in the web version, `enclosures.json` in the app's data folder on the desktop.
- When you choose a library type in the **Enclosure** panel, its source is copied into the project. From then on the project's copy wins: edit it with **Edit…**.

See [Files and libraries](../reference/files.md).

## In another editor

The app does not open `.dvz` files from disk yet: copy your text into the editor. For Neovim, the `editors/nvim` folder of the source repository adds the `.dvz` file type, highlighting coloured as here, and a loudspeaker icon; its README says how to install it.

## Next

- [Tutorial](tutorial.md): the slot-vented template, line by line, then three changes.
- [Language guide](language.md): everything the language does, by topic.
- [Language reference](reference.md): every keyword, clause, field, function and unit.

```{toctree}
:hidden:

tutorial
language
reference
```
