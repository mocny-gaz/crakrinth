//! CurseForge as a second source of mods next to Modrinth.

mod client;
mod content;
mod mapping;
mod store;
mod types;

pub(crate) use self::client::CurseforgeClient;
pub(crate) use self::content::{
    annotate_content_items, install_mod, is_curseforge_file,
    mod_ids_in_instance, refresh_updates, switch_file, update_all,
    update_for_path,
};
pub use self::types::*;

use crate::state::extra_settings;
use sqlx::SqlitePool;
use std::sync::LazyLock;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

/// A key compiled into the build by the maintainers of this fork. A key the
/// user enters in the settings always wins over it.
const BUILD_KEY: Option<&str> = option_env!("CURSEFORGE_API_KEY");
const CATEGORY_TTL: Duration = Duration::from_secs(30 * 60);

static CATEGORY_CACHE: LazyLock<Mutex<Option<(Instant, Vec<CategoryOut>)>>> =
    LazyLock::new(|| Mutex::new(None));

fn input_error(message: impl Into<String>) -> crate::Error {
    crate::ErrorKind::InputError(message.into()).into()
}

/// Cleans up a pasted key and rejects text that cannot be one.
pub fn normalize_api_key(raw: &str) -> crate::Result<String> {
    let key = raw
        .trim()
        .trim_matches(|c| c == '"' || c == '\'' || c == '`')
        .trim();
    if key.len() < 16 || key.chars().any(char::is_whitespace) {
        return Err(input_error(
            "That does not look like a CurseForge API key. Copy the whole \
             key from the CurseForge console.",
        ));
    }
    Ok(key.to_string())
}

fn build_key() -> Option<String> {
    BUILD_KEY
        .map(str::trim)
        .filter(|key| !key.is_empty())
        .map(str::to_string)
}

async fn current_key(
    pool: &SqlitePool,
) -> crate::Result<Option<(String, &'static str)>> {
    if let Some(key) =
        extra_settings::get(pool, extra_settings::CURSEFORGE_API_KEY).await?
        && !key.trim().is_empty()
    {
        return Ok(Some((key, "user")));
    }
    Ok(build_key().map(|key| (key, "build")))
}

pub async fn key_status(pool: &SqlitePool) -> crate::Result<KeyStatus> {
    Ok(match current_key(pool).await? {
        Some((_, source)) => KeyStatus {
            configured: true,
            source: source.to_string(),
        },
        None => KeyStatus {
            configured: false,
            source: "none".to_string(),
        },
    })
}

/// Saves the key, or removes the saved key when `key` is empty or `None`.
pub async fn set_api_key(
    pool: &SqlitePool,
    key: Option<&str>,
) -> crate::Result<KeyStatus> {
    match key.map(str::trim).filter(|key| !key.is_empty()) {
        Some(key) => {
            let key = normalize_api_key(key)?;
            extra_settings::set(pool, extra_settings::CURSEFORGE_API_KEY, &key)
                .await?;
        }
        None => {
            extra_settings::delete(pool, extra_settings::CURSEFORGE_API_KEY)
                .await?
        }
    }
    key_status(pool).await
}

pub(crate) async fn client(
    pool: &SqlitePool,
) -> crate::Result<CurseforgeClient> {
    client_if_configured(pool).await.ok_or_else(|| {
        input_error(
            "CurseForge needs an API key. Add one in the CurseForge \
             settings. Keys are free at console.curseforge.com.",
        )
    })
}

pub(crate) async fn client_if_configured(
    pool: &SqlitePool,
) -> Option<CurseforgeClient> {
    match current_key(pool).await {
        Ok(Some((key, _))) => Some(CurseforgeClient::new(key)),
        _ => None,
    }
}

pub async fn search(
    pool: &SqlitePool,
    params: &SearchParams,
) -> crate::Result<SearchOut> {
    client(pool).await?.search(params).await
}

pub async fn categories(pool: &SqlitePool) -> crate::Result<Vec<CategoryOut>> {
    let mut cache = CATEGORY_CACHE.lock().await;
    if let Some((fetched_at, categories)) = cache.as_ref()
        && fetched_at.elapsed() < CATEGORY_TTL
    {
        return Ok(categories.clone());
    }

    let mut categories = client(pool)
        .await?
        .get_categories()
        .await?
        .iter()
        .filter(|category| category.is_class != Some(true))
        .map(mapping::to_category_out)
        .collect::<Vec<_>>();
    categories.sort_by(|a, b| a.name.cmp(&b.name));
    *cache = Some((Instant::now(), categories.clone()));
    Ok(categories)
}

pub async fn get_project(
    pool: &SqlitePool,
    mod_id: u64,
) -> crate::Result<ProjectOut> {
    let item = client(pool).await?.get_mod(mod_id).await?;
    Ok(mapping::to_project_out(&item))
}

pub async fn get_description(
    pool: &SqlitePool,
    mod_id: u64,
) -> crate::Result<String> {
    client(pool).await?.get_description(mod_id).await
}

pub async fn get_files(
    pool: &SqlitePool,
    mod_id: u64,
    game_version: Option<&str>,
    loader: Option<&str>,
    index: u32,
    page_size: u32,
) -> crate::Result<FilesOut> {
    let client = client(pool).await?;
    // Quilt also runs Fabric files, so the loader is filtered after the fact
    let quilt = loader.is_some_and(|l| l.eq_ignore_ascii_case("quilt"));
    let server_loader = if quilt { None } else { loader };
    let (files, total) = client
        .get_files(mod_id, game_version, server_loader, index, page_size)
        .await?;

    let files = files
        .iter()
        .filter(|file| match (quilt, game_version, loader) {
            (true, Some(version), Some(loader)) => {
                mapping::file_matches(file, version, loader)
            }
            _ => true,
        })
        .map(mapping::to_file_out)
        .collect::<Vec<_>>();
    Ok(FilesOut { files, total })
}

pub async fn installed_mod_ids(instance_id: &str) -> crate::Result<Vec<u64>> {
    let state = crate::State::get().await?;
    mod_ids_in_instance(instance_id, &state).await
}

pub async fn install(
    instance_id: &str,
    mod_id: u64,
    file_id: Option<u64>,
    replace_existing: bool,
    allow_incompatible: bool,
) -> crate::Result<InstallReport> {
    let state = crate::State::get().await?;
    let client = client(&state.pool).await?;
    install_mod(
        instance_id,
        &client,
        mod_id,
        file_id,
        replace_existing,
        allow_incompatible,
        &state,
    )
    .await
}

/// Checks CurseForge for newer files. Quietly does nothing without a key, so
/// Modrinth update checks never depend on it.
pub(crate) async fn refresh_updates_if_configured(
    instance_id: &str,
    state: &crate::State,
) {
    let Some(client) = client_if_configured(&state.pool).await else {
        return;
    };
    let check = refresh_updates(instance_id, &client, true, state);
    match tokio::time::timeout(std::time::Duration::from_secs(12), check).await
    {
        Ok(Ok(())) => {}
        Ok(Err(error)) => {
            tracing::warn!("CurseForge update check failed: {error}")
        }
        Err(_) => tracing::warn!("CurseForge update check timed out"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pasted_keys_are_cleaned_up() {
        let key = "$2a$10$abcdefghijklmnopqrstuvwxyz0123456789";
        assert_eq!(normalize_api_key(&format!("  {key}\n")).unwrap(), key);
        assert_eq!(normalize_api_key(&format!("\"{key}\"")).unwrap(), key);
    }

    #[test]
    fn obviously_wrong_keys_are_rejected() {
        assert!(normalize_api_key("").is_err());
        assert!(normalize_api_key("short").is_err());
        assert!(normalize_api_key("two words in here that are long").is_err());
    }

    #[tokio::test]
    async fn key_lifecycle() {
        use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
        let dir = tempfile::tempdir().unwrap();
        let pool = SqlitePoolOptions::new()
            .connect_with(
                SqliteConnectOptions::new()
                    .filename(dir.path().join("app.db"))
                    .create_if_missing(true),
            )
            .await
            .unwrap();
        sqlx::migrate!().run(&pool).await.unwrap();

        let before = key_status(&pool).await.unwrap();
        // The test build has no compiled key unless the environment sets one
        assert_eq!(before.configured, build_key().is_some());

        let key = "0123456789abcdef0123456789abcdef";
        let status = set_api_key(&pool, Some(key)).await.unwrap();
        assert!(status.configured);
        assert_eq!(status.source, "user");

        assert!(set_api_key(&pool, Some("bad key")).await.is_err());
        // A rejected key leaves the saved one alone
        assert_eq!(key_status(&pool).await.unwrap().source, "user");

        let status = set_api_key(&pool, Some("   ")).await.unwrap();
        assert_eq!(status.configured, build_key().is_some());
    }
}
