#!/usr/bin/env python3
"""Make src/reference.docx, the reference document for the Word export.

pandoc copies the styles of the reference document into each export. This
script starts from the default reference document of pandoc and replaces
the styles below. The values come from the light theme in src/styles.css.

Run the script from any directory after you change a style:

    python3 src-tauri/make_reference_docx.py

The script uses the Python standard library and pandoc. The zip entries
have a fixed date, so the same pandoc version gives the same bytes.

Units in OpenXML: w:sz is in half-points. w:spacing and w:ind are in
twentieths of a point. A border w:sz is in eighths of a point, and its
w:space is in points.
"""

import io
import re
import subprocess
import zipfile
from pathlib import Path

OUTPUT = Path(__file__).resolve().parent / "src" / "reference.docx"

# Fonts. In fontTable.xml, w:altName gives the font for a computer that does
# not have the font.
SERIF = "Georgia"
SANS = "Helvetica Neue"
MONO = "Menlo"
ALT_NAMES = {
    SANS: ("Arial", "swiss", "variable"),
    MONO: ("Consolas", "modern", "fixed"),
}

# Colors from src/styles.css. A fill is the CSS value on white.
TEXT = "1D1D1F"
SECONDARY = "6E6E73"
LINK = "0066CC"
FILL = "F0F0F0"  # --fill: 6% black
RULE = "E6E6E6"  # --separator and --fill-strong: 10% black

# The alerts: the theme color and its 12% tint on white, as in docx.lua.
ALERTS = {
    "Note": ("0060D0", "E0ECF9"),
    "Tip": ("1D7A34", "E4EFE7"),
    "Important": ("8944AB", "F1E9F5"),
    "Warning": ("946200", "F2ECE0"),
    "Caution": ("D70015", "FAE0E3"),
}

# Sizes in half-points. The body is 11 pt. The headings have the ratios of
# styles.css: 2.1, 1.5, 1.2, and 1.0 times the body.
BODY = 22
SMALL = 19  # 0.88 times the body: tables, footnotes, alert titles
CODE = 19  # 0.86 times the body

# The CSS line height is 1.62. Word multiplies the line height of the font,
# which is approximately 1.14 for Georgia. 1.62 / 1.14 is approximately 1.42.
LINE = 340
# The space after a paragraph: 1em.
AFTER = 220
# The padding of a code block or an alert. The box goes this distance into
# the page margin, so that its text aligns with the body text.
PADDING = 200
# The space between the rule of a block quote and its text: 1.1em.
QUOTE_PADDING = 240


def fonts(name):
    return f'<w:rFonts w:ascii="{name}" w:hAnsi="{name}" w:cs="{name}"/>'


def border(side, color, size, space):
    return f'<w:{side} w:val="single" w:sz="{size}" w:space="{space}" w:color="{color}"/>'


def filled_box(fill):
    """A fill with padding on the four sides.

    Word has no paragraph padding. A border in the fill color makes the
    padding, because the fill extends to the borders.
    """
    return (
        "<w:pBdr>"
        + border("top", fill, 4, 7)
        + border("left", fill, 4, PADDING // 20)
        + border("bottom", fill, 4, 7)
        + border("right", fill, 4, PADDING // 20)
        + "</w:pBdr>"
        + f'<w:shd w:val="clear" w:color="auto" w:fill="{fill}"/>'
    )


def heading(level, size, before, after):
    return f"""
  <w:style w:type="paragraph" w:styleId="Heading{level}">
    <w:name w:val="heading {level}"/>
    <w:basedOn w:val="Normal"/>
    <w:next w:val="BodyText"/>
    <w:link w:val="Heading{level}Char"/>
    <w:uiPriority w:val="9"/>
    <w:qFormat/>
    <w:pPr>
      <w:keepNext/>
      <w:keepLines/>
      <w:spacing w:before="{before}" w:after="{after}" w:line="240" w:lineRule="auto"/>
      <w:outlineLvl w:val="{level - 1}"/>
    </w:pPr>
    <w:rPr>
      {fonts(SANS)}
      <w:b/>
      <w:bCs/>
      <w:color w:val="{TEXT}"/>
      <w:sz w:val="{size}"/>
      <w:szCs w:val="{size}"/>
    </w:rPr>
  </w:style>"""


def alert(name, color, tint):
    """A table style for an alert: one cell with the tint and a left rule.

    The table text aligns with the body text. Thus the box goes into the
    page margin by the cell margin, as a code block does.

    A table cell can contain each type of block, also a list. A paragraph
    border cannot: the indent of a list item moves its border.
    """
    return f"""
  <w:style w:type="table" w:customStyle="1" w:styleId="Alert{name}">
    <w:name w:val="Alert {name}"/>
    <w:basedOn w:val="TableNormal"/>
    <w:qFormat/>
    <w:tblPr>
      <w:tblInd w:w="0" w:type="dxa"/>
      <w:tblBorders>
        <w:left w:val="single" w:sz="24" w:space="0" w:color="{color}"/>
      </w:tblBorders>
      <w:tblCellMar>
        <w:top w:w="160" w:type="dxa"/>
        <w:left w:w="{PADDING}" w:type="dxa"/>
        <w:bottom w:w="0" w:type="dxa"/>
        <w:right w:w="{PADDING}" w:type="dxa"/>
      </w:tblCellMar>
    </w:tblPr>
    <w:tcPr>
      <w:shd w:val="clear" w:color="auto" w:fill="{tint}"/>
    </w:tcPr>
  </w:style>"""


# The document defaults. The fonts replace the theme fonts of pandoc.
DOC_DEFAULTS = f"""<w:docDefaults>
    <w:rPrDefault>
      <w:rPr>
        <w:rFonts w:ascii="{SERIF}" w:eastAsiaTheme="minorEastAsia" w:hAnsi="{SERIF}" w:cs="{SERIF}"/>
        <w:color w:val="{TEXT}"/>
        <w:sz w:val="{BODY}"/>
        <w:szCs w:val="{BODY}"/>
        <w:lang w:val="en-US" w:eastAsia="zh-CN" w:bidi="ar-SA"/>
      </w:rPr>
    </w:rPrDefault>
    <w:pPrDefault>
      <w:pPr>
        <w:spacing w:after="{AFTER}" w:line="{LINE}" w:lineRule="auto"/>
      </w:pPr>
    </w:pPrDefault>
  </w:docDefaults>"""

# The styles that replace the pandoc styles with the same w:styleId, or
# that are new. The order of the child elements is the order that the
# OpenXML schema requires.
STYLES = [
    f"""
  <w:style w:type="paragraph" w:styleId="BodyText">
    <w:name w:val="Body Text"/>
    <w:basedOn w:val="Normal"/>
    <w:link w:val="BodyTextChar"/>
    <w:qFormat/>
    <w:pPr>
      <w:spacing w:before="0" w:after="{AFTER}"/>
    </w:pPr>
  </w:style>""",
    # A list item and a table cell. 0.3em between the list items.
    """
  <w:style w:type="paragraph" w:customStyle="1" w:styleId="Compact">
    <w:name w:val="Compact"/>
    <w:basedOn w:val="BodyText"/>
    <w:qFormat/>
    <w:pPr>
      <w:spacing w:before="0" w:after="66"/>
    </w:pPr>
  </w:style>""",
    f"""
  <w:style w:type="paragraph" w:styleId="Title">
    <w:name w:val="Title"/>
    <w:basedOn w:val="Normal"/>
    <w:next w:val="BodyText"/>
    <w:link w:val="TitleChar"/>
    <w:uiPriority w:val="10"/>
    <w:qFormat/>
    <w:pPr>
      <w:keepNext/>
      <w:spacing w:before="0" w:after="250" w:line="240" w:lineRule="auto"/>
    </w:pPr>
    <w:rPr>
      {fonts(SANS)}
      <w:b/>
      <w:bCs/>
      <w:color w:val="{TEXT}"/>
      <w:sz w:val="46"/>
      <w:szCs w:val="46"/>
    </w:rPr>
  </w:style>""",
    # The space before a heading is the CSS margin less the 1em after the
    # paragraph above it, because Word adds the two values.
    heading(1, 46, 320, 250),
    heading(2, 33, 400, 180),
    heading(3, 26, 280, 140),
    heading(4, BODY, 200, 120),
    heading(5, BODY, 200, 120),
    heading(6, BODY, 200, 120),
    # A block quote: one table cell with a gray left rule and gray text.
    # The table moves right by the cell margin, so that the rule is at the
    # left margin of the page, as in the app.
    f"""
  <w:style w:type="table" w:customStyle="1" w:styleId="BlockQuote">
    <w:name w:val="Block Quote"/>
    <w:basedOn w:val="TableNormal"/>
    <w:qFormat/>
    <w:rPr>
      <w:color w:val="{SECONDARY}"/>
    </w:rPr>
    <w:tblPr>
      <w:tblInd w:w="{QUOTE_PADDING}" w:type="dxa"/>
      <w:tblBorders>
        <w:left w:val="single" w:sz="24" w:space="0" w:color="{RULE}"/>
      </w:tblBorders>
      <w:tblCellMar>
        <w:top w:w="0" w:type="dxa"/>
        <w:left w:w="{QUOTE_PADDING}" w:type="dxa"/>
        <w:bottom w:w="0" w:type="dxa"/>
        <w:right w:w="0" w:type="dxa"/>
      </w:tblCellMar>
    </w:tblPr>
  </w:style>""",
    f"""
  <w:style w:type="paragraph" w:styleId="FootnoteText">
    <w:name w:val="Footnote Text"/>
    <w:basedOn w:val="Normal"/>
    <w:next w:val="FootnoteText"/>
    <w:uiPriority w:val="9"/>
    <w:qFormat/>
    <w:pPr>
      <w:spacing w:after="60"/>
    </w:pPr>
    <w:rPr>
      <w:color w:val="{SECONDARY}"/>
      <w:sz w:val="{SMALL}"/>
      <w:szCs w:val="{SMALL}"/>
    </w:rPr>
  </w:style>""",
    # A table has a line under each row and no vertical lines. The header
    # row is bold and gray. The cells have no left padding, so that the
    # first column aligns with the body text.
    f"""
  <w:style w:type="table" w:default="1" w:styleId="Table">
    <w:name w:val="Table"/>
    <w:basedOn w:val="TableNormal"/>
    <w:qFormat/>
    <w:pPr>
      <w:spacing w:line="240" w:lineRule="auto"/>
    </w:pPr>
    <w:rPr>
      {fonts(SANS)}
      <w:sz w:val="{SMALL}"/>
      <w:szCs w:val="{SMALL}"/>
    </w:rPr>
    <w:tblPr>
      <w:tblInd w:w="0" w:type="dxa"/>
      <w:tblBorders>
        <w:bottom w:val="single" w:sz="4" w:space="0" w:color="{RULE}"/>
        <w:insideH w:val="single" w:sz="4" w:space="0" w:color="{RULE}"/>
      </w:tblBorders>
      <w:tblCellMar>
        <w:top w:w="100" w:type="dxa"/>
        <w:left w:w="0" w:type="dxa"/>
        <w:bottom w:w="40" w:type="dxa"/>
        <w:right w:w="300" w:type="dxa"/>
      </w:tblCellMar>
    </w:tblPr>
    <w:tblStylePr w:type="firstRow">
      <w:rPr>
        <w:b/>
        <w:bCs/>
        <w:color w:val="{SECONDARY}"/>
      </w:rPr>
      <w:tcPr>
        <w:tcBorders>
          <w:bottom w:val="single" w:sz="4" w:space="0" w:color="{RULE}"/>
        </w:tcBorders>
        <w:vAlign w:val="bottom"/>
      </w:tcPr>
    </w:tblStylePr>
  </w:style>""",
    f"""
  <w:style w:type="character" w:customStyle="1" w:styleId="VerbatimChar">
    <w:name w:val="Verbatim Char"/>
    <w:basedOn w:val="BodyTextChar"/>
    <w:rPr>
      {fonts(MONO)}
      <w:sz w:val="{CODE}"/>
      <w:szCs w:val="{CODE}"/>
      <w:shd w:val="clear" w:color="auto" w:fill="{FILL}"/>
    </w:rPr>
  </w:style>""",
    # A code block. pandoc adds this style only if the reference document
    # does not have it.
    f"""
  <w:style w:type="paragraph" w:customStyle="1" w:styleId="SourceCode">
    <w:name w:val="Source Code"/>
    <w:basedOn w:val="Normal"/>
    <w:link w:val="VerbatimChar"/>
    <w:pPr>
      {filled_box(FILL)}
      <w:spacing w:before="0" w:after="{AFTER}" w:line="276" w:lineRule="auto"/>
    </w:pPr>
    <w:rPr>
      {fonts(MONO)}
      <w:sz w:val="{CODE}"/>
      <w:szCs w:val="{CODE}"/>
    </w:rPr>
  </w:style>""",
    f"""
  <w:style w:type="character" w:styleId="Hyperlink">
    <w:name w:val="Hyperlink"/>
    <w:basedOn w:val="BodyTextChar"/>
    <w:rPr>
      <w:color w:val="{LINK}"/>
    </w:rPr>
  </w:style>""",
    # The title of an alert. docx.lua adds the color.
    f"""
  <w:style w:type="character" w:customStyle="1" w:styleId="AlertTitle">
    <w:name w:val="Alert Title"/>
    <w:basedOn w:val="DefaultParagraphFont"/>
    <w:rPr>
      {fonts(SANS)}
      <w:b/>
      <w:bCs/>
      <w:sz w:val="{SMALL}"/>
      <w:szCs w:val="{SMALL}"/>
    </w:rPr>
  </w:style>""",
    # The box of a task list item. Menlo has the two boxes as text glyphs.
    # Without the font, Word on a Mac shows the check box as an emoji.
    f"""
  <w:style w:type="character" w:customStyle="1" w:styleId="TaskBox">
    <w:name w:val="Task Box"/>
    <w:basedOn w:val="DefaultParagraphFont"/>
    <w:rPr>
      {fonts(MONO)}
    </w:rPr>
  </w:style>""",
    # A task list item: the box, a tab, and the text. The hanging indent
    # aligns a second line with the text.
    """
  <w:style w:type="paragraph" w:customStyle="1" w:styleId="TaskItem">
    <w:name w:val="Task Item"/>
    <w:basedOn w:val="Compact"/>
    <w:qFormat/>
    <w:pPr>
      <w:ind w:left="340" w:hanging="340"/>
    </w:pPr>
  </w:style>""",
    # An empty paragraph after a table or an alert. Word has no space after
    # a table, and CSS has 1em.
    f"""
  <w:style w:type="paragraph" w:customStyle="1" w:styleId="TableSpace">
    <w:name w:val="Table Space"/>
    <w:basedOn w:val="Normal"/>
    <w:next w:val="BodyText"/>
    <w:pPr>
      <w:spacing w:before="0" w:after="0" w:line="{AFTER}" w:lineRule="exact"/>
    </w:pPr>
  </w:style>""",
    # A horizontal rule: an empty paragraph with a line under it.
    f"""
  <w:style w:type="paragraph" w:customStyle="1" w:styleId="HorizontalRule">
    <w:name w:val="Horizontal Rule"/>
    <w:basedOn w:val="Normal"/>
    <w:next w:val="BodyText"/>
    <w:pPr>
      <w:pBdr>{border("bottom", RULE, 4, 1)}</w:pBdr>
      <w:spacing w:before="260" w:after="530" w:line="120" w:lineRule="exact"/>
    </w:pPr>
  </w:style>""",
] + [alert(name, color, tint) for name, (color, tint) in ALERTS.items()]


def style_id(style):
    return re.search(r'w:styleId="([^"]+)"', style).group(1)


def make_styles(xml):
    xml, count = re.subn(r"<w:docDefaults>.*?</w:docDefaults>", DOC_DEFAULTS, xml, flags=re.S)
    assert count == 1, "styles.xml has no w:docDefaults"
    for style in STYLES:
        pattern = r'\s*<w:style [^>]*w:styleId="%s">.*?</w:style>' % style_id(style)
        xml, count = re.subn(pattern, lambda _: style, xml, flags=re.S)
        if count == 0:
            xml = xml.replace("</w:styles>", style + "\n</w:styles>")
    return xml


def make_font_table(xml):
    for name, (alt, family, pitch) in ALT_NAMES.items():
        font = (
            f'  <w:font w:name="{name}">\n'
            f'    <w:altName w:val="{alt}"/>\n'
            f'    <w:charset w:val="00"/>\n'
            f'    <w:family w:val="{family}"/>\n'
            f'    <w:pitch w:val="{pitch}"/>\n'
            f"  </w:font>\n"
        )
        xml = xml.replace("</w:fonts>", font + "</w:fonts>")
    return xml


def main():
    default = subprocess.run(
        ["pandoc", "--print-default-data-file", "reference.docx"],
        check=True,
        capture_output=True,
    ).stdout
    with zipfile.ZipFile(io.BytesIO(default)) as old, zipfile.ZipFile(OUTPUT, "w") as new:
        for name in old.namelist():
            data = old.read(name)
            if name == "word/styles.xml":
                data = make_styles(data.decode()).encode()
            elif name == "word/fontTable.xml":
                data = make_font_table(data.decode()).encode()
            entry = zipfile.ZipInfo(name, date_time=(1980, 1, 1, 0, 0, 0))
            new.writestr(entry, data, zipfile.ZIP_DEFLATED)
    print(f"Wrote {OUTPUT}")


if __name__ == "__main__":
    main()
