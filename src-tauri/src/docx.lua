-- A pandoc filter that keeps the colors of the Printroom style syntax in docx.
--
-- The docx writer of pandoc has no text color. This filter replaces each
-- styled span and each styled heading text with raw OpenXML runs that have
-- the color. The color values come from the tables below or from a hex
-- value that `hex` accepts. The filter escapes all text from the document.

-- The colors of the light theme in src/styles.css.
local THEME = {
  red = "D70015",
  orange = "C93400",
  yellow = "946200",
  green = "1D7A34",
  blue = "0060D0",
  purple = "8944AB",
  gray = "6E6E73",
}

-- The bg- tints: 12% of the theme color on white, as in src/styles.css.
local TINT = {
  red = "FAE0E3",
  orange = "F9E7E0",
  yellow = "F2ECE0",
  green = "E4EFE7",
  blue = "E0ECF9",
  purple = "F1E9F5",
  gray = "EEEEEE",
}

-- The CSS color names that the export knows. Other names have no effect.
local NAMED = {
  black = "000000",
  white = "FFFFFF",
  gray = "808080",
  grey = "808080",
  silver = "C0C0C0",
  red = "FF0000",
  maroon = "800000",
  orange = "FFA500",
  yellow = "FFFF00",
  olive = "808000",
  lime = "00FF00",
  green = "008000",
  teal = "008080",
  cyan = "00FFFF",
  aqua = "00FFFF",
  blue = "0000FF",
  navy = "000080",
  purple = "800080",
  magenta = "FF00FF",
  fuchsia = "FF00FF",
  pink = "FFC0CB",
  brown = "A52A2A",
}

-- The fill of ==highlight==: --mark in src/styles.css.
local MARK = "FFE58A"

-- The theme color of each alert type, as in src/styles.css.
local ALERT = {
  note = "blue",
  tip = "green",
  important = "purple",
  warning = "yellow",
  caution = "red",
}

-- Return a color value as six hex digits, or nil if the value is not a color.
-- An alpha channel has no equivalent in docx, so the filter ignores it.
local function hex(value)
  if value == nil then
    return nil
  end
  local digits = value:match("^#(%x+)$")
  if digits == nil then
    return NAMED[value:lower()]
  end
  if #digits == 3 or #digits == 4 then
    return (digits:sub(1, 3):gsub("%x", "%0%0")):upper()
  end
  if #digits == 6 or #digits == 8 then
    return digits:sub(1, 6):upper()
  end
  return nil
end

-- Return the run style for the classes and the attributes of an element.
-- Return nil if the element has no color.
local function color_style(attr)
  local style = {}
  for _, class in ipairs(attr.classes) do
    local tint = class:match("^bg%-(%a+)$")
    style.color = THEME[class] or style.color
    style.fill = TINT[tint or ""] or style.fill
  end
  style.color = hex(attr.attributes.color) or style.color
  style.fill = hex(attr.attributes.bg) or style.fill
  if style.color == nil and style.fill == nil then
    return nil
  end
  return style
end

-- Return the run style of a span, or nil if the span has no style.
-- A ==highlight== span has the fill of --mark. The docx writer of pandoc
-- uses the yellow of the Word highlighter, which is much brighter.
local function span_style(attr)
  local style = color_style(attr)
  if attr.classes:includes("mark") then
    style = style or {}
    style.fill = MARK
  end
  return style
end

local function with(style, changes)
  local copy = {}
  for key, value in pairs(style) do
    copy[key] = value
  end
  for key, value in pairs(changes) do
    copy[key] = value
  end
  return copy
end

local function escape(text)
  return (text:gsub("&", "&amp;"):gsub("<", "&lt;"):gsub(">", "&gt;"))
end

-- Make one OpenXML run. The order of the properties is the order that the
-- OpenXML schema requires.
local function run(text, style)
  local properties = {}
  if style.rstyle then
    table.insert(properties, '<w:rStyle w:val="' .. style.rstyle .. '"/>')
  end
  if style.bold then
    table.insert(properties, "<w:b/>")
  end
  if style.italic then
    table.insert(properties, "<w:i/>")
  end
  if style.strike then
    table.insert(properties, "<w:strike/>")
  end
  if style.color then
    table.insert(properties, '<w:color w:val="' .. style.color .. '"/>')
  end
  if style.fill then
    table.insert(properties, '<w:shd w:val="clear" w:color="auto" w:fill="' .. style.fill .. '"/>')
  end
  return pandoc.RawInline("openxml", "<w:r><w:rPr>" .. table.concat(properties)
    .. '</w:rPr><w:t xml:space="preserve">' .. escape(text) .. "</w:t></w:r>")
end

-- Convert inline elements to runs that have the style.
-- A link, a footnote, an image, or other element stays as it is, without
-- the color, because a raw run cannot contain it.
local function styled(inlines, style)
  local result = pandoc.Inlines({})
  for _, inline in ipairs(inlines) do
    local kind = inline.t
    if kind == "Str" then
      result:insert(run(inline.text, style))
    elseif kind == "Space" or kind == "SoftBreak" then
      result:insert(run(" ", style))
    elseif kind == "LineBreak" then
      result:insert(pandoc.RawInline("openxml", "<w:r><w:br/></w:r>"))
    elseif kind == "Code" then
      result:insert(run(inline.text, with(style, { rstyle = "VerbatimChar" })))
    elseif kind == "Strong" then
      result:extend(styled(inline.content, with(style, { bold = true })))
    elseif kind == "Emph" then
      result:extend(styled(inline.content, with(style, { italic = true })))
    elseif kind == "Strikeout" then
      result:extend(styled(inline.content, with(style, { strike = true })))
    elseif kind == "Quoted" then
      local open, close = "\u{201C}", "\u{201D}"
      if inline.quotetype == "SingleQuote" then
        open, close = "\u{2018}", "\u{2019}"
      end
      result:insert(run(open, style))
      result:extend(styled(inline.content, style))
      result:insert(run(close, style))
    elseif kind == "Span" then
      result:extend(styled(inline.content, with(style, span_style(inline.attr) or {})))
    else
      result:insert(inline)
    end
  end
  return result
end

-- The filter walks the document from the top down. A span inside a styled
-- span then gets the color of the outer span too.

function Span(span)
  local style = span_style(span.attr)
  if style then
    return styled(span.content, style), false
  end
end

function Header(header)
  local style = color_style(header.attr)
  if style then
    header.content = styled(header.content, style)
    return header, false
  end
end

-- Give the blocks a paragraph style of the reference document.
local function with_style(name, blocks)
  return pandoc.Div(blocks, pandoc.Attr("", {}, { ["custom-style"] = name }))
end

-- Return the block and an empty paragraph after it. Word has no space after
-- a table, so the style "Table Space" gives the space.
local function spaced(block)
  return pandoc.Blocks({ block, with_style("Table Space", { pandoc.Para({ pandoc.Str("") }) }) })
end

-- Return the blocks in a table with one cell, and the space after it.
-- The table style of the reference document gives the box: the rule, the
-- fill, and the padding. A paragraph border cannot hold a list, because
-- the indent of a list item moves its border. pandoc writes the
-- custom-style of a table as the style ID, so the name has no space.
local function boxed(blocks, table_style)
  local box = pandoc.utils.from_simple_table(
    pandoc.SimpleTable({}, { pandoc.AlignDefault }, { 1 }, {}, { { blocks } })
  )
  box.attr = pandoc.Attr("", {}, { ["custom-style"] = table_style })
  return spaced(box)
end

-- An alert is a Div with the alert type as its class. Its first child is a
-- Div with the class "title". The alert becomes a box with the table style
-- AlertNote, AlertTip, and so on.
-- The title goes at the start of the first paragraph, with a line break,
-- so that no paragraph space comes between the title and the text.
function Div(div)
  local class = div.classes[1] or ""
  local title = div.content[1]
  if not (ALERT[class] and title and title.t == "Div" and title.classes:includes("title")) then
    return nil
  end
  local text = pandoc.utils.stringify(title)
  local heading = run(text, { color = THEME[ALERT[class]], rstyle = "AlertTitle" })
  local body = pandoc.Blocks({ table.unpack(div.content, 2) })
  local first = body[1]
  if first and (first.t == "Para" or first.t == "Plain") then
    first.content:insert(1, heading)
    first.content:insert(2, pandoc.RawInline("openxml", "<w:r><w:br/></w:r>"))
  else
    body:insert(1, pandoc.Para({ heading }))
  end
  return boxed(body, "Alert" .. class:sub(1, 1):upper() .. class:sub(2))
end

-- A block quote becomes a box with the table style BlockQuote: a gray rule
-- and gray text.
function BlockQuote(quote)
  return boxed(quote.content, "BlockQuote")
end

function Table(tbl)
  return spaced(tbl)
end

-- The task boxes in the pandoc AST, and the boxes that the export shows.
local TASK_BOX = { ["\u{2612}"] = "\u{2611}", ["\u{2610}"] = "\u{2610}" }

-- Return the box of a task list item, or nil if the item is not a task.
local function task_box(item)
  local first = item[1]
  if first and (first.t == "Plain" or first.t == "Para") then
    local box = first.content[1]
    if box and box.t == "Str" then
      return TASK_BOX[box.text]
    end
  end
  return nil
end

-- A task list becomes paragraphs with the style "Task Item": the box, a
-- tab, and the text. The docx writer of pandoc makes the box the bullet
-- of a Word list. Some programs, for example Quick Look, do not show the
-- bullets, and the box for a done task has a cross, not a check mark.
function BulletList(list)
  for _, item in ipairs(list.content) do
    if task_box(item) == nil then
      return nil
    end
  end
  local blocks = pandoc.Blocks({})
  for _, item in ipairs(list.content) do
    local box = task_box(item)
    local text = item[1].content
    text:remove(1)
    if text[1] and text[1].t == "Space" then
      text:remove(1)
    end
    text:insert(1, run(box, { rstyle = "TaskBox" }))
    text:insert(2, pandoc.RawInline("openxml", "<w:r><w:tab/></w:r>"))
    blocks:insert(with_style("Task Item", { pandoc.Plain(text) }))
    blocks:extend({ table.unpack(item, 2) })
  end
  return blocks
end

-- A horizontal rule becomes an empty paragraph with the style
-- "Horizontal Rule", which has a thin gray line.
function HorizontalRule()
  return with_style("Horizontal Rule", { pandoc.Para({ pandoc.Str("") }) })
end

return {
  {
    traverse = "topdown",
    Span = Span,
    Header = Header,
    Div = Div,
    Table = Table,
    BlockQuote = BlockQuote,
    BulletList = BulletList,
    HorizontalRule = HorizontalRule,
  },
}
