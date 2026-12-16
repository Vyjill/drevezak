-- Syntax of drevezak's enclosure language (.dvz), coloured as the app's editor colours it:
-- declarations at column 0, clause words, built-ins, numbers and the unit after them, strings
-- and their {…} values, `#` comments and `##` doc comments. The word lists come from
-- `drevezak.words`, which the language's tests generate. Like the language's lexer, nothing
-- spans lines: an unclosed string stops at the end of its line.
if vim.b.current_syntax then
  return
end

local w = require("drevezak.words")

--- Returns a Vim regex matching any of `list`, as whole words.
local function any(list)
  return [[\<\%(]] .. table.concat(list, [[\|]]) .. [[\)\>]]
end

local units = vim.tbl_filter(function(u)
  return u ~= "%"
end, w.units)

-- Matches starting at the same column: the one defined last wins. So words beat built-ins
-- (`area`, `length`), true and false beat words, and a declaration beats both at column 0.
local rules = {
  "syntax cluster dvzExpr contains=dvzNumber,dvzBuiltin,dvzWord,dvzBoolean,dvzOperator,dvzValue",
  ("syntax match dvzBuiltin /%s/"):format(any(w.builtins)),
  ("syntax match dvzWord /%s/"):format(any(w.words)),
  [[syntax match dvzBoolean /\<\%(true\|false\)\>/]],
  ("syntax match dvzDeclaration /^%s/"):format(any(w.declarations):sub(3)),
  [[syntax match dvzNumber /\<\d\+\%(\.\d\+\)\=\%([eE][+-]\=\d\+\)\=/ nextgroup=dvzUnit skipwhite]],
  ("syntax match dvzUnit /%s\\|%%/ contained"):format(any(units):sub(3)),
  [[syntax match dvzOperator /->\|\*\*\|\.\.\|[-+*/<>=!]=\=/]],
  [[syntax region dvzString start=/"/ skip=/\\./ end=/"/ end=/$/ keepend contains=dvzEscape,dvzValue,@Spell]],
  [[syntax match dvzEscape /\\./ contained]],
  [[syntax region dvzValue matchgroup=dvzBrace start=/{/ end=/}/ contained contains=@dvzExpr,dvzFormat]],
  [[syntax match dvzFormat /:[^}]*\ze}/ contained]],
  [[syntax keyword dvzTodo TODO FIXME XXX NOTE contained]],
  [[syntax match dvzComment /#.*$/ contains=dvzTodo,@Spell]],
  [[syntax match dvzDocComment /^##.*$/ contains=dvzTodo,@Spell]],
}
for _, rule in ipairs(rules) do
  vim.cmd(rule)
end

local links = {
  dvzDeclaration = "Keyword",
  dvzWord = "Statement",
  dvzBuiltin = "Function",
  dvzBoolean = "Boolean",
  dvzNumber = "Number",
  dvzUnit = "Type",
  dvzOperator = "Operator",
  dvzString = "String",
  dvzEscape = "SpecialChar",
  dvzBrace = "Special",
  dvzFormat = "SpecialChar",
  dvzTodo = "Todo",
  dvzComment = "Comment",
  dvzDocComment = "SpecialComment",
}
for group, target in pairs(links) do
  vim.api.nvim_set_hl(0, group, { link = target, default = true })
end

vim.b.current_syntax = "dvz"
