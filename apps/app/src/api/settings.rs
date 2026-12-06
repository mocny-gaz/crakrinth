use crate::api::Result;
use tauri::Runtime;
use theseus::prelude::*;

pub fn init<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("settings")
        .invoke_handler(tauri::generate_handler![
            settings_get,
            settings_set,
            settings_get_discord_friend_maker,
            settings_set_discord_friend_maker,
            settings_export_shared,
            settings_preview_shared,
            settings_import_shared,
            cancel_directory_change
        ])
        .build()
}

// Get full settings
// invoke('plugin:settings|settings_get')
#[tauri::command]
pub async fn settings_get() -> Result<Settings> {
    let res = settings::get().await?;
    Ok(res)
}

// Set full settings
// invoke('plugin:settings|settings_set', settings)
#[tauri::command]
pub async fn settings_set(settings: Settings) -> Result<()> {
    settings::set(settings).await?;
    Ok(())
}

#[tauri::command]
pub async fn cancel_directory_change<R: Runtime>(
    app: tauri::AppHandle<R>,
) -> Result<()> {
    let identifier = &app.config().identifier;
    settings::cancel_directory_change(identifier).await?;
    Ok(())
}

/// Whether the Discord status shows the world or server being played
#[tauri::command]
pub async fn settings_get_discord_friend_maker() -> Result<bool> {
    Ok(settings::get_discord_friend_maker().await?)
}

#[tauri::command]
pub async fn settings_set_discord_friend_maker(enabled: bool) -> Result<()> {
    settings::set_discord_friend_maker(enabled).await?;
    Ok(())
}

/// Writes the shareable settings to a file
#[tauri::command]
pub async fn settings_export_shared(
    path: &str,
    ui: settings::SharedUiSettings,
) -> Result<()> {
    settings::export_shared_settings(path, ui).await?;
    Ok(())
}

/// Reads a settings file without applying it
#[tauri::command]
pub async fn settings_preview_shared(
    path: &str,
) -> Result<settings::SharedSettingsPreview> {
    Ok(settings::preview_shared_settings(path).await?)
}

/// Applies the chosen groups of a settings file
#[tauri::command]
pub async fn settings_import_shared(
    path: &str,
    groups: Vec<settings::SharedSettingsGroup>,
) -> Result<settings::SharedSettingsOutcome> {
    Ok(settings::import_shared_settings(path, groups).await?)
}
