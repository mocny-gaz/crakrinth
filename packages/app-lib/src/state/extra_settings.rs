//! Small settings kept in `app_extra_settings`, next to the main settings.

use sqlx::SqlitePool;

pub const CURSEFORGE_API_KEY: &str = "curseforge.api_key";
pub const DISCORD_FRIEND_MAKER: &str = "discord.friend_maker";

pub async fn get(
    pool: &SqlitePool,
    key: &str,
) -> crate::Result<Option<String>> {
    Ok(sqlx::query_scalar::<_, String>(
        "SELECT value FROM app_extra_settings WHERE key = ?",
    )
    .bind(key)
    .fetch_optional(pool)
    .await?)
}

pub async fn set(
    pool: &SqlitePool,
    key: &str,
    value: &str,
) -> crate::Result<()> {
    sqlx::query(
        "INSERT INTO app_extra_settings (key, value) VALUES (?, ?)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value",
    )
    .bind(key)
    .bind(value)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn delete(pool: &SqlitePool, key: &str) -> crate::Result<()> {
    sqlx::query("DELETE FROM app_extra_settings WHERE key = ?")
        .bind(key)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn get_bool(
    pool: &SqlitePool,
    key: &str,
    default: bool,
) -> crate::Result<bool> {
    Ok(match get(pool, key).await?.as_deref() {
        Some("true") => true,
        Some("false") => false,
        _ => default,
    })
}

pub async fn set_bool(
    pool: &SqlitePool,
    key: &str,
    value: bool,
) -> crate::Result<()> {
    set(pool, key, if value { "true" } else { "false" }).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

    async fn test_pool() -> (SqlitePool, tempfile::TempDir) {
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
        (pool, dir)
    }

    #[tokio::test]
    async fn values_round_trip_and_delete() {
        let (pool, _dir) = test_pool().await;
        assert_eq!(get(&pool, "k").await.unwrap(), None);
        set(&pool, "k", "one").await.unwrap();
        set(&pool, "k", "two").await.unwrap();
        assert_eq!(get(&pool, "k").await.unwrap().as_deref(), Some("two"));
        delete(&pool, "k").await.unwrap();
        assert_eq!(get(&pool, "k").await.unwrap(), None);
    }

    #[tokio::test]
    async fn booleans_fall_back_to_the_default() {
        let (pool, _dir) = test_pool().await;
        assert!(get_bool(&pool, "flag", true).await.unwrap());
        assert!(!get_bool(&pool, "flag", false).await.unwrap());
        set_bool(&pool, "flag", false).await.unwrap();
        assert!(!get_bool(&pool, "flag", true).await.unwrap());
        set_bool(&pool, "flag", true).await.unwrap();
        assert!(get_bool(&pool, "flag", false).await.unwrap());
        // Anything unreadable counts as unset
        set(&pool, "flag", "maybe").await.unwrap();
        assert!(get_bool(&pool, "flag", true).await.unwrap());
    }
}
