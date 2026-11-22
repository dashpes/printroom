const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const { openUrl } = window.__TAURI__.opener;
const { getCurrentWindow } = window.__TAURI__.window;

const root = document.documentElement;
const main = document.querySelector("#main");
const doc = document.querySelector("#doc");
const outline = document.querySelector("#outline");
const files = document.querySelector("#files");

// The document that the window shows. `open_document` in lib.rs gives its fields.
let current = null;

async function open(path) {
  const sameFile = current && current.path === path;
  const scrollTop = main.scrollTop;
  try {
    current = await invoke("open_document", { path });
  } catch (error) {
    showError(String(error));
    return;
  }
  document.body.dataset.state = "document";
  doc.innerHTML = current.html;
  // A reload of the same file keeps the position. A different file starts at the top.
  main.scrollTop = sameFile ? scrollTop : 0;
  showTitle();
  showOutline();
  showFiles();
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
  "export-docx": exportDocx,
  "toggle-sidebar": toggleSidebar,
  "text-actual": () => setFontSize(defaultFontSize),
  "text-bigger": () => setFontSize(fontSize() + 1),
  "text-smaller": () => setFontSize(fontSize() - 1),
};
listen("menu", (event) => menuCommands[event.payload]?.());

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
