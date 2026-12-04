//! CurseForge as a second source of mods.

pub use crate::state::curseforge::{
    CategoryOut, FileOut, FilesOut, InstallReport, KeyStatus, ProjectOut,
    SearchOut, SearchParams,
};

#[tracing::instrument]
pub async fn key_status() -> crate::Result<KeyStatus> {
    let state = crate::State::get().await?;
    crate::state::curseforge::key_status(&state.pool).await
}

/// Saves the API key. An empty key removes the saved one.
#[tracing::instrument(skip(key))]
pub async fn set_api_key(key: Option<String>) -> crate::Result<KeyStatus> {
    let state = crate::State::get().await?;
    crate::state::curseforge::set_api_key(&state.pool, key.as_deref()).await
}

#[tracing::instrument]
pub async fn search(params: SearchParams) -> crate::Result<SearchOut> {
    let state = crate::State::get().await?;
    crate::state::curseforge::search(&state.pool, &params).await
}

#[tracing::instrument]
pub async fn categories() -> crate::Result<Vec<CategoryOut>> {
    let state = crate::State::get().await?;
    crate::state::curseforge::categories(&state.pool).await
}

#[tracing::instrument]
pub async fn get_project(mod_id: u64) -> crate::Result<ProjectOut> {
    let state = crate::State::get().await?;
    crate::state::curseforge::get_project(&state.pool, mod_id).await
}

#[tracing::instrument]
pub async fn get_description(mod_id: u64) -> crate::Result<String> {
    let state = crate::State::get().await?;
    crate::state::curseforge::get_description(&state.pool, mod_id).await
}

#[tracing::instrument]
pub async fn get_files(
    mod_id: u64,
    game_version: Option<String>,
    loader: Option<String>,
    index: u32,
    page_size: u32,
) -> crate::Result<FilesOut> {
    let state = crate::State::get().await?;
    crate::state::curseforge::get_files(
        &state.pool,
        mod_id,
        game_version.as_deref(),
        loader.as_deref(),
        index,
        page_size,
    )
    .await
}

/// Mod ids of the instance's files that came from CurseForge.
#[tracing::instrument]
pub async fn installed_mod_ids(instance_id: &str) -> crate::Result<Vec<u64>> {
    crate::state::curseforge::installed_mod_ids(instance_id).await
}

#[tracing::instrument]
pub async fn install(
    instance_id: &str,
    mod_id: u64,
    file_id: Option<u64>,
    replace_existing: bool,
    allow_incompatible: bool,
) -> crate::Result<InstallReport> {
    crate::state::curseforge::install(
        instance_id,
        mod_id,
        file_id,
        replace_existing,
        allow_incompatible,
    )
    .await
}
