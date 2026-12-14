//! The desktop shell. All the work happens in the web frontend; Rust only provides the
//! window and the dialog and file-system plugins it uses for projects and the driver library.

/// Runs the app until its window closes.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .run(tauri::generate_context!())
        .expect("error while running drevezak");
}
