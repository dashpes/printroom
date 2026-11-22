import { blockEdit, continueListEdit, lineStyles, linesEdit, wrapEdit } from "./format.js";

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const { openUrl } = window.__TAURI__.opener;
const { getCurrentWindow } = window.__TAURI__.window;

const root = document.documentElement;
const main = document.querySelector("#main");
const doc = document.querySelector("#doc");
const outline = document.querySelector("#outline");
const files = document.querySelector("#files");
const editor = document.querySelector("#editor");

// The document that the window shows. `open_document` in lib.rs gives its fields.
let current = null;

async function open(path) {
  const sameFile = current && current.path === path;
  // The text in the editor belongs to the file that is open now. Save it first.
  if (!sameFile) await saveNow();
  try {
    current = await invoke("open_document", { path });
  } catch (error) {
    showError(String(error));
    return;
  }
  document.body.dataset.state = "document";
  showTitle();
  showFiles();

  if (isEditing() && sameFile) {
    // The editor has the newest text. Take the text from the disk only when
    // a different program changed the file, and no edit waits for a save.
    if (saveTimer !== null || current.markdown === editor.value) return;
  }
  if (isEditing()) loadEditor();
  showDocument(current.html, sameFile);
}

// A reload of the same file keeps the position. A different file starts at the top.
function showDocument(html, keepPosition) {
  const scrollTop = main.scrollTop;
  doc.innerHTML = html;
  main.scrollTop = keepPosition ? scrollTop : 0;
  showOutline();
}

function showError(message) {
  document.body.dataset.state = "error";
  document.querySelector("#error-text").textContent = message;
}

function showTitle() {
  getCurrentWindow().setTitle(current.name);
  document.querySelector("#doc-name").textContent = current.name;
  const folder = document.querySelector("#doc-folder");
  folder.textContent = current.dir.replace(/^\/Users\/[^/]+/, "~");
  folder.hidden = false;
}

document.querySelector("#doc-folder").addEventListener("click", async () => {
  await navigator.clipboard.writeText(current.dir);
  showNotice("Copied the folder path");
});

function showOutline() {
  outline.replaceChildren();
  for (const heading of doc.querySelectorAll("h1, h2, h3, h4")) {
    const link = document.createElement("a");
    link.textContent = heading.textContent;
    link.title = heading.textContent;
    link.href = "#" + heading.id;
    link.className = "level-" + heading.tagName[1];
    outline.append(link);
  }
  if (!outline.children.length) outline.append(sidebarNote("This document has no headings."));
  markCurrentSection();
}

function showFiles() {
  files.replaceChildren(folderHeading());
  for (const file of current.files) {
    const button = document.createElement("button");
    button.textContent = file.name;
    button.title = file.name;
    if (file.path === current.path) button.setAttribute("aria-current", "true");
    button.addEventListener("click", () => open(file.path));
    files.append(button);
  }
}

// The name of the directory that the file list shows.
function folderHeading() {
  const heading = document.createElement("h2");
  heading.textContent = current.dir.split("/").pop() || "/";
  heading.title = current.dir;
  return heading;
}

function sidebarNote(text) {
  const note = document.createElement("p");
  note.textContent = text;
  return note;
}

// The current section is the last heading above the top quarter of the view.
function markCurrentSection() {
  const limit = main.getBoundingClientRect().top + main.clientHeight / 4;
  let currentId = null;
  for (const heading of doc.querySelectorAll("h1, h2, h3, h4")) {
    if (heading.getBoundingClientRect().top > limit) break;
    currentId = heading.id;
  }
  for (const link of outline.querySelectorAll("a")) {
    const isCurrent = link.hash === "#" + currentId;
    if (isCurrent) link.setAttribute("aria-current", "true");
    else link.removeAttribute("aria-current");
  }
}

function scrollToHeading(id) {
  const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  document.getElementById(id)?.scrollIntoView({ behavior: reducedMotion ? "auto" : "smooth" });
}

// A link goes to one of three places: a heading, the browser, or a file.
function followLink(href) {
  if (href.startsWith("#")) {
    scrollToHeading(decodeURIComponent(href.slice(1)));
  } else if (/^(https?|mailto):/i.test(href)) {
    openUrl(href);
  } else if (!/^[a-z][a-z0-9+.-]*:/i.test(href) && current) {
    const relativePath = decodeURIComponent(href.split("#")[0]);
    open(current.dir + "/" + relativePath);
  }
}

function handleLinkClick(event) {
  const link = event.target.closest("a");
  if (!link) return;
  event.preventDefault();
  followLink(link.getAttribute("href"));
}

doc.addEventListener("click", handleLinkClick);
outline.addEventListener("click", handleLinkClick);
main.addEventListener(
  "scroll",
  () => {
    markCurrentSection();
    // The toolbar shows a separator line only when text is below it.
    document.body.classList.toggle("scrolled", main.scrollTop > 0);
  },
  { passive: true },
);

// Settings. Each setting has a segmented control with the same name in
// index.html. localStorage keeps the values between sessions.
const systemDark = window.matchMedia("(prefers-color-scheme: dark)");

const settings = {
  sidebarView: {
    fallback: "outline",
    apply: (view) => {
      outline.hidden = view !== "outline";
      files.hidden = view !== "files";
    },
  },
  font: {
    fallback: "serif",
    apply: (font) => (root.dataset.font = font),
  },
  theme: {
    fallback: "system",
    apply: (theme) => {
      const dark = theme === "system" ? systemDark.matches : theme === "dark";
      root.dataset.theme = dark ? "dark" : "light";
    },
  },
};

function setting(name) {
  return localStorage.getItem(name) || settings[name].fallback;
}

function applySetting(name, value) {
  localStorage.setItem(name, value);
  settings[name].apply(value);
  for (const button of document.querySelectorAll(`[data-setting="${name}"] button`)) {
    button.setAttribute("aria-pressed", button.dataset.value === value);
  }
}

for (const name of Object.keys(settings)) {
  applySetting(name, setting(name));
}
for (const control of document.querySelectorAll("[data-setting]")) {
  control.addEventListener("click", (event) => {
    const button = event.target.closest("button");
    if (button) applySetting(control.dataset.setting, button.dataset.value);
  });
}
systemDark.addEventListener("change", () => applySetting("theme", setting("theme")));

// Text size
const defaultFontSize = 17;
const smallestFont = 13;
const largestFont = 24;

function fontSize() {
  return Number(localStorage.getItem("fontSize")) || defaultFontSize;
}

function setFontSize(size) {
  const clamped = Math.min(largestFont, Math.max(smallestFont, size));
  root.style.setProperty("--font-size", clamped + "px");
  localStorage.setItem("fontSize", clamped);
  document.querySelector("#font-smaller").disabled = clamped === smallestFont;
  document.querySelector("#font-larger").disabled = clamped === largestFont;
}

setFontSize(fontSize());
document.querySelector("#font-smaller").addEventListener("click", () => setFontSize(fontSize() - 1));
document.querySelector("#font-larger").addEventListener("click", () => setFontSize(fontSize() + 1));

// Sidebar
function setSidebarHidden(hidden) {
  document.body.classList.toggle("sidebar-hidden", hidden);
  localStorage.setItem("sidebarHidden", hidden ? "yes" : "");
}

function toggleSidebar() {
  setSidebarHidden(!document.body.classList.contains("sidebar-hidden"));
}

setSidebarHidden(Boolean(localStorage.getItem("sidebarHidden")));
document.querySelector("#toggle-sidebar").addEventListener("click", toggleSidebar);

// Popovers. A toolbar button names its popover in `data-popover`.
function closePopovers() {
  for (const popover of document.querySelectorAll(".popover")) popover.hidden = true;
  for (const button of document.querySelectorAll("[data-popover]")) button.removeAttribute("aria-expanded");
}

for (const button of document.querySelectorAll("[data-popover]")) {
  button.addEventListener("click", (event) => {
    event.stopPropagation();
    const popover = document.getElementById(button.dataset.popover);
    const wasHidden = popover.hidden;
    closePopovers();
    if (wasHidden) {
      popover.hidden = false;
      button.setAttribute("aria-expanded", "true");
    }
  });
}
document.addEventListener("click", (event) => {
  if (!event.target.closest(".popover")) closePopovers();
});
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape") closePopovers();
});

// Export
function print() {
  closePopovers();
  invoke("print");
}

async function exportDocx() {
  closePopovers();
  try {
    const path = await invoke("export_docx");
    if (path) showNotice("Exported " + path.split("/").pop());
  } catch (error) {
    showNotice(String(error));
  }
}

let noticeTimer = null;
function showNotice(text) {
  const notice = document.querySelector("#notice");
  notice.textContent = text;
  notice.hidden = false;
  clearTimeout(noticeTimer);
  noticeTimer = setTimeout(() => (notice.hidden = true), 6000);
}

function chooseFile() {
  invoke("choose_file");
}

document.querySelector("#export-pdf").addEventListener("click", print);
document.querySelector("#export-docx").addEventListener("click", exportDocx);
document.querySelector("#open-file").addEventListener("click", chooseFile);

// Menu bar commands. menu.rs gives each menu item one of these ids.
const menuCommands = {
  print,
  open: chooseFile,
  save: saveNow,
  "toggle-edit": () => setMode(isEditing() ? "view" : "edit"),
  "export-docx": exportDocx,
  "toggle-sidebar": toggleSidebar,
  "text-actual": () => setFontSize(defaultFontSize),
  "text-bigger": () => setFontSize(fontSize() + 1),
  "text-smaller": () => setFontSize(fontSize() - 1),
};
listen("menu", (event) => menuCommands[event.payload]?.());

// Edit mode. The editor shows the Markdown source, and the preview beside
// it shows the result. The app saves each change, as macOS documents do.
let editorPath = null; // The file that the text in the editor belongs to.
let previewTimer = null;
let saveTimer = null;

function isEditing() {
  return document.body.dataset.mode === "edit";
}

function loadEditor() {
  editor.value = current.markdown;
  editorPath = current.path;
}

async function setMode(mode) {
  if (mode === "edit" && !current) return;
  if (mode === "view") await saveNow();
  document.body.dataset.mode = mode;
  for (const button of document.querySelectorAll("#mode button")) {
    button.setAttribute("aria-pressed", button.dataset.mode === mode);
  }
  if (mode === "edit") {
    loadEditor();
    editor.focus();
  }
}

async function saveNow() {
  if (saveTimer === null) return;
  clearTimeout(saveTimer);
  saveTimer = null;
  try {
    await invoke("save_document", { path: editorPath, markdown: editor.value });
  } catch (error) {
    showNotice(String(error));
  }
}

editor.addEventListener("input", () => {
  clearTimeout(previewTimer);
  previewTimer = setTimeout(async () => {
    showDocument(await invoke("render_markdown", { markdown: editor.value }), true);
    scrollTogether(editor, main);
  }, 150);
  clearTimeout(saveTimer);
  saveTimer = setTimeout(saveNow, 500);
});
window.addEventListener("blur", saveNow);

document.querySelector("#mode").addEventListener("click", (event) => {
  const button = event.target.closest("button");
  if (button) setMode(button.dataset.mode);
});

// Replace text through the browser's own edit command, so that Undo works.
function applyEdit(edit) {
  editor.focus();
  editor.setSelectionRange(edit.from, edit.to);
  document.execCommand(edit.insert ? "insertText" : "delete", false, edit.insert);
  editor.setSelectionRange(...edit.select);
}

function wrap(before, after) {
  applyEdit(wrapEdit(editor.value, editor.selectionStart, editor.selectionEnd, before, after));
}

function styleLines(style) {
  applyEdit(linesEdit(editor.value, editor.selectionStart, editor.selectionEnd, lineStyles[style]));
}

function insertBlock(before, after, placeholder) {
  applyEdit(blockEdit(editor.value, editor.selectionStart, editor.selectionEnd, before, after, placeholder));
}

function insertLink() {
  const address = "https://";
  const edit = wrapEdit(editor.value, editor.selectionStart, editor.selectionEnd, "[", `](${address})`);
  // With link text selected, the next thing to type is the address.
  const [start, end] = edit.select;
  if (end > start) edit.select = [end + 2, end + 2 + address.length];
  applyEdit(edit);
}

// The buttons of the format bar, by their `data-command`.
const formatCommands = {
  bold: () => wrap("**", "**"),
  italic: () => wrap("*", "*"),
  strike: () => wrap("~~", "~~"),
  highlight: () => wrap("==", "=="),
  code: () => wrap("`", "`"),
  link: insertLink,
  bullet: () => styleLines("bullet"),
  numbered: () => styleLines("numbered"),
  task: () => styleLines("task"),
  quote: () => styleLines("quote"),
  codeBlock: () => insertBlock("```\n", "\n```", "code"),
  table: () => insertBlock("| Column 1 | Column 2 |\n| --- | --- |\n| ", " |  |", "Cell"),
  rule: () => insertBlock("---", "", ""),
};

// The menus of the format bar, by their `data-menu`. Each gets the selected value.
const formatMenus = {
  style: styleLines,
  color: (color) => wrap("[", `]{.${color}}`),
  size: (size) => wrap("[", `]{.${size}}`),
  alert: (type) => insertBlock(`> [!${type}]\n> `, "", "Text"),
};

const formatBar = document.querySelector("#format-bar");
formatBar.addEventListener("click", (event) => {
  const button = event.target.closest("button");
  if (button) formatCommands[button.dataset.command]();
});
formatBar.addEventListener("change", (event) => {
  const menu = event.target;
  formatMenus[menu.dataset.menu](menu.value);
  // A menu is a list of commands. It goes back to its title after each one.
  menu.selectedIndex = 0;
});

const editorShortcuts = { b: "bold", i: "italic", k: "link" };
editor.addEventListener("keydown", (event) => {
  if (event.metaKey && editorShortcuts[event.key]) {
    event.preventDefault();
    formatCommands[editorShortcuts[event.key]]();
  } else if (event.key === "Tab") {
    event.preventDefault();
    document.execCommand("insertText", false, "  ");
  } else if (event.key === "Enter" && !event.shiftKey && !event.isComposing) {
    const edit = continueListEdit(editor.value, editor.selectionStart, editor.selectionEnd);
    if (edit) {
      event.preventDefault();
      applyEdit(edit);
    }
  }
});

// The editor and the preview scroll together. Each pane goes to the same
// fraction of its height as the other pane. The two heights are different,
// so a line and its result are near each other, but not always level.
let scrollFollower = null; // The pane that this code moved, so that its scroll event does not move the first pane back.

function scrollTogether(leader, follower) {
  if (!isEditing()) return;
  if (scrollFollower === leader) {
    scrollFollower = null;
    return;
  }
  const leaderRange = leader.scrollHeight - leader.clientHeight;
  const followerRange = follower.scrollHeight - follower.clientHeight;
  if (leaderRange <= 0) return;
  const target = Math.round((leader.scrollTop / leaderRange) * followerRange);
  if (target === Math.round(follower.scrollTop)) return;
  scrollFollower = follower;
  follower.scrollTop = target;
}

editor.addEventListener("scroll", () => scrollTogether(editor, main), { passive: true });
main.addEventListener("scroll", () => scrollTogether(main, editor), { passive: true });

// The splitter sets the share of the width that the editor gets.
const splitter = document.querySelector("#splitter");
const workspace = document.querySelector("#workspace");

function setEditorShare(percent) {
  const clamped = Math.min(80, Math.max(20, percent));
  workspace.style.setProperty("--editor-share", clamped + "%");
  localStorage.setItem("editorShare", clamped);
}

function editorShare() {
  return Number(localStorage.getItem("editorShare")) || 50;
}

setEditorShare(editorShare());
splitter.addEventListener("pointerdown", (event) => {
  splitter.setPointerCapture(event.pointerId);
  splitter.classList.add("dragging");
});
splitter.addEventListener("pointermove", (event) => {
  if (!splitter.hasPointerCapture(event.pointerId)) return;
  const bounds = workspace.getBoundingClientRect();
  setEditorShare(((event.clientX - bounds.left) / bounds.width) * 100);
});
splitter.addEventListener("pointerup", () => splitter.classList.remove("dragging"));
splitter.addEventListener("dblclick", () => setEditorShare(50));
splitter.addEventListener("keydown", (event) => {
  if (event.key === "ArrowLeft") setEditorShare(editorShare() - 2);
  if (event.key === "ArrowRight") setEditorShare(editorShare() + 2);
});

// Events from the Rust side and from the window.
let reloadTimer = null;
listen("directory-changed", () => {
  // One save makes many events. Wait until the events stop, then do one reload.
  clearTimeout(reloadTimer);
  reloadTimer = setTimeout(() => current && open(current.path), 100);
});
listen("open-file", (event) => open(event.payload));
listen("tauri://drag-enter", () => document.body.classList.add("dropping"));
listen("tauri://drag-leave", () => document.body.classList.remove("dropping"));
listen("tauri://drag-drop", (event) => {
  document.body.classList.remove("dropping");
  open(event.payload.paths[0]);
});

const startFile = await invoke("current_file");
if (startFile) open(startFile);
