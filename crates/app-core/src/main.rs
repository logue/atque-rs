// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod command;
/// File access, shared with the `atque` command. The `atque` library itself
/// never touches the file system.
#[path = "../../atque/src/bin/atque/files.rs"]
mod files;
mod settings;

fn main() {
    tauri::Builder::default()
        // Initialize Tauri plugins
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_os::init())
        .plugin(tauri_plugin_log::Builder::new().build())
        .manage(command::Editor::default())
        // Register command handlers
        .invoke_handler(tauri::generate_handler![
            command::get_app_version,
            command::import_terminal_colors,
            command::lint_terminals,
            command::load_terminal_colors,
            command::merge_scenario,
            command::open_terminals,
            command::preview_terminals,
            command::read_terminals,
            command::save_terminal_colors,
            command::save_terminals,
            command::split_scenario,
            command::terminal_picture
        ])
        .setup(|app| {
            // Initialize logging system with app handle
            atque_desktop_lib::init_logging(app.handle().clone());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
