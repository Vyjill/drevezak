# Neovim support for `.dvz`

For anyone editing drevezak's enclosure files in Neovim: the built-in types and templates in `crates/drevezak-lang/`, or a type of your own before you paste it into the app's editor (the app does not open `.dvz` files yet). Tested with Neovim 0.13.

| File | Does |
|---|---|
| `ftdetect/dvz.lua` | Gives `*.dvz` files the `dvz` file type |
| `ftplugin/dvz.lua` | `#` comments (so `gc` works), `##` doc comments, two-space indents |
| `syntax/dvz.lua` | Highlighting, coloured as the app's editor colours it |
| `lua/drevezak/words.lua` | The language's word lists, generated: do not edit |
| `plugin/drevezak.lua` | A loudspeaker icon, through nvim-web-devicons |

## Install

With lazy.nvim, load it at startup (not on `ft = "dvz"`), so that file explorers show the icon before any `.dvz` file is open:

```lua
{ dir = "/path/to/drevezak/editors/nvim" },
```

Without a plugin manager, in `init.lua`:

```lua
vim.opt.runtimepath:prepend("/path/to/drevezak/editors/nvim")
```

## The icon

- **Needs** nvim-web-devicons and a Nerd Font v3: the glyph is `nf-md-speaker` (U+F04C3). Without nvim-web-devicons the plugin skips it.
- **With devicons' `strict = true`**, an icon a plugin sets is not found by extension. Give it in your devicons setup instead:
  ```lua
  override_by_extension = { dvz = { icon = "󰓃", color = "#519ced", cterm_color = "75", name = "Drevezak" } },
  ```

## Highlighting

As the app's editor, and as the language's lexer reads the file:
- **Declarations** (`param`, `chamber`, `readout`…) only at column 0; the same word indented is a clause or a built-in.
- **Units** only right after a number: `150 L`, `2cm2`, `25 %`.
- **`##` doc comments** only at column 0; elsewhere `##` starts a plain comment.
- **Strings** end at the end of their line, closed or not. Their `{…}` values are coloured as code, with their format (`:.1`).

Each group links to a standard one, so any colour scheme colours it. To change one, set it in your config:

```lua
vim.api.nvim_set_hl(0, "dvzUnit", { link = "Special" })
```

| Group | Links to | Group | Links to |
|---|---|---|---|
| `dvzDeclaration` | `Keyword` | `dvzString` | `String` |
| `dvzWord` (clauses) | `Statement` | `dvzEscape` | `SpecialChar` |
| `dvzBuiltin` | `Function` | `dvzBrace` (`{` `}` in strings) | `Special` |
| `dvzBoolean` | `Boolean` | `dvzFormat` (`:.1`) | `SpecialChar` |
| `dvzNumber` | `Number` | `dvzComment` | `Comment` |
| `dvzUnit` | `Type` | `dvzDocComment` | `SpecialComment` |
| `dvzOperator` | `Operator` | `dvzTodo` | `Todo` |

## Changing it

- **The word lists** come from `crates/drevezak-lang/src/docs.rs`. `cargo test -p drevezak-lang` rewrites `lua/drevezak/words.lua` when it is stale and fails: commit the new file.
- **The rules** mirror the app's highlighter (`app/src/lib/editor.ts`) and the manual's (`_dvz_lexer` in `docs/sphinx/conf.py`): change the three together.
- **To check a change**, open a file in a clean Neovim and run `:Inspect` over a token:
  ```sh
  nvim --clean --cmd "set rtp^=editors/nvim" crates/drevezak-lang/enclosures/x1.dvz
  ```
