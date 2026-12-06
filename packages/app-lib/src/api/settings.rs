//! Theseus settings management interface

pub use crate::{
    State,
    state::{Hooks, MemorySettings, Settings, WindowSize},
};

/// Gets entire settings
#[tracing::instrument]
pub async fn get() -> crate::Result<Settings> {
    let state = State::get().await?;
    let settings = Settings::get(&state.pool).await?;
    Ok(settings)
}

/// Sets entire settings
#[tracing::instrument]
pub async fn set(settings: Settings) -> crate::Result<()> {
    let state = State::get().await?;
    settings.update(&state.pool).await?;

    Ok(())
}

#[tracing::instrument]
pub async fn cancel_directory_change(
    app_identifier: &str,
) -> crate::Result<()> {
    // This is called to handle state initialization errors due to folder migrations
    // failing, so fetching a DB connection pool from `State::get` is not reliable here
    let pool = crate::state::db::connect(app_identifier).await?;
    let mut settings = Settings::get(&pool).await?;

    if let Some(prev_custom_dir) = settings.prev_custom_dir {
        settings.prev_custom_dir = None;
        settings.custom_dir = Some(prev_custom_dir);
    }

    settings.update(&pool).await?;

    Ok(())
}

/// Whether the Discord status shows the world or server being played
#[tracing::instrument]
pub async fn get_discord_friend_maker() -> crate::Result<bool> {
    let state = crate::State::get().await?;
    crate::state::extra_settings::get_bool(
        &state.pool,
        crate::state::extra_settings::DISCORD_FRIEND_MAKER,
        true,
    )
    .await
}

#[tracing::instrument]
pub async fn set_discord_friend_maker(enabled: bool) -> crate::Result<()> {
    let state = crate::State::get().await?;
    crate::state::extra_settings::set_bool(
        &state.pool,
        crate::state::extra_settings::DISCORD_FRIEND_MAKER,
        enabled,
    )
    .await?;
    crate::state::wake_presence_refresh();
    Ok(())
}

pub use crate::state::settings_share::{
    FilePreview as SharedSettingsPreview, Group as SharedSettingsGroup,
    ImportOutcome as SharedSettingsOutcome, UiSettings as SharedUiSettings,
};

fn shared_settings_path(path: &str) -> crate::Result<std::path::PathBuf> {
    let path = std::path::PathBuf::from(path);
    if path.as_os_str().is_empty() || path.is_dir() {
        return Err(crate::ErrorKind::InputError(
            "Pick a file for the settings.".to_string(),
        )
        .into());
    }
    Ok(path)
}

async fn read_shared_settings(
    path: &str,
) -> crate::Result<(crate::state::settings_share::SharedFile, Vec<String>)> {
    let path = shared_settings_path(path)?;
    let size = tokio::fs::metadata(&path).await?.len();
    if size > crate::state::settings_share::MAX_FILE_BYTES {
        return Err(crate::ErrorKind::InputError(
            "This file is too big to be a settings file.".to_string(),
        )
        .into());
    }
    let text = tokio::fs::read_to_string(&path).await.map_err(|_| {
        crate::ErrorKind::InputError(
            "This file could not be read as text.".to_string(),
        )
    })?;
    crate::state::settings_share::parse(&text)
}

/// Writes the shareable settings to a file. Accounts, keys, folders, hooks
/// and environment variables are never part of it.
#[tracing::instrument]
pub async fn export_shared_settings(
    path: &str,
    ui: SharedUiSettings,
) -> crate::Result<()> {
    let state = State::get().await?;
    let settings = Settings::get(&state.pool).await?;
    let friend_maker = crate::state::extra_settings::get_bool(
        &state.pool,
        crate::state::extra_settings::DISCORD_FRIEND_MAKER,
        true,
    )
    .await?;
    let file = crate::state::settings_share::build(
        &settings,
        friend_maker,
        &ui,
        env!("CARGO_PKG_VERSION"),
    );
    let json = crate::state::settings_share::to_json(&file)?;

    let mut path = shared_settings_path(path)?;
    if path.extension().is_none() {
        path.set_extension("json");
    }
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    tokio::fs::write(&path, json).await?;
    Ok(())
}

/// Reads a settings file without applying anything
#[tracing::instrument]
pub async fn preview_shared_settings(
    path: &str,
) -> crate::Result<SharedSettingsPreview> {
    let (file, notes) = read_shared_settings(path).await?;
    Ok(crate::state::settings_share::preview(&file, notes))
}

/// Applies the chosen groups of a settings file
#[tracing::instrument]
pub async fn import_shared_settings(
    path: &str,
    groups: Vec<SharedSettingsGroup>,
) -> crate::Result<SharedSettingsOutcome> {
    let (file, notes) = read_shared_settings(path).await?;
    let state = State::get().await?;
    let mut settings = Settings::get(&state.pool).await?;
    let extras =
        crate::state::settings_share::apply(&mut settings, &file, &groups);
    settings.update(&state.pool).await?;

    if let Some(friend_maker) = extras.friend_maker {
        crate::state::extra_settings::set_bool(
            &state.pool,
            crate::state::extra_settings::DISCORD_FRIEND_MAKER,
            friend_maker,
        )
        .await?;
        crate::state::wake_presence_refresh();
    }

    Ok(SharedSettingsOutcome {
        applied_groups: groups,
        ui: extras.ui,
        notes,
    })
}
