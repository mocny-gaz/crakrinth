//! Pure functions that translate between CurseForge data and what the rest of
//! the app uses. Nothing here touches the network or the database.

use super::types::*;
use crate::state::ReleaseChannel;
use chrono::DateTime;
use std::cmp::Ordering;

pub fn loader_to_cf(loader: &str) -> Option<u32> {
    match loader.to_ascii_lowercase().as_str() {
        "forge" => Some(1),
        "fabric" => Some(4),
        "quilt" => Some(5),
        "neoforge" => Some(6),
        _ => None,
    }
}

pub fn cf_to_loader(id: u32) -> Option<&'static str> {
    match id {
        1 => Some("forge"),
        4 => Some("fabric"),
        5 => Some("quilt"),
        6 => Some("neoforge"),
        _ => None,
    }
}

/// Loaders a mod file written for `loader` can be installed for, best first.
/// Quilt loads Fabric mods, so a Quilt instance falls back to Fabric files.
pub fn loader_candidates(loader: &str) -> Vec<&'static str> {
    match loader.to_ascii_lowercase().as_str() {
        "quilt" => vec!["quilt", "fabric"],
        "fabric" => vec!["fabric"],
        "forge" => vec!["forge"],
        "neoforge" => vec!["neoforge"],
        _ => vec![],
    }
}

/// CurseForge tags files with plain strings in `gameVersions`, for example
/// `["1.20.1", "Fabric", "Client", "Server"]`. This returns the loaders.
pub fn loaders_in_game_versions(game_versions: &[String]) -> Vec<String> {
    let mut loaders = Vec::new();
    for entry in game_versions {
        let lowered = entry.trim().to_ascii_lowercase();
        if loader_to_cf(&lowered).is_some() && !loaders.contains(&lowered) {
            loaders.push(lowered);
        }
    }
    loaders
}

/// The Minecraft versions in a `gameVersions` list.
pub fn minecraft_versions(game_versions: &[String]) -> Vec<String> {
    let mut versions = Vec::new();
    for entry in game_versions {
        let entry = entry.trim();
        if entry.chars().next().is_some_and(|c| c.is_ascii_digit())
            && !versions.iter().any(|existing| existing == entry)
        {
            versions.push(entry.to_string());
        }
    }
    versions
}

pub fn release_type_name(release_type: u32) -> &'static str {
    match release_type {
        2 => "beta",
        3 => "alpha",
        _ => "release",
    }
}

pub fn allowed_release_types(channel: ReleaseChannel) -> &'static [u32] {
    match channel {
        ReleaseChannel::Release => &[1],
        ReleaseChannel::Beta => &[1, 2],
        ReleaseChannel::Alpha => &[1, 2, 3],
    }
}

/// `(sortField, sortOrder)` for the sort names the browse page uses.
pub fn sort_params(sort: &str) -> (u32, &'static str) {
    match sort {
        // Featured
        "relevance" | "" => (1, "desc"),
        "downloads" => (6, "desc"),
        // CurseForge has no follower count, popularity is the closest sort
        "follows" => (2, "desc"),
        "newest" => (11, "desc"),
        "updated" => (3, "desc"),
        _ => (1, "desc"),
    }
}

fn file_matches_loader(file: &CfFile, candidate: &str) -> bool {
    let loaders = loaders_in_game_versions(&file.game_versions);
    // Old files carry no loader tag. They were returned for a loader filtered
    // request, so they are not rejected here.
    loaders.is_empty() || loaders.iter().any(|loader| loader == candidate)
}

pub fn file_matches(file: &CfFile, game_version: &str, loader: &str) -> bool {
    file.game_versions
        .iter()
        .any(|version| version.trim() == game_version)
        && loader_candidates(loader)
            .iter()
            .any(|candidate| file_matches_loader(file, candidate))
}

fn file_time(file: &CfFile) -> i64 {
    DateTime::parse_from_rfc3339(&file.file_date)
        .map(|date| date.timestamp_millis())
        .unwrap_or(0)
}

fn newest_first(a: &&CfFile, b: &&CfFile) -> Ordering {
    file_time(b)
        .cmp(&file_time(a))
        .then_with(|| b.id.cmp(&a.id))
}

/// The newest available file for the game version and loader whose release
/// type the update channel allows. Loader candidates are tried in order, so a
/// native Quilt file wins over a Fabric one.
pub fn pick_best_file<'a>(
    files: &'a [CfFile],
    game_version: &str,
    loader: &str,
    channel: ReleaseChannel,
) -> Option<&'a CfFile> {
    let allowed = allowed_release_types(channel);
    for candidate in loader_candidates(loader) {
        let best = files
            .iter()
            .filter(|file| file.is_available)
            .filter(|file| allowed.contains(&file.release_type))
            .filter(|file| {
                file.game_versions
                    .iter()
                    .any(|version| version.trim() == game_version)
            })
            .filter(|file| file_matches_loader(file, candidate))
            .min_by(newest_first);
        if best.is_some() {
            return best;
        }
    }
    None
}

/// The highest file id in `latestFilesIndexes` for the game version, loader
/// and channel. File ids grow with every upload, so the highest is the newest.
pub fn pick_latest_index(
    indexes: &[CfFileIndex],
    game_version: &str,
    loader: &str,
    channel: ReleaseChannel,
) -> Option<u64> {
    let allowed = allowed_release_types(channel);
    for candidate in loader_candidates(loader) {
        let Some(cf_loader) = loader_to_cf(candidate) else {
            continue;
        };
        let best = indexes
            .iter()
            .filter(|index| index.game_version.trim() == game_version)
            .filter(|index| index.mod_loader == Some(cf_loader))
            .filter(|index| allowed.contains(&index.release_type))
            .map(|index| index.file_id)
            .max();
        if best.is_some() {
            return best;
        }
    }
    None
}

/// Only HTTPS downloads from CurseForge's own CDN hosts are accepted, so a
/// malformed or hijacked API response cannot point the app anywhere else.
pub fn is_trusted_download_url(url: &str) -> bool {
    let Ok(parsed) = url::Url::parse(url) else {
        return false;
    };
    if parsed.scheme() != "https" {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let host = host.to_ascii_lowercase();
    host == "forgecdn.net"
        || host.ends_with(".forgecdn.net")
        || host == "curseforge.com"
        || host.ends_with(".curseforge.com")
}

pub fn file_sha1(file: &CfFile) -> Option<String> {
    file.hashes
        .iter()
        .find(|hash| hash.algo == 1 && !hash.value.is_empty())
        .map(|hash| hash.value.to_ascii_lowercase())
}

/// `relationType` 3 is a required dependency.
pub fn required_dependency_ids(file: &CfFile) -> Vec<u64> {
    let mut ids = Vec::new();
    for dependency in &file.dependencies {
        if dependency.relation_type == 3
            && dependency.mod_id != 0
            && !ids.contains(&dependency.mod_id)
        {
            ids.push(dependency.mod_id);
        }
    }
    ids
}

pub fn normalize_name(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Whether a dependency looks like it is already installed under another
/// source. Two copies of the same mod make Fabric and Forge refuse to start,
/// so this errs on the side of not installing a second copy.
pub fn looks_installed(
    dependency_slug: &str,
    dependency_name: &str,
    installed_names: &[String],
) -> bool {
    let slug = normalize_name(dependency_slug);
    let name = normalize_name(dependency_name);
    installed_names.iter().any(|installed| {
        let installed = normalize_name(installed);
        if installed.is_empty() {
            return false;
        }
        (slug.len() >= 4 && installed.contains(&slug))
            || (name.len() >= 4 && installed.contains(&name))
            || installed == slug
            || installed == name
    })
}

/// Whether a mod may already be in the instance from another source. Looser
/// than `looks_installed` on purpose: it only raises a warning, so a false
/// alarm costs a glance while a missed duplicate costs a crashing game.
pub fn possibly_installed(
    slug: &str,
    name: &str,
    installed_names: &[String],
) -> bool {
    let slug = normalize_name(slug);
    let name = normalize_name(name);
    installed_names.iter().any(|installed| {
        let installed = normalize_name(installed);
        if installed.is_empty() {
            return false;
        }
        (slug.len() >= 4 && installed.starts_with(&slug))
            || (name.len() >= 4 && installed.starts_with(&name))
            || installed == slug
            || installed == name
    })
}

fn compare_versions(a: &str, b: &str) -> Ordering {
    let parse = |value: &str| -> Vec<u64> {
        value
            .split(|c: char| !c.is_ascii_digit())
            .filter(|part| !part.is_empty())
            .map(|part| part.parse().unwrap_or(0))
            .collect()
    };
    parse(a).cmp(&parse(b)).then_with(|| a.cmp(b))
}

fn icon_of(asset: &Option<CfAsset>) -> Option<String> {
    let asset = asset.as_ref()?;
    asset
        .thumbnail_url
        .clone()
        .filter(|url| !url.is_empty())
        .or_else(|| asset.url.clone().filter(|url| !url.is_empty()))
}

pub fn to_category_out(category: &CfCategory) -> CategoryOut {
    CategoryOut {
        id: category.id,
        name: category.name.clone(),
        slug: category.slug.clone(),
        icon_url: category.icon_url.clone().filter(|url| !url.is_empty()),
        parent_category_id: category.parent_category_id,
        is_class: category.is_class.unwrap_or(false),
    }
}

pub fn to_project_out(item: &CfMod) -> ProjectOut {
    let mut game_versions = Vec::new();
    let mut loaders: Vec<String> = Vec::new();

    for index in &item.latest_files_indexes {
        let version = index.game_version.trim();
        if !version.is_empty() && !game_versions.iter().any(|v| v == version) {
            game_versions.push(version.to_string());
        }
        if let Some(loader) = index.mod_loader.and_then(cf_to_loader)
            && !loaders.iter().any(|l| l == loader)
        {
            loaders.push(loader.to_string());
        }
    }
    if game_versions.is_empty() {
        for file in &item.latest_files {
            for version in minecraft_versions(&file.game_versions) {
                if !game_versions.contains(&version) {
                    game_versions.push(version);
                }
            }
            for loader in loaders_in_game_versions(&file.game_versions) {
                if !loaders.contains(&loader) {
                    loaders.push(loader);
                }
            }
        }
    }
    game_versions.sort_by(|a, b| compare_versions(b, a));

    let links = item.links.clone().unwrap_or_default();
    let website_url = links
        .website_url
        .clone()
        .filter(|url| !url.is_empty())
        .unwrap_or_else(|| {
            format!(
                "https://www.curseforge.com/minecraft/mc-mods/{}",
                item.slug
            )
        });
    let authors = item
        .authors
        .iter()
        .map(|author| AuthorOut {
            id: author.id,
            name: author.name.clone(),
            url: author.url.clone(),
        })
        .collect::<Vec<_>>();

    ProjectOut {
        mod_id: item.id,
        project_id: prefixed_id(item.id),
        slug: item.slug.clone(),
        title: item.name.clone(),
        summary: item.summary.clone(),
        icon_url: icon_of(&item.logo),
        author: authors
            .first()
            .map(|author| author.name.clone())
            .unwrap_or_default(),
        authors,
        downloads: item.download_count.max(0.0) as u64,
        likes: item.thumbs_up_count.max(0.0) as u64,
        categories: item.categories.iter().map(to_category_out).collect(),
        game_versions,
        loaders,
        date_created: item.date_created.clone(),
        date_modified: item.date_modified.clone(),
        date_released: item.date_released.clone(),
        website_url,
        source_url: links.source_url.filter(|url| !url.is_empty()),
        issues_url: links.issues_url.filter(|url| !url.is_empty()),
        wiki_url: links.wiki_url.filter(|url| !url.is_empty()),
        screenshots: item
            .screenshots
            .iter()
            .filter_map(|shot| {
                Some(ScreenshotOut {
                    title: shot.title.clone().filter(|t| !t.is_empty()),
                    description: shot
                        .description
                        .clone()
                        .filter(|d| !d.is_empty()),
                    url: shot.url.clone().filter(|url| !url.is_empty())?,
                    thumbnail_url: shot.thumbnail_url.clone(),
                })
            })
            .collect(),
        allow_distribution: item.allow_mod_distribution.unwrap_or(true),
    }
}

pub fn to_file_out(file: &CfFile) -> FileOut {
    let download_available = file.is_available
        && file
            .download_url
            .as_deref()
            .is_some_and(is_trusted_download_url);
    FileOut {
        file_id: file.id,
        version_id: prefixed_id(file.id),
        mod_id: file.mod_id,
        display_name: if file.display_name.is_empty() {
            file.file_name.clone()
        } else {
            file.display_name.clone()
        },
        file_name: file.file_name.clone(),
        release_type: release_type_name(file.release_type).to_string(),
        date: file.file_date.clone(),
        size: file.file_length,
        downloads: file.download_count.max(0.0) as u64,
        game_versions: minecraft_versions(&file.game_versions),
        loaders: loaders_in_game_versions(&file.game_versions),
        download_available,
        sha1: file_sha1(file),
        required_dependencies: required_dependency_ids(file),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(id: u64, date: &str, release: u32, tags: &[&str]) -> CfFile {
        CfFile {
            id,
            mod_id: 1,
            is_available: true,
            display_name: format!("file {id}"),
            file_name: format!("mod-{id}.jar"),
            release_type: release,
            file_date: date.to_string(),
            file_length: 10,
            download_count: 0.0,
            download_url: Some(format!(
                "https://edge.forgecdn.net/files/{}/{}/mod-{id}.jar",
                id / 1000,
                id % 1000
            )),
            game_versions: tags.iter().map(|t| t.to_string()).collect(),
            hashes: vec![],
            dependencies: vec![],
        }
    }

    #[test]
    fn loader_ids_round_trip() {
        for name in ["forge", "fabric", "quilt", "neoforge"] {
            let id = loader_to_cf(name).unwrap();
            assert_eq!(cf_to_loader(id), Some(name));
        }
        assert_eq!(loader_to_cf("vanilla"), None);
        assert_eq!(loader_to_cf("Fabric"), Some(4));
        assert_eq!(cf_to_loader(2), None);
    }

    #[test]
    fn prefixed_ids_parse() {
        assert_eq!(prefixed_id(42), "curseforge:42");
        assert_eq!(parse_prefixed_id("curseforge:42"), Some(42));
        assert_eq!(parse_prefixed_id("42"), Some(42));
        assert_eq!(parse_prefixed_id("curseforge:abc"), None);
        assert_eq!(parse_prefixed_id("AANobbMI"), None);
        assert!(is_prefixed_id("curseforge:1"));
        assert!(!is_prefixed_id("AANobbMI"));
    }

    #[test]
    fn tags_are_split_into_versions_and_loaders() {
        let tags = vec![
            "1.20.1".to_string(),
            "Fabric".to_string(),
            "Client".to_string(),
            "Server".to_string(),
            "NeoForge".to_string(),
            "1.20".to_string(),
            "1.20.1".to_string(),
        ];
        assert_eq!(minecraft_versions(&tags), vec!["1.20.1", "1.20"]);
        assert_eq!(loaders_in_game_versions(&tags), vec!["fabric", "neoforge"]);
    }

    #[test]
    fn best_file_respects_game_version_loader_and_channel() {
        let files = vec![
            file(10, "2024-01-01T00:00:00Z", 1, &["1.20.1", "Forge"]),
            file(20, "2024-02-01T00:00:00Z", 1, &["1.20.1", "Fabric"]),
            file(30, "2024-03-01T00:00:00Z", 2, &["1.20.1", "Fabric"]),
            file(40, "2024-04-01T00:00:00Z", 1, &["1.19.2", "Fabric"]),
        ];
        let release =
            pick_best_file(&files, "1.20.1", "fabric", ReleaseChannel::Release);
        assert_eq!(release.map(|f| f.id), Some(20));
        let beta =
            pick_best_file(&files, "1.20.1", "fabric", ReleaseChannel::Beta);
        assert_eq!(beta.map(|f| f.id), Some(30));
        let forge =
            pick_best_file(&files, "1.20.1", "forge", ReleaseChannel::Alpha);
        assert_eq!(forge.map(|f| f.id), Some(10));
        assert!(
            pick_best_file(&files, "1.18", "fabric", ReleaseChannel::Alpha)
                .is_none()
        );
        assert!(
            pick_best_file(&files, "1.20.1", "vanilla", ReleaseChannel::Alpha)
                .is_none()
        );
    }

    #[test]
    fn quilt_prefers_quilt_then_falls_back_to_fabric() {
        let only_fabric =
            vec![file(1, "2024-01-01T00:00:00Z", 1, &["1.20.1", "Fabric"])];
        assert_eq!(
            pick_best_file(
                &only_fabric,
                "1.20.1",
                "quilt",
                ReleaseChannel::Release
            )
            .map(|f| f.id),
            Some(1)
        );
        let both = vec![
            file(1, "2024-05-01T00:00:00Z", 1, &["1.20.1", "Fabric"]),
            file(2, "2024-01-01T00:00:00Z", 1, &["1.20.1", "Quilt"]),
        ];
        assert_eq!(
            pick_best_file(&both, "1.20.1", "quilt", ReleaseChannel::Release)
                .map(|f| f.id),
            Some(2)
        );
    }

    #[test]
    fn unavailable_files_and_untagged_files() {
        let mut gone =
            file(1, "2024-01-01T00:00:00Z", 1, &["1.20.1", "Fabric"]);
        gone.is_available = false;
        assert!(
            pick_best_file(
                &[gone],
                "1.20.1",
                "fabric",
                ReleaseChannel::Release
            )
            .is_none()
        );

        let untagged = file(2, "2024-01-01T00:00:00Z", 1, &["1.12.2"]);
        assert_eq!(
            pick_best_file(
                &[untagged],
                "1.12.2",
                "forge",
                ReleaseChannel::Release
            )
            .map(|f| f.id),
            Some(2)
        );
    }

    #[test]
    fn newest_file_wins_even_with_equal_dates() {
        let files = vec![
            file(5, "2024-01-01T00:00:00Z", 1, &["1.20.1", "Fabric"]),
            file(9, "2024-01-01T00:00:00Z", 1, &["1.20.1", "Fabric"]),
            file(7, "garbage", 1, &["1.20.1", "Fabric"]),
        ];
        assert_eq!(
            pick_best_file(&files, "1.20.1", "fabric", ReleaseChannel::Release)
                .map(|f| f.id),
            Some(9)
        );
    }

    #[test]
    fn latest_index_picks_highest_matching_file() {
        let indexes = vec![
            CfFileIndex {
                game_version: "1.20.1".into(),
                file_id: 100,
                release_type: 1,
                mod_loader: Some(4),
                ..Default::default()
            },
            CfFileIndex {
                game_version: "1.20.1".into(),
                file_id: 120,
                release_type: 2,
                mod_loader: Some(4),
                ..Default::default()
            },
            CfFileIndex {
                game_version: "1.20.1".into(),
                file_id: 150,
                release_type: 1,
                mod_loader: Some(1),
                ..Default::default()
            },
        ];
        assert_eq!(
            pick_latest_index(
                &indexes,
                "1.20.1",
                "fabric",
                ReleaseChannel::Release
            ),
            Some(100)
        );
        assert_eq!(
            pick_latest_index(
                &indexes,
                "1.20.1",
                "fabric",
                ReleaseChannel::Beta
            ),
            Some(120)
        );
        assert_eq!(
            pick_latest_index(
                &indexes,
                "1.20.1",
                "forge",
                ReleaseChannel::Release
            ),
            Some(150)
        );
        assert_eq!(
            pick_latest_index(
                &indexes,
                "1.21",
                "fabric",
                ReleaseChannel::Alpha
            ),
            None
        );
        assert_eq!(
            pick_latest_index(
                &indexes,
                "1.20.1",
                "quilt",
                ReleaseChannel::Release
            ),
            Some(100)
        );
    }

    #[test]
    fn only_curseforge_cdn_https_urls_are_trusted() {
        assert!(is_trusted_download_url(
            "https://edge.forgecdn.net/files/4/123/a.jar"
        ));
        assert!(is_trusted_download_url(
            "https://mediafilez.forgecdn.net/files/4/123/a.jar"
        ));
        assert!(!is_trusted_download_url(
            "http://edge.forgecdn.net/files/4/123/a.jar"
        ));
        assert!(!is_trusted_download_url(
            "https://evil.example/forgecdn.net"
        ));
        assert!(!is_trusted_download_url(
            "https://forgecdn.net.evil.example/a.jar"
        ));
        assert!(!is_trusted_download_url("not a url"));
    }

    #[test]
    fn dependencies_and_hashes() {
        let mut f = file(1, "2024-01-01T00:00:00Z", 1, &["1.20.1", "Fabric"]);
        f.dependencies = vec![
            CfDependency {
                mod_id: 306612,
                relation_type: 3,
            },
            CfDependency {
                mod_id: 306612,
                relation_type: 3,
            },
            CfDependency {
                mod_id: 5,
                relation_type: 2,
            },
            CfDependency {
                mod_id: 6,
                relation_type: 5,
            },
            CfDependency {
                mod_id: 0,
                relation_type: 3,
            },
        ];
        f.hashes = vec![
            CfHash {
                value: "ABCD".into(),
                algo: 2,
            },
            CfHash {
                value: "DEADBEEF".into(),
                algo: 1,
            },
        ];
        assert_eq!(required_dependency_ids(&f), vec![306612]);
        assert_eq!(file_sha1(&f), Some("deadbeef".to_string()));
    }

    #[test]
    fn installed_dependency_detection() {
        let installed = vec![
            "fabric-api-0.92.0+1.20.1.jar".to_string(),
            "Sodium".to_string(),
        ];
        assert!(looks_installed("fabric-api", "Fabric API", &installed));
        assert!(looks_installed("sodium", "Sodium", &installed));
        assert!(!looks_installed(
            "architectury-api",
            "Architectury API",
            &installed
        ));
        // Short names must not match everything
        assert!(!looks_installed(
            "jei",
            "JEI",
            &["ejection.jar".to_string()]
        ));
    }

    #[test]
    fn duplicate_warning_matches_file_names_and_titles() {
        let installed = vec![
            "sodium-fabric-0.5.3+mc1.20.1.jar".to_string(),
            "Iris".to_string(),
        ];
        assert!(possibly_installed("sodium", "Sodium", &installed));
        assert!(possibly_installed("iris", "Iris Shaders", &installed));
        assert!(!possibly_installed("lithium", "Lithium", &installed));
        assert!(!possibly_installed("", "", &installed));
    }

    #[test]
    fn project_conversion_collects_versions_loaders_and_links() {
        let item: CfMod = serde_json::from_str(
            r#"{
                "id": 238222, "name": "Just Enough Items", "slug": "jei",
                "summary": "View items", "downloadCount": 250000000.0,
                "thumbsUpCount": 1234,
                "links": {"websiteUrl": "https://www.curseforge.com/minecraft/mc-mods/jei", "sourceUrl": null},
                "categories": [{"id": 421, "name": "API and Library", "slug": "library-api"}],
                "authors": [{"id": 9, "name": "mezz", "url": "https://x"}],
                "logo": {"thumbnailUrl": "https://media.forgecdn.net/t.png", "url": "https://media.forgecdn.net/f.png"},
                "latestFilesIndexes": [
                    {"gameVersion": "1.20.1", "fileId": 5, "filename": "a.jar", "releaseType": 1, "modLoader": 1},
                    {"gameVersion": "1.19.2", "fileId": 4, "filename": "b.jar", "releaseType": 1, "modLoader": 4},
                    {"gameVersion": "1.20.1", "fileId": 6, "filename": "c.jar", "releaseType": 1, "modLoader": null}
                ],
                "allowModDistribution": null,
                "unknownFutureField": {"a": 1}
            }"#,
        )
        .unwrap();
        let out = to_project_out(&item);
        assert_eq!(out.project_id, "curseforge:238222");
        assert_eq!(out.downloads, 250_000_000);
        assert_eq!(out.author, "mezz");
        assert_eq!(out.game_versions, vec!["1.20.1", "1.19.2"]);
        assert_eq!(out.loaders, vec!["forge", "fabric"]);
        assert_eq!(
            out.icon_url.as_deref(),
            Some("https://media.forgecdn.net/t.png")
        );
        assert!(out.allow_distribution);
        assert_eq!(out.source_url, None);
    }

    #[test]
    fn sparse_project_json_still_parses() {
        let item: CfMod = serde_json::from_str(r#"{"id": 1}"#).unwrap();
        let out = to_project_out(&item);
        assert_eq!(out.title, "");
        assert_eq!(
            out.website_url,
            "https://www.curseforge.com/minecraft/mc-mods/"
        );
        assert!(out.game_versions.is_empty());
    }

    #[test]
    fn file_conversion_reports_download_availability() {
        let mut f = file(1, "2024-01-01T00:00:00Z", 2, &["1.20.1", "Fabric"]);
        let out = to_file_out(&f);
        assert!(out.download_available);
        assert_eq!(out.release_type, "beta");
        f.download_url = None;
        assert!(!to_file_out(&f).download_available);
        f.download_url = Some("http://example.com/a.jar".into());
        assert!(!to_file_out(&f).download_available);
    }

    #[test]
    fn sorting_names_map_to_curseforge_fields() {
        assert_eq!(sort_params("downloads"), (6, "desc"));
        assert_eq!(sort_params("updated"), (3, "desc"));
        assert_eq!(sort_params("newest"), (11, "desc"));
        assert_eq!(sort_params("relevance"), (1, "desc"));
        assert_eq!(sort_params("nonsense"), (1, "desc"));
    }
}
