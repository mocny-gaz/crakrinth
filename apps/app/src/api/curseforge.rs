use crate::api::Result;
use theseus::curseforge::{
    CategoryOut, FilesOut, InstallReport, KeyStatus, ProjectOut, SearchOut,
    SearchParams,
};

pub fn init<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("curseforge")
        .invoke_handler(tauri::generate_handler![
            curseforge_key_status,
            curseforge_set_api_key,
            curseforge_search,
            curseforge_categories,
            curseforge_get_project,
            curseforge_get_description,
            curseforge_get_files,
            curseforge_installed_mod_ids,
            curseforge_install,
        ])
        .build()
}

/// Whether an API key is available, and where it comes from
#[tauri::command]
pub async fn curseforge_key_status() -> Result<KeyStatus> {
    Ok(theseus::curseforge::key_status().await?)
}

/// Saves the API key. An empty key removes the saved one.
#[tauri::command]
pub async fn curseforge_set_api_key(key: Option<String>) -> Result<KeyStatus> {
    Ok(theseus::curseforge::set_api_key(key).await?)
}

#[tauri::command]
pub async fn curseforge_search(params: SearchParams) -> Result<SearchOut> {
    Ok(theseus::curseforge::search(params).await?)
}

#[tauri::command]
pub async fn curseforge_categories() -> Result<Vec<CategoryOut>> {
    Ok(theseus::curseforge::categories().await?)
}

#[tauri::command]
pub async fn curseforge_get_project(mod_id: u64) -> Result<ProjectOut> {
    Ok(theseus::curseforge::get_project(mod_id).await?)
}

#[tauri::command]
pub async fn curseforge_get_description(mod_id: u64) -> Result<String> {
    Ok(theseus::curseforge::get_description(mod_id).await?)
}

#[tauri::command]
pub async fn curseforge_get_files(
    mod_id: u64,
    game_version: Option<String>,
    loader: Option<String>,
    index: u32,
    page_size: u32,
) -> Result<FilesOut> {
    Ok(theseus::curseforge::get_files(
        mod_id,
        game_version,
        loader,
        index,
        page_size,
    )
    .await?)
}

#[tauri::command]
pub async fn curseforge_installed_mod_ids(
    instance_id: &str,
) -> Result<Vec<u64>> {
    Ok(theseus::curseforge::installed_mod_ids(instance_id).await?)
}

#[tauri::command]
pub async fn curseforge_install(
    instance_id: &str,
    mod_id: u64,
    file_id: Option<u64>,
    replace_existing: bool,
    allow_incompatible: bool,
) -> Result<InstallReport> {
    Ok(theseus::curseforge::install(
        instance_id,
        mod_id,
        file_id,
        replace_existing,
        allow_incompatible,
    )
    .await?)
}
