//! Storage for CurseForge identities of installed files, cached update checks
//! and the API key. These queries are runtime queries on purpose, so they do
//! not need regenerated offline query data.

use sqlx::{QueryBuilder, Sqlite, SqlitePool};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct InstalledRow {
    pub sha1: String,
    pub mod_id: i64,
    pub file_id: i64,
    pub slug: Option<String>,
    pub name: String,
    pub icon_url: Option<String>,
    pub author: Option<String>,
    pub website_url: Option<String>,
    pub version_name: String,
    pub file_name: String,
    pub file_date: Option<String>,
    pub release_type: i64,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct InstanceInstalledRow {
    pub relative_path: String,
    pub sha1: String,
    pub mod_id: i64,
    pub file_id: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpdateCheck {
    pub latest_file_id: Option<i64>,
    pub checked_at: i64,
}

pub async fn upsert_installed(
    pool: &SqlitePool,
    row: &InstalledRow,
) -> crate::Result<()> {
    sqlx::query(
        "INSERT INTO curseforge_installed_files
            (sha1, mod_id, file_id, slug, name, icon_url, author, website_url,
             version_name, file_name, file_date, release_type, installed_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT (sha1) DO UPDATE SET
            mod_id = excluded.mod_id,
            file_id = excluded.file_id,
            slug = excluded.slug,
            name = excluded.name,
            icon_url = excluded.icon_url,
            author = excluded.author,
            website_url = excluded.website_url,
            version_name = excluded.version_name,
            file_name = excluded.file_name,
            file_date = excluded.file_date,
            release_type = excluded.release_type",
    )
    .bind(&row.sha1)
    .bind(row.mod_id)
    .bind(row.file_id)
    .bind(&row.slug)
    .bind(&row.name)
    .bind(&row.icon_url)
    .bind(&row.author)
    .bind(&row.website_url)
    .bind(&row.version_name)
    .bind(&row.file_name)
    .bind(&row.file_date)
    .bind(row.release_type)
    .bind(chrono::Utc::now().timestamp())
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn get_installed_by_sha1(
    pool: &SqlitePool,
    sha1s: &[String],
) -> crate::Result<HashMap<String, InstalledRow>> {
    let mut found = HashMap::new();
    for chunk in sha1s.chunks(400) {
        if chunk.is_empty() {
            continue;
        }
        let mut builder: QueryBuilder<Sqlite> = QueryBuilder::new(
            "SELECT sha1, mod_id, file_id, slug, name, icon_url, author,
                    website_url, version_name, file_name, file_date,
                    release_type
             FROM curseforge_installed_files WHERE sha1 IN (",
        );
        let mut separated = builder.separated(", ");
        for sha1 in chunk {
            separated.push_bind(sha1.to_ascii_lowercase());
        }
        separated.push_unseparated(")");
        let rows = builder
            .build_query_as::<InstalledRow>()
            .fetch_all(pool)
            .await?;
        for row in rows {
            found.insert(row.sha1.clone(), row);
        }
    }
    Ok(found)
}

/// Files of an instance that came from CurseForge, with their current paths.
pub async fn get_instance_installed(
    pool: &SqlitePool,
    instance_id: &str,
) -> crate::Result<Vec<InstanceInstalledRow>> {
    Ok(sqlx::query_as::<_, InstanceInstalledRow>(
        "SELECT f.relative_path AS relative_path, c.sha1 AS sha1,
                c.mod_id AS mod_id, c.file_id AS file_id
         FROM instance_files f
         JOIN curseforge_installed_files c ON c.sha1 = f.sha1
         WHERE f.instance_id = ? AND f.missing = 0
         ORDER BY f.relative_path",
    )
    .bind(instance_id)
    .fetch_all(pool)
    .await?)
}

pub async fn get_update_check(
    pool: &SqlitePool,
    mod_id: i64,
    game_version: &str,
    loader: &str,
    channel: &str,
) -> crate::Result<Option<UpdateCheck>> {
    let row = sqlx::query_as::<_, (Option<i64>, i64)>(
        "SELECT latest_file_id, checked_at FROM curseforge_update_checks
         WHERE mod_id = ? AND game_version = ? AND loader = ? AND channel = ?",
    )
    .bind(mod_id)
    .bind(game_version)
    .bind(loader)
    .bind(channel)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|(latest_file_id, checked_at)| UpdateCheck {
        latest_file_id,
        checked_at,
    }))
}

pub async fn set_update_check(
    pool: &SqlitePool,
    mod_id: i64,
    game_version: &str,
    loader: &str,
    channel: &str,
    latest_file_id: Option<i64>,
) -> crate::Result<()> {
    sqlx::query(
        "INSERT INTO curseforge_update_checks
            (mod_id, game_version, loader, channel, latest_file_id, checked_at)
         VALUES (?, ?, ?, ?, ?, ?)
         ON CONFLICT (mod_id, game_version, loader, channel) DO UPDATE SET
            latest_file_id = excluded.latest_file_id,
            checked_at = excluded.checked_at",
    )
    .bind(mod_id)
    .bind(game_version)
    .bind(loader)
    .bind(channel)
    .bind(latest_file_id)
    .bind(chrono::Utc::now().timestamp())
    .execute(pool)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

    async fn test_pool() -> (SqlitePool, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let options = SqliteConnectOptions::new()
            .filename(dir.path().join("app.db"))
            .create_if_missing(true);
        let pool = SqlitePoolOptions::new()
            // One connection, so the foreign key pragma below applies to it
            .max_connections(1)
            .connect_with(options)
            .await
            .unwrap();
        sqlx::migrate!().run(&pool).await.unwrap();
        (pool, dir)
    }

    fn row(sha1: &str, mod_id: i64, file_id: i64) -> InstalledRow {
        InstalledRow {
            sha1: sha1.to_string(),
            mod_id,
            file_id,
            slug: Some("slug".into()),
            name: "Name".into(),
            icon_url: None,
            author: Some("someone".into()),
            website_url: None,
            version_name: "1.0".into(),
            file_name: "a.jar".into(),
            file_date: None,
            release_type: 1,
        }
    }

    #[tokio::test]
    async fn installed_rows_upsert_and_lookup() {
        let (pool, _dir) = test_pool().await;
        upsert_installed(&pool, &row("aa", 1, 10)).await.unwrap();
        upsert_installed(&pool, &row("bb", 2, 20)).await.unwrap();
        // Same file again with new metadata replaces the row
        let mut changed = row("aa", 1, 11);
        changed.name = "Renamed".into();
        upsert_installed(&pool, &changed).await.unwrap();

        let found = get_installed_by_sha1(
            &pool,
            &["AA".to_string(), "bb".to_string(), "cc".to_string()],
        )
        .await
        .unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(found["aa"].file_id, 11);
        assert_eq!(found["aa"].name, "Renamed");
        assert!(!found.contains_key("cc"));
        assert!(get_installed_by_sha1(&pool, &[]).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn lookup_handles_more_hashes_than_one_chunk() {
        let (pool, _dir) = test_pool().await;
        upsert_installed(&pool, &row("target", 1, 1)).await.unwrap();
        let mut hashes = (0..1000).map(|i| format!("h{i}")).collect::<Vec<_>>();
        hashes.push("target".to_string());
        let found = get_installed_by_sha1(&pool, &hashes).await.unwrap();
        assert_eq!(found.len(), 1);
    }

    #[tokio::test]
    async fn update_checks_round_trip() {
        let (pool, _dir) = test_pool().await;
        assert!(
            get_update_check(&pool, 1, "1.20.1", "fabric", "release")
                .await
                .unwrap()
                .is_none()
        );
        set_update_check(&pool, 1, "1.20.1", "fabric", "release", Some(99))
            .await
            .unwrap();
        let check = get_update_check(&pool, 1, "1.20.1", "fabric", "release")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(check.latest_file_id, Some(99));
        set_update_check(&pool, 1, "1.20.1", "fabric", "release", None)
            .await
            .unwrap();
        let check = get_update_check(&pool, 1, "1.20.1", "fabric", "release")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(check.latest_file_id, None);
        // Different loader is a different row
        assert!(
            get_update_check(&pool, 1, "1.20.1", "forge", "release")
                .await
                .unwrap()
                .is_none()
        );
    }

    #[tokio::test]
    async fn instance_join_only_returns_present_files() {
        let (pool, _dir) = test_pool().await;
        // The join reads instance_files, so only the columns it needs are set
        sqlx::query("PRAGMA foreign_keys = OFF")
            .execute(&pool)
            .await
            .unwrap();
        for (id, path, sha1, missing) in [
            ("f1", "mods/a.jar", "aa", 0),
            ("f2", "mods/b.jar.disabled", "bb", 0),
            ("f3", "mods/gone.jar", "cc", 1),
            ("f4", "mods/other.jar", "dd", 0),
        ] {
            sqlx::query(
                "INSERT INTO instance_files
                    (id, instance_id, relative_path, file_name, enabled, sha1,
                     size, missing, added_at, modified_at)
                 VALUES (?, 'inst', ?, 'x', 1, ?, 1, ?, 0, 0)",
            )
            .bind(id)
            .bind(path)
            .bind(sha1)
            .bind(missing)
            .execute(&pool)
            .await
            .unwrap();
        }
        for sha in ["aa", "bb", "cc"] {
            upsert_installed(&pool, &row(sha, 1, 1)).await.unwrap();
        }
        let rows = get_instance_installed(&pool, "inst").await.unwrap();
        let paths = rows
            .iter()
            .map(|r| r.relative_path.as_str())
            .collect::<Vec<_>>();
        assert_eq!(paths, vec!["mods/a.jar", "mods/b.jar.disabled"]);
        assert!(
            get_instance_installed(&pool, "nope")
                .await
                .unwrap()
                .is_empty()
        );
    }
}
