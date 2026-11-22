const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const { openUrl } = window.__TAURI__.opener;
const { getCurrentWindow } = window.__TAURI__.window;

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
    doc.textContent = String(error);
    return;
  }
  doc.innerHTML = current.html;
  // A reload of the same file keeps the position. A different file starts at the top.
  main.scrollTop = sameFile ? scrollTop : 0;
  getCurrentWindow().setTitle(current.name);
  showOutline();
  showFiles();
}

function showOutline() {
  outline.replaceChildren();
  for (const heading of doc.querySelectorAll("h1, h2, h3, h4")) {
    const link = document.createElement("a");
    link.textContent = heading.textContent;
    link.href = "#" + heading.id;
    link.className = "level-" + heading.tagName[1];
    outline.append(link);
  }
  markCurrentSection();
}

function showFiles() {
  files.replaceChildren();
  for (const file of current.files) {
    const link = document.createElement("a");
    link.textContent = file.name;
    link.href = "#";
    link.classList.toggle("current", file.path === current.path);
    link.addEventListener("click", (event) => {
      event.preventDefault();
      open(file.path);
    });
    files.append(link);
  }
}

// The current section is the last heading above the top quarter of the view.
function markCurrentSection() {
  const limit = main.getBoundingClientRect().top + main.clientHeight / 4;
  let currentId = null;
  for (const heading of doc.querySelectorAll("h1, h2, h3, h4")) {
    if (heading.getBoundingClientRect().top > limit) break;
    currentId = heading.id;
  }
  for (const link of outline.children) {
    link.classList.toggle("current", link.hash === "#" + currentId);
  }
}

function scrollToHeading(id) {
  document.getElementById(id)?.scrollIntoView({ behavior: "smooth" });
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
main.addEventListener("scroll", markCurrentSection, { passive: true });

// Text size and theme. localStorage keeps the two values between sessions.
const root = document.documentElement;

function setFontSize(size) {
  const clamped = Math.min(26, Math.max(12, size));
  root.style.setProperty("--font-size", clamped + "px");
  localStorage.setItem("fontSize", clamped);
}

function fontSize() {
  return Number(localStorage.getItem("fontSize")) || 17;
}

function isDark() {
  if (root.dataset.theme) return root.dataset.theme === "dark";
  return window.matchMedia("(prefers-color-scheme: dark)").matches;
}

setFontSize(fontSize());
if (localStorage.getItem("theme")) root.dataset.theme = localStorage.getItem("theme");

document.querySelector("#font-smaller").addEventListener("click", () => setFontSize(fontSize() - 1));
document.querySelector("#font-larger").addEventListener("click", () => setFontSize(fontSize() + 1));
document.querySelector("#theme").addEventListener("click", () => {
  root.dataset.theme = isDark() ? "light" : "dark";
  localStorage.setItem("theme", root.dataset.theme);
});
document.querySelector("#print").addEventListener("click", () => invoke("print"));

// Events from the Rust side and from the window.
let reloadTimer = null;
listen("directory-changed", () => {
  // One save makes many events. Wait until the events stop, then do one reload.
  clearTimeout(reloadTimer);
  reloadTimer = setTimeout(() => current && open(current.path), 100);
});
listen("open-file", (event) => open(event.payload));
listen("tauri://drag-drop", (event) => open(event.payload.paths[0]));

const startFile = await invoke("current_file");
if (startFile) open(startFile);
