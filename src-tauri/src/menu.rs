//! The menu bar.
//!
//! A custom item has an id. `lib.rs` sends the id to the front end in a
//! "menu" event, and `main.js` runs the command for that id.

use tauri::menu::{Menu, MenuItem, MenuItemBuilder, SubmenuBuilder};
use tauri::{AppHandle, Wry};

pub fn build(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let item = |id: &str, text: &str, shortcut: &str| -> tauri::Result<MenuItem<Wry>> {
        MenuItemBuilder::with_id(id, text)
            .accelerator(shortcut)
            .build(app)
    };

    let app_menu = SubmenuBuilder::new(app, "mdview")
        .about(None)
        .separator()
        .services()
        .separator()
        .hide()
        .hide_others()
        .show_all()
        .separator()
        .quit()
        .build()?;

    let file = SubmenuBuilder::new(app, "File")
        .item(&item("open", "Open…", "CmdOrCtrl+O")?)
        .separator()
        .item(&item("export-docx", "Export as Word…", "CmdOrCtrl+Shift+E")?)
        .item(&item("print", "Print…", "CmdOrCtrl+P")?)
        .separator()
        .close_window()
        .build()?;

    let edit = SubmenuBuilder::new(app, "Edit")
        .copy()
        .select_all()
        .build()?;

    let view = SubmenuBuilder::new(app, "View")
        .item(&item("toggle-sidebar", "Show or Hide Sidebar", "Ctrl+Cmd+S")?)
        .separator()
        .item(&item("text-actual", "Actual Size", "CmdOrCtrl+0")?)
        .item(&item("text-bigger", "Make Text Bigger", "CmdOrCtrl+=")?)
        .item(&item("text-smaller", "Make Text Smaller", "CmdOrCtrl+-")?)
        .separator()
        .fullscreen()
        .build()?;

    let window = SubmenuBuilder::new(app, "Window")
        .minimize()
        .maximize()
        .build()?;

    Menu::with_items(app, &[&app_menu, &file, &edit, &view, &window])
}
