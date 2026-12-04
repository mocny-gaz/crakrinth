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
