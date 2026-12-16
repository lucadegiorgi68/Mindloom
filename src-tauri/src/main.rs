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

#[tauri::command]
fn write_file(path: String, contents: String) -> Result<(), String> {
    mindmap_api::write_file(std::path::Path::new(&path), &contents)
}

#[tauri::command]
fn read_file(path: String) -> Result<String, String> {
    std::fs::read_to_string(&path).map_err(|e| format!("could not read {path}: {e}"))
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // Recovery copies and the list of recent files live here.
            let dir = app.path().app_data_dir()?;
            app.manage(App(Mutex::new(Session::with_files("Central idea", dir))));
            // Only now the window, which sends commands as soon as it loads.
            for config in &app.config().app.windows {
                tauri::WebviewWindowBuilder::from_config(app.handle(), config)?.build()?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![run_command, write_file, read_file])
        .run(tauri::generate_context!())
        .expect("error while running Mindloom");
}
