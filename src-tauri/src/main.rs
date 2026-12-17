// Hides the extra console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use mindmap_api::Session;
use std::sync::Mutex;
use tauri::{Manager, State};

struct App(Mutex<Session>);

/// Single entry point for every editing command. All behaviour lives in
/// `mindmap_api`, so this shell stays a thin wrapper.
#[tauri::command]
fn run_command(
    state: State<'_, App>,
    name: String,
    args: serde_json::Value,
) -> Result<serde_json::Value, String> {
    state
        .0
        .lock()
        .map_err(|_| "internal state is unavailable".to_string())?
        .invoke(&name, &args)
}

/// Opens the web address of a node in the browser of the computer. The page can
/// only name the node: `mindmap_api` gives the address, after checking its kind.
#[tauri::command]
fn open_link(state: State<'_, App>, id: u64) -> Result<(), String> {
    let found = run_command(state, "web_address".into(), serde_json::json!({ "id": id }))?;
    let address = found["address"].as_str().ok_or("this node has no address")?;
    tauri_plugin_opener::open_url(address, None::<&str>)
        .map_err(|e| format!("could not open {address}: {e}"))
}

#[tauri::command]
fn write_file(path: String, contents: String) -> Result<(), String> {
    mindmap_api::write_file(std::path::Path::new(&path), &contents)
}

#[tauri::command]
fn read_file(path: String) -> Result<String, String> {
    std::fs::read_to_string(&path).map_err(|e| format!("could not read {path}: {e}"))
}

/// The standard Quit item of macOS ends the app at once. Ours, with the same
/// key, closes the window instead, which asks about unsaved changes.
#[cfg(target_os = "macos")]
fn ask_before_quitting(app: &tauri::App) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem};
    let menu = Menu::default(app.handle())?;
    let items = menu.items()?;
    if let Some(app_menu) = items.first().and_then(|i| i.as_submenu()) {
        // Quit is the last item of the first menu.
        app_menu.remove_at(app_menu.items()?.len().saturating_sub(1))?;
        let name = format!("Quit {}", app.package_info().name);
        app_menu.append(&MenuItem::with_id(app, "quit", name, true, Some("Cmd+Q"))?)?;
    }
    app.set_menu(menu)?;
    app.on_menu_event(|app, event| {
        if event.id().0 != "quit" {
            return;
        }
        match app.get_webview_window("main") {
            Some(window) => {
                // The question must be seen.
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
                let _ = window.close();
            }
            None => app.exit(0),
        }
    });
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // Recovery copies and the list of recent files live here.
            let dir = app.path().app_data_dir()?;
            app.manage(App(Mutex::new(Session::with_files("Central idea", dir))));
            #[cfg(target_os = "macos")]
            ask_before_quitting(app)?;
            // Only now the window, which sends commands as soon as it loads.
            for config in &app.config().app.windows {
                tauri::WebviewWindowBuilder::from_config(app.handle(), config)?.build()?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![run_command, open_link, write_file, read_file])
        .run(tauri::generate_context!())
        .expect("error while running Mindloom");
}
