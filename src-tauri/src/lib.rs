mod commands;
mod error;
mod models;
mod openrouter;
mod prompt;
mod sprite_sheet;
mod storage;

use openrouter::{OpenRouterClient, OpenRouterConfig};

#[derive(Clone)]
pub struct AppState {
    pub openrouter: OpenRouterClient,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let context = tauri::generate_context!();
    load_project_env(&context.config().identifier);

    let app_state = AppState {
        openrouter: OpenRouterClient::new(OpenRouterConfig::from_env()),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            commands::list_projects,
            commands::get_project,
            commands::create_project,
            commands::delete_project,
            commands::export_image_to_path,
            commands::generate_image,
            commands::edit_image,
        ])
        .run(context)
        .expect("error while running tauri application");
}

fn load_project_env(identifier: &str) {
    let Ok(cwd) = std::env::current_dir() else {
        return;
    };
    for root in cwd.ancestors() {
        let Ok(config) = std::fs::read(root.join("src-tauri/tauri.conf.json")) else {
            continue;
        };
        if let Ok(config) = serde_json::from_slice::<serde_json::Value>(&config) {
            if config["identifier"].as_str() == Some(identifier) {
                let _ = dotenvy::from_path(root.join(".env"));
            }
        }
        break;
    }
}
