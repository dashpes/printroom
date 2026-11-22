// Text edits for the editor.
//
// Each function gets the text and the selection, and returns one edit:
// { from, to, insert, select: [start, end] }. The edit replaces the text
// between `from` and `to` with `insert`, then selects `select`.
// The functions do not touch the page, so that a test can call them.

// Put `before` and `after` around the selection. With no selection, the
// cursor goes between the two markers. If the markers are already around
// the selection, remove them.
export function wrapEdit(value, start, end, before, after) {
  const selected = value.slice(start, end);
  const isWrapped =
    start >= before.length &&
    value.slice(start - before.length, start) === before &&
    value.slice(end, end + after.length) === after;
  if (isWrapped) {
    const from = start - before.length;
    return { from, to: end + after.length, insert: selected, select: [from, from + selected.length] };
  }
  return {
    from: start,
    to: end,
    insert: before + selected + after,
    select: [start + before.length, end + before.length],
  };
}

// Change each line that the selection touches. `changeLine` gets the line
// and its index in the selection. The cursor goes to the end of the last line.
export function linesEdit(value, start, end, changeLine) {
  const from = value.lastIndexOf("\n", start - 1) + 1;
  const nextBreak = value.indexOf("\n", end);
  const to = nextBreak === -1 ? value.length : nextBreak;
  const insert = value.slice(from, to).split("\n").map(changeLine).join("\n");
  const cursor = from + insert.length;
  return { from, to, insert, select: [cursor, cursor] };
}

// Put a block on its own lines, with an empty line before it. The block is
// `before`, then the selection or the `placeholder`, then `after`. The
// selection or the placeholder stays selected, so that the user can type.
export function blockEdit(value, start, end, before, after, placeholder) {
  const selected = value.slice(start, end) || placeholder;
  const textBefore = value.slice(0, start);
  let lead = "\n\n";
  if (textBefore === "" || textBefore.endsWith("\n\n")) lead = "";
  else if (textBefore.endsWith("\n")) lead = "\n";
  const tail = value.startsWith("\n", end) ? "" : "\n";
  const selectStart = start + lead.length + before.length;
  return {
    from: start,
    to: end,
    insert: lead + before + selected + after + tail,
    select: [selectStart, selectStart + selected.length],
  };
}

// The Return key in a list or a quote. Return the edit that starts the next
// item, or null when the cursor is not in an item. Return on an item with
// no text removes its marker, which is how the user ends the list.
export function continueListEdit(value, start, end) {
  if (start !== end) return null;
  const lineStart = value.lastIndexOf("\n", start - 1) + 1;
  const nextBreak = value.indexOf("\n", start);
  const lineEnd = nextBreak === -1 ? value.length : nextBreak;
  const line = value.slice(lineStart, lineEnd);

  const match = line.match(/^(\s*)(?:([-*+]) (\[[ xX]\] )?|(\d+)([.)]) |(>) )/);
  if (!match || start < lineStart + match[0].length) return null;
  const [marker, indent, bullet, checkbox, number, delimiter] = match;

  if (line.slice(marker.length).trim() === "") {
    return { from: lineStart, to: lineEnd, insert: "", select: [lineStart, lineStart] };
  }
  let next = "> ";
  if (bullet) next = bullet + " " + (checkbox ? "[ ] " : "");
  if (number) next = Number(number) + 1 + delimiter + " ";
  const insert = "\n" + indent + next;
  return { from: start, to: start, insert, select: [start + insert.length, start + insert.length] };
}

// The marker at the start of a line: a heading, a quote, or a list item.
const lineMarker = /^(#{1,6} |> |[-*+] \[[ xX]\] |[-*+] |\d+\. )/;

function removeMarker(line) {
  return line.replace(lineMarker, "");
}

function heading(level) {
  return (line) => "#".repeat(level) + " " + removeMarker(line);
}

// A line that has the marker loses it. A line with a different marker, or
// with no marker, gets this one.
function toggleMarker(pattern, marker) {
  return (line, index) => (pattern.test(line) ? line.replace(pattern, "") : marker(index) + removeMarker(line));
}

// The line styles of the format bar, for `linesEdit`.
export const lineStyles = {
  body: removeMarker,
  title: heading(1),
  heading: heading(2),
  subheading: heading(3),
  bullet: toggleMarker(/^[-*+] (?!\[[ xX]\] )/, () => "- "),
  numbered: toggleMarker(/^\d+\. /, (index) => `${index + 1}. `),
  task: toggleMarker(/^[-*+] \[[ xX]\] /, () => "- [ ] "),
  quote: toggleMarker(/^> /, () => "> "),
};
