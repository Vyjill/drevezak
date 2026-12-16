-- Gives .dvz files a loudspeaker icon (nf-md-speaker, a Nerd Font v3 glyph) when
-- nvim-web-devicons is installed.
local ok, devicons = pcall(require, "nvim-web-devicons")
if not ok then
  return
end
devicons.set_icon({ dvz = { icon = "󰓃", color = "#519ced", cterm_color = "75", name = "Drevezak" } })
devicons.set_icon_by_filetype({ dvz = "dvz" })
