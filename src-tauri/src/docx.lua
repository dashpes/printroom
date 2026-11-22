-- A pandoc filter that keeps the colors of the mdview style syntax in docx.
--
-- The docx writer of pandoc has no text color. This filter replaces each
-- styled span and each styled heading text with raw OpenXML runs that have
-- the color. The color values come from the tables below or from a hex
-- value that `hex` accepts. The filter escapes all text from the document.

-- The colors of the light theme in src/styles.css.
local THEME = {
  red = "C62828",
  orange = "C2570C",
  yellow = "94700A",
  green = "1F7A3A",
  blue = "1A5FB4",
  purple = "7B3FB5",
  gray = "6B7280",
}

-- The bg- tints: 14% of the theme color on white, as in src/styles.css.
local TINT = {
  red = "F7E1E1",
  orange = "F6E7DD",
  yellow = "F0EBDD",
  green = "E0ECE3",
  blue = "DFE9F4",
  purple = "EDE4F5",
  gray = "EAEBED",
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
  if style.code then
    table.insert(properties, '<w:rStyle w:val="VerbatimChar"/>')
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
  if style.highlight then
    table.insert(properties, '<w:highlight w:val="yellow"/>')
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
      result:insert(run(inline.text, with(style, { code = true })))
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
      local inner = with(style, color_style(inline.attr) or {})
      if inline.classes:includes("mark") then
        inner.highlight = true
      end
      result:extend(styled(inline.content, inner))
    else
      result:insert(inline)
    end
  end
  return result
end

-- The filter walks the document from the top down. A span inside a styled
-- span then gets the color of the outer span too.

function Span(span)
  local style = color_style(span.attr)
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

-- An alert is a Div with the alert type as its class. Its first child is a
-- Div with the class "title". Show the title in bold in the alert color.
function Div(div)
  local theme = ALERT[div.classes[1] or ""]
  local title = div.content[1]
  if theme and title and title.t == "Div" and title.classes:includes("title") then
    local text = pandoc.utils.stringify(title)
    title.content = { pandoc.Para({ run(text, { color = THEME[theme], bold = true }) }) }
    return div
  end
end

return {
  { traverse = "topdown", Span = Span, Header = Header, Div = Div },
}
