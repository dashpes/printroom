mod export;
mod menu;
mod render;

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Default)]
struct AppState {
    /// The file that the window shows.
    current: Mutex<Option<PathBuf>>,
    /// The watcher for the directory of the current file.
    watcher: Mutex<Option<RecommendedWatcher>>,
}

#[derive(Serialize)]
struct Document {
    path: String,
    dir: String,
    name: String,
    /// The Markdown source. The editor shows it.
    markdown: String,
    html: String,
    /// The Markdown files in the same directory.
    files: Vec<FileEntry>,
}

#[derive(Serialize)]
struct FileEntry {
    name: String,
    path: String,
}

/// Return the file that the app must show. The front end calls this at start.
#[tauri::command]
fn current_file(state: State<AppState>) -> Option<String> {
    let current = state.current.lock().unwrap();
    current.as_deref().map(path_string)
}

/// Read a Markdown file, convert it to HTML, and start a watch on its directory.
#[tauri::command]
fn open_document(
    path: String,
    app: AppHandle,
    state: State<AppState>,
) -> Result<Document, String> {
    // The canonical path is necessary because the watcher reports canonical paths.
    let path = std::fs::canonicalize(&path).map_err(|e| format!("Cannot open {path}: {e}"))?;
    let markdown = std::fs::read_to_string(&path)
        .map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    let dir = path.parent().unwrap_or(Path::new("/")).to_path_buf();

    let mut current = state.current.lock().unwrap();
    let mut watcher = state.watcher.lock().unwrap();
    let dir_changed = current.as_deref().and_then(Path::parent) != Some(dir.as_path());
    if dir_changed || watcher.is_none() {
        *watcher = Some(watch_directory(&dir, app).map_err(|e| e.to_string())?);
    }
    *current = Some(path.clone());

    Ok(Document {
        html: render::render(&markdown),
        markdown,
        name: file_name(&path),
        files: markdown_files(&dir),
        dir: path_string(&dir),
        path: path_string(&path),
    })
}

/// Convert the text of the editor to HTML, for the preview.
#[tauri::command]
fn render_markdown(markdown: String) -> String {
    render::render_with_source_lines(&markdown)
}

/// Write the text of the editor to a Markdown file.
///
/// The front end gives the path, because the text belongs to the file that
/// the editor loaded. That file is not always the current file: a different
/// file can open while a save waits.
#[tauri::command]
fn save_document(path: String, markdown: String) -> Result<(), String> {
    let path = Path::new(&path);
    if !is_markdown(path) {
        return Err(format!("{} is not a Markdown file.", path.display()));
    }
    std::fs::write(path, markdown).map_err(|e| format!("Cannot save {}: {e}", path.display()))
}

/// Show a dialog where the user selects a Markdown file, then show that file.
#[tauri::command]
fn choose_file(app: AppHandle) {
    use tauri_plugin_dialog::DialogExt;

    let handle = app.clone();
    app.dialog()
        .file()
        .add_filter("Markdown", &["md", "markdown"])
        .pick_file(move |file| {
            if let Some(path) = file.and_then(|file| file.into_path().ok()) {
                show_file(&handle, path);
            }
        });
}

/// Show the system print dialog. On macOS, the dialog can save a PDF.
#[tauri::command]
fn print(window: tauri::WebviewWindow) -> Result<(), String> {
    window.print().map_err(|e| e.to_string())
}

/// Send a "directory-changed" event to the front end when a file in `dir` changes.
///
/// The watch is on the directory and not on the file. Many editors replace a
/// file when they save it, and a watch on the file stops at that moment.
fn watch_directory(dir: &Path, app: AppHandle) -> notify::Result<RecommendedWatcher> {
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        if event.is_ok_and(|event| !event.kind.is_access()) {
            let _ = app.emit("directory-changed", ());
        }
    })?;
    watcher.watch(dir, RecursiveMode::NonRecursive)?;
    Ok(watcher)
}

fn markdown_files(dir: &Path) -> Vec<FileEntry> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<FileEntry> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| is_markdown(path) && path.is_file())
        .map(|path| FileEntry {
            name: file_name(&path),
            path: path_string(&path),
        })
        .collect();
    files.sort_by_key(|file| file.name.to_lowercase());
    files
}

fn is_markdown(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            extension.eq_ignore_ascii_case("md") || extension.eq_ignore_ascii_case("markdown")
        })
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn path_string(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// Set the file that the app must show, and tell the front end.
fn show_file(app: &AppHandle, path: PathBuf) {
    let state = app.state::<AppState>();
    *state.current.lock().unwrap() = Some(path.clone());
    // The front end is possibly not ready. It then gets the file from `current_file`.
    let _ = app.emit("open-file", path_string(&path));
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .setup(|app| {
            app.set_menu(menu::build(app.handle())?)?;
            app.on_menu_event(|app, event| {
                let _ = app.emit("menu", event.id().as_ref());
            });
            // A file path as the first argument, from a terminal.
            if let Some(argument) = std::env::args().nth(1) {
                show_file(app.handle(), PathBuf::from(argument));
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            choose_file,
            current_file,
            open_document,
            print,
            render_markdown,
            save_document,
            export::export_docx
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|_app, _event| {
        // macOS sends the file as an event when Finder or `open` starts the app.
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Opened { urls } = _event {
            if let Some(path) = urls.iter().find_map(|url| url.to_file_path().ok()) {
                show_file(_app, path);
            }
        }
    });
}
