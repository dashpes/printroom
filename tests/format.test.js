// Run with: npm test

import assert from "node:assert/strict";
import { test } from "node:test";

import { blockEdit, continueListEdit, lineStyles, linesEdit, wrapEdit } from "../src/format.js";

// Apply an edit to the text, as the editor does. Mark the selection with [ and ].
function apply(value, edit) {
  const text = value.slice(0, edit.from) + edit.insert + value.slice(edit.to);
  const [start, end] = edit.select;
  return text.slice(0, start) + "[" + text.slice(start, end) + "]" + text.slice(end);
}

test("wrap with no selection puts the cursor between the markers", () => {
  assert.equal(apply("a  b", wrapEdit("a  b", 2, 2, "**", "**")), "a **[]** b");
});

test("wrap puts the markers around the selection", () => {
  assert.equal(apply("a word b", wrapEdit("a word b", 2, 6, "**", "**")), "a **[word]** b");
});

test("wrap a second time removes the markers", () => {
  assert.equal(apply("a **word** b", wrapEdit("a **word** b", 4, 8, "**", "**")), "a [word] b");
});

test("wrap at the start of the text does not read before the text", () => {
  assert.equal(apply("word**", wrapEdit("word**", 0, 4, "**", "**")), "**[word]****");
});

test("wrap with different markers makes a color span", () => {
  assert.equal(apply("fail", wrapEdit("fail", 0, 4, "[", "]{.red}")), "[[fail]]{.red}");
});

test("a heading replaces the marker of the line", () => {
  const value = "one\n## two\nthree";
  assert.equal(apply(value, linesEdit(value, 7, 7, lineStyles.title)), "one\n# two[]\nthree");
});

test("body removes a heading and a list marker", () => {
  const value = "### a\n- b\n1. c";
  assert.equal(apply(value, linesEdit(value, 0, value.length, lineStyles.body)), "a\nb\nc[]");
});

test("a list style changes each line of the selection", () => {
  const value = "a\nb\nc";
  assert.equal(apply(value, linesEdit(value, 0, 3, lineStyles.numbered)), "1. a\n2. b[]\nc");
});

test("a list style on a line that has it removes it", () => {
  assert.equal(apply("- a", linesEdit("- a", 1, 1, lineStyles.bullet)), "a[]");
});

test("a task item changes to a bullet item, not to a line with two markers", () => {
  assert.equal(apply("- [ ] a", linesEdit("- [ ] a", 0, 0, lineStyles.bullet)), "- a[]");
  assert.equal(apply("- a", linesEdit("- a", 0, 0, lineStyles.task)), "- [ ] a[]");
});

test("a style on an empty line puts the cursor after the marker", () => {
  assert.equal(apply("a\n", linesEdit("a\n", 2, 2, lineStyles.heading)), "a\n## []");
});

test("a block starts after an empty line and selects the placeholder", () => {
  assert.equal(apply("text", blockEdit("text", 4, 4, "```\n", "\n```", "code")), "text\n\n```\n[code]\n```\n");
});

test("a block at the start of the text has no empty line before it", () => {
  assert.equal(apply("", blockEdit("", 0, 0, "> [!NOTE]\n> ", "", "Text")), "> [!NOTE]\n> [Text]\n");
});

test("a block keeps the selection as its content", () => {
  const value = "a\n\nlet x;\n\nb";
  assert.equal(apply(value, blockEdit(value, 3, 9, "```\n", "\n```", "code")), "a\n\n```\n[let x;]\n```\n\nb");
});

// Press Return at the cursor, which the text shows as "|".
function pressReturn(text) {
  const cursor = text.indexOf("|");
  const value = text.replace("|", "");
  const edit = continueListEdit(value, cursor, cursor);
  return edit === null ? null : apply(value, edit);
}

test("Return in a bullet item starts the next item", () => {
  assert.equal(pressReturn("- one|"), "- one\n- []");
  assert.equal(pressReturn("* one|"), "* one\n* []");
});

test("Return in a numbered item starts the item with the next number", () => {
  assert.equal(pressReturn("9. nine|"), "9. nine\n10. []");
  assert.equal(pressReturn("1) one|"), "1) one\n2) []");
});

test("Return in a checklist item starts an item that is not checked", () => {
  assert.equal(pressReturn("- [x] done|"), "- [x] done\n- [ ] []");
});

test("Return in a quote continues the quote", () => {
  assert.equal(pressReturn("> said|"), "> said\n> []");
});

test("Return keeps the indent of a nested item", () => {
  assert.equal(pressReturn("- a\n  - b|"), "- a\n  - b\n  - []");
});

test("Return in the middle of an item moves the remaining text to the next item", () => {
  assert.equal(pressReturn("- one| two"), "- one\n- [] two");
});

test("Return on an item with no text ends the list", () => {
  assert.equal(pressReturn("- one\n- |"), "- one\n[]");
  assert.equal(pressReturn("1. one\n2. |\nnext"), "1. one\n[]\nnext");
});

test("Return does nothing special outside a list", () => {
  assert.equal(pressReturn("plain text|"), null);
  assert.equal(pressReturn("-not a list|"), null);
  assert.equal(pressReturn("|- one"), null);
});

test("Return with a selection does nothing special", () => {
  assert.equal(continueListEdit("- one", 2, 5), null);
});
