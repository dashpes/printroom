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
    let path = markdown_file(&path)?;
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

/// Return the canonical path of a Markdown file, or an error for any other
/// path.
///
/// A link in a document can name any path. Without this check, a click on
/// `[notes](/etc/passwd)` shows that file, and a link to a device file such
/// as `/dev/zero` never stops the read. The check is on the canonical path,
/// so a link with a Markdown name that goes to a different file fails too.
/// The watcher also needs the canonical path, because it reports those.
fn markdown_file(path: &str) -> Result<PathBuf, String> {
    let canonical = std::fs::canonicalize(path).map_err(|e| format!("Cannot open {path}: {e}"))?;
    if !is_markdown(&canonical) || !canonical.is_file() {
        return Err(format!("{} is not a Markdown file.", canonical.display()));
    }
    Ok(canonical)
}

/// Return the image file that an address from `render::show_local_images`
/// names, or `None` if the app must not show it.
///
/// `address_path` is the path of the address: a slash, then the path that
/// the document gives, encoded. The image must be an image file in the
/// directory of the document, or below it. A document is not trusted, and a
/// PDF of it can go to other persons. Thus a document cannot show an image
/// from a different part of the disk. The check is on the canonical path, so
/// `../` and a link to a different file fail.
fn image_file(document: &Path, address_path: &str) -> Option<PathBuf> {
    use percent_encoding::percent_decode_str;

    // The first decode removes the encoding of the renderer. The second
    // removes the encoding of the document, such as `%20` for a space.
    let written = percent_decode_str(address_path.strip_prefix('/')?).decode_utf8().ok()?;
    let relative = percent_decode_str(&written).decode_utf8().ok()?;

    let dir = std::fs::canonicalize(document.parent()?).ok()?;
    let image = std::fs::canonicalize(dir.join(relative.as_ref())).ok()?;
    let allowed = image.starts_with(&dir) && image.is_file() && image_type(&image).is_some();
    allowed.then_some(image)
}

/// Return the media type of an image file, from its extension.
fn image_type(path: &Path) -> Option<&'static str> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    match extension.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        "svg" => Some("image/svg+xml"),
        _ => None,
    }
}

/// The content security policy for an image file. An SVG can carry its
/// own styles, but no script, no request, and no form.
const IMAGE_POLICY: &str = "default-src 'none'; style-src 'unsafe-inline'; sandbox";

/// Answer a request of the webview for an image of the current document.
///
/// Tauri gives a page from a custom scheme the same access to the commands
/// as the page of the app. The app shows these files only in `<img>`, where
/// an SVG cannot run a script. The headers keep it so if a later change
/// loads such a file as a page: the policy permits no script and no
/// requests, and the browser must not guess a different type.
fn image_response(document: Option<PathBuf>, address_path: &str) -> tauri::http::Response<Vec<u8>> {
    let image = document.and_then(|document| image_file(&document, address_path));
    let content = image.and_then(|image| Some((image_type(&image)?, std::fs::read(&image).ok()?)));
    let response = tauri::http::Response::builder()
        .header("Content-Security-Policy", IMAGE_POLICY)
        .header("X-Content-Type-Options", "nosniff");
    let response = match content {
        Some((image_type, bytes)) => response.header("Content-Type", image_type).body(bytes),
        None => response.status(404).body(Vec::new()),
    };
    response.expect("the response has only constant headers")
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

/// Keep the window on the pages of the app.
///
/// The front end sends a click on a link to the browser. But the menu of
/// the webview has "Open Link", which does not make a click event, and the
/// webview then loads the web page in the window of the app.
fn stay_in_app<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("stay-in-app")
        .on_navigation(|_webview, url| is_app_url(url))
        .build()
}

/// The app has the address `tauri://localhost` on macOS and Linux, and
/// `http://tauri.localhost` on Windows. The check compares the scheme, the
/// host, and the port. A check of the host only also lets in a local web
/// server, such as `http://tauri.localhost:3000`.
fn is_app_url(url: &tauri::Url) -> bool {
    let origin = (url.scheme(), url.host_str(), url.port());
    origin == ("tauri", Some("localhost"), None) || origin == ("http", Some("tauri.localhost"), None)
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
        .plugin(stay_in_app())
        .manage(AppState::default())
        .register_uri_scheme_protocol(render::IMAGE_SCHEME, |context, request| {
            let state = context.app_handle().state::<AppState>();
            let document = state.current.lock().unwrap().clone();
            image_response(document, request.uri().path())
        })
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A new empty directory for one test.
    fn test_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("printroom-lib-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::canonicalize(dir).unwrap()
    }

    #[test]
    fn markdown_file_accepts_a_markdown_file() {
        let dir = test_dir("accept");
        for name in ["notes.md", "UPPER.MD", "long.markdown"] {
            let path = dir.join(name);
            std::fs::write(&path, "# Notes").unwrap();
            assert_eq!(markdown_file(path.to_str().unwrap()), Ok(path));
        }
    }

    #[test]
    fn markdown_file_refuses_other_files() {
        let dir = test_dir("refuse");
        let text = dir.join("secret.txt");
        std::fs::write(&text, "secret").unwrap();
        let folder = dir.join("folder.md");
        std::fs::create_dir(&folder).unwrap();
        for path in [text.as_path(), folder.as_path(), Path::new("/dev/zero"), Path::new("/etc/passwd")] {
            let result = markdown_file(path.to_str().unwrap());
            assert!(result.is_err(), "{result:?}");
        }
    }

    #[test]
    fn markdown_file_refuses_a_link_to_a_different_file() {
        let dir = test_dir("link");
        let text = dir.join("secret.txt");
        std::fs::write(&text, "secret").unwrap();
        let link = dir.join("notes.md");
        std::os::unix::fs::symlink(&text, &link).unwrap();
        assert!(markdown_file(link.to_str().unwrap()).is_err());
    }

    #[test]
    fn image_file_finds_an_image_in_the_directory_of_the_document() {
        let dir = test_dir("image");
        std::fs::create_dir(dir.join("figures")).unwrap();
        let document = dir.join("report.md");
        for name in ["chart.png", "figures/my plan.SVG"] {
            std::fs::write(dir.join(name), "image").unwrap();
        }
        assert_eq!(image_file(&document, "/chart%2Epng"), Some(dir.join("chart.png")));
        // The document gives this path as "figures/my%20plan.SVG".
        assert_eq!(
            image_file(&document, "/figures%2Fmy%2520plan%2ESVG"),
            Some(dir.join("figures/my plan.SVG"))
        );
    }

    #[test]
    fn image_file_refuses_other_files() {
        let dir = test_dir("image-refuse");
        let folder = dir.join("docs");
        std::fs::create_dir(&folder).unwrap();
        let document = folder.join("report.md");
        std::fs::write(dir.join("outside.png"), "image").unwrap();
        std::fs::write(folder.join("secret.txt"), "secret").unwrap();
        std::os::unix::fs::symlink(dir.join("outside.png"), folder.join("link.png")).unwrap();
        std::os::unix::fs::symlink(folder.join("secret.txt"), folder.join("text.png")).unwrap();
        for path in ["/%2E%2E%2Foutside%2Epng", "/link%2Epng", "/secret%2Etxt", "/text%2Epng", "/absent%2Epng", "/", ""] {
            assert_eq!(image_file(&document, path), None, "{path}");
        }
    }

    #[test]
    fn image_response_gives_the_image_or_not_found() {
        let dir = test_dir("image-response");
        std::fs::write(dir.join("chart.png"), "image").unwrap();
        let document = dir.join("report.md");

        let found = image_response(Some(document.clone()), "/chart%2Epng");
        assert_eq!(found.status(), 200);
        assert_eq!(found.headers()["Content-Type"], "image/png");
        assert_eq!(found.body(), b"image");
        assert_eq!(found.headers()["Content-Security-Policy"], IMAGE_POLICY);
        assert_eq!(found.headers()["X-Content-Type-Options"], "nosniff");

        assert_eq!(image_response(Some(document), "/absent%2Epng").status(), 404);
        assert_eq!(image_response(None, "/chart%2Epng").status(), 404);
    }

    #[test]
    fn only_the_pages_of_the_app_load_in_the_window() {
        let allowed = |url: &str| is_app_url(&url.parse().unwrap());
        assert!(allowed("tauri://localhost/index.html"));
        assert!(allowed("http://tauri.localhost/index.html"));
        assert!(!allowed("https://example.com/"));
        assert!(!allowed("http://localhost.example.com/"));
        assert!(!allowed("file:///etc/passwd"));
        assert!(!allowed("http://tauri.localhost:3000/"));
        assert!(!allowed("https://tauri.localhost/"));
        assert!(!allowed("tauri://example.com/"));
        assert!(!allowed("docimage://localhost/chart%2Esvg"));
    }
}
