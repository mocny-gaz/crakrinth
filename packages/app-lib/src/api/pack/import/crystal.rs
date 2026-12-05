//! Import from Crystal Launcher.
//!
//! Crystal Launcher keeps each instance as a plain Minecraft folder:
//! `<launcher folder>/instances/<instance id>/.minecraft`. Public game logs
//! and a sandbox run of its installer show that layout, but it has not been
//! checked against a current install, so nothing here relies on a Crystal
//! specific metadata file. The Minecraft version and the mod loader are read
//! from the standard version files in `.minecraft/versions`, and the launcher
//! folder is searched in the places it is known to live.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Deserialize;

use crate::{
    State,
    install::{
        InstallPhaseDetails, InstallPhaseId, InstallProgress,
        InstallProgressReporter,
    },
    prelude::ModLoader,
    state::{AppliedContentSetPatch, EditInstance, InstanceInstallStage},
    util::fetch,
};

use super::get_all_subfiles;

/// Folders inside `.minecraft` that the app creates itself or that only hold
/// caches. Copying them would add gigabytes and can break the new instance.
const SKIPPED_TOP_LEVEL: &[&str] = &[
    "versions",
    "libraries",
    "assets",
    "natives",
    "runtime",
    "logs",
    "crash-reports",
    ".mixin.out",
    ".fabric",
    ".cache",
    "webcache",
    "launcher_profiles.json",
    "usercache.json",
    "usernamecache.json",
];

/// Folder names Crystal Launcher has been seen in, relative to the data
/// directory (`%APPDATA%` on Windows).
const KNOWN_FOLDERS: &[&[&str]] = &[
    &["Crystal-Launcher"],
    &["Crystal Launcher", "Crystal-Launcher"],
    &["Crystal Launcher"],
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedVersion {
    pub game_version: String,
    pub loader: ModLoader,
    pub loader_version: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct VersionJson {
    id: Option<String>,
    inherits_from: Option<String>,
    jar: Option<String>,
    #[serde(default)]
    libraries: Vec<LibraryJson>,
}

#[derive(Debug, Deserialize)]
struct LibraryJson {
    name: Option<String>,
}

/// The launcher folder, when it exists in one of the known places.
pub fn default_path() -> Option<PathBuf> {
    let data = dirs::data_dir()?;
    KNOWN_FOLDERS
        .iter()
        .map(|parts| {
            parts
                .iter()
                .fold(data.clone(), |path, part| path.join(part))
        })
        .find(|path| path.join("instances").is_dir())
}

fn dotminecraft_of(instance_folder: &Path) -> PathBuf {
    instance_folder.join(".minecraft")
}

/// An instance folder counts when it has a `.minecraft` folder.
pub async fn is_valid_crystal(instance_folder: PathBuf) -> bool {
    tokio::fs::metadata(dotminecraft_of(&instance_folder))
        .await
        .map(|meta| meta.is_dir())
        .unwrap_or(false)
}

fn leading_game_version(id: &str) -> Option<String> {
    let version = id
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect::<String>();
    let version = version.trim_end_matches('.').to_string();
    if version.contains('.') && version.chars().next()?.is_ascii_digit() {
        Some(version)
    } else {
        None
    }
}

fn loader_from_libraries(
    libraries: &[LibraryJson],
) -> Option<(ModLoader, Option<String>)> {
    let names = libraries
        .iter()
        .filter_map(|library| library.name.as_deref())
        .collect::<Vec<_>>();

    for name in &names {
        if let Some(version) = name.strip_prefix("net.neoforged:neoforge:") {
            return Some((ModLoader::NeoForge, Some(version.to_string())));
        }
        if let Some(version) = name.strip_prefix("net.neoforged:forge:") {
            // 1.20.1-47.1.106
            let version = version.rsplit('-').next().unwrap_or(version);
            return Some((ModLoader::NeoForge, Some(version.to_string())));
        }
    }
    for name in &names {
        if let Some(version) = name.strip_prefix("org.quiltmc:quilt-loader:") {
            return Some((ModLoader::Quilt, Some(version.to_string())));
        }
    }
    for name in &names {
        if let Some(version) = name.strip_prefix("net.fabricmc:fabric-loader:")
        {
            return Some((ModLoader::Fabric, Some(version.to_string())));
        }
    }
    for name in &names {
        if let Some(version) = name.strip_prefix("net.minecraftforge:forge:") {
            // 1.18.2-40.1.52, or 1.7.10-10.13.4.1614-1.7.10 on old versions
            let version = version
                .split_once('-')
                .map(|(_, rest)| rest.split('-').next().unwrap_or(rest))
                .unwrap_or(version);
            return Some((ModLoader::Forge, Some(version.to_string())));
        }
    }
    None
}

fn loader_from_id(id: &str) -> Option<ModLoader> {
    let id = id.to_ascii_lowercase();
    if id.contains("neoforge") {
        Some(ModLoader::NeoForge)
    } else if id.contains("quilt") {
        Some(ModLoader::Quilt)
    } else if id.contains("fabric") {
        Some(ModLoader::Fabric)
    } else if id.contains("forge") {
        Some(ModLoader::Forge)
    } else {
        None
    }
}

/// What one version file says about the game it starts.
fn detect_from_json(
    folder_name: &str,
    json: &VersionJson,
) -> Option<DetectedVersion> {
    let id = json.id.as_deref().unwrap_or(folder_name);
    let (loader, loader_version) = match loader_from_libraries(&json.libraries)
    {
        Some(found) => found,
        None => (loader_from_id(id).unwrap_or(ModLoader::Vanilla), None),
    };

    let game_version = json
        .inherits_from
        .clone()
        .or_else(|| json.jar.clone())
        .or_else(|| {
            if loader == ModLoader::Vanilla {
                Some(id.to_string())
            } else {
                leading_game_version(id)
            }
        })
        .filter(|version| !version.is_empty())?;

    Some(DetectedVersion {
        game_version,
        loader,
        loader_version,
    })
}

/// The version the instance last used: a modded version wins over a plain
/// one, and among equals the most recently written file wins.
pub async fn detect_version(dotminecraft: &Path) -> Option<DetectedVersion> {
    let versions = dotminecraft.join("versions");
    let mut dir = tokio::fs::read_dir(&versions).await.ok()?;

    let mut best: Option<(bool, SystemTime, DetectedVersion)> = None;
    while let Ok(Some(entry)) = dir.next_entry().await {
        let folder = entry.path();
        let Some(name) =
            folder.file_name().map(|n| n.to_string_lossy().to_string())
        else {
            continue;
        };
        let json_path = folder.join(format!("{name}.json"));
        let Ok(text) = tokio::fs::read_to_string(&json_path).await else {
            continue;
        };
        let Ok(json) = serde_json::from_str::<VersionJson>(
            text.trim_start_matches('\u{feff}'),
        ) else {
            continue;
        };
        let Some(detected) = detect_from_json(&name, &json) else {
            continue;
        };
        let written = tokio::fs::metadata(&json_path)
            .await
            .and_then(|meta| meta.modified())
            .unwrap_or(SystemTime::UNIX_EPOCH);
        let modded = detected.loader != ModLoader::Vanilla;

        let better = match &best {
            None => true,
            Some((best_modded, best_written, _)) => {
                (modded, written) > (*best_modded, *best_written)
            }
        };
        if better {
            best = Some((modded, written, detected));
        }
    }
    best.map(|(_, _, detected)| detected)
}

fn is_skipped(top_level: &str) -> bool {
    SKIPPED_TOP_LEVEL
        .iter()
        .any(|skipped| skipped.eq_ignore_ascii_case(top_level))
}

/// Every file of `.minecraft` that should come along.
async fn files_to_copy(dotminecraft: &Path) -> crate::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut dir = tokio::fs::read_dir(dotminecraft).await.map_err(|error| {
        crate::util::io::IOError::with_path(error, dotminecraft)
    })?;
    while let Some(entry) = dir.next_entry().await.map_err(|error| {
        crate::util::io::IOError::with_path(error, dotminecraft)
    })? {
        let name = entry.file_name().to_string_lossy().to_string();
        if is_skipped(&name) {
            continue;
        }
        files.extend(get_all_subfiles(&entry.path(), false).await?);
    }
    Ok(files)
}

fn display_name(folder_name: &str) -> String {
    let cleaned = folder_name.replace(['_', '-'], " ");
    format!("{} (Crystal)", cleaned.trim())
}

pub async fn import_crystal(
    crystal_instance_folder: PathBuf,
    instance_id: &str,
    reporter: InstallProgressReporter,
    details: InstallPhaseDetails,
) -> crate::Result<()> {
    let dotminecraft = dotminecraft_of(&crystal_instance_folder);
    let folder_name = crystal_instance_folder
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "Instance".to_string());

    let detected = detect_version(&dotminecraft).await.ok_or_else(|| {
        crate::ErrorKind::InputError(format!(
            "Could not find the Minecraft version of '{folder_name}'. \
             Start the instance once in Crystal Launcher and try again."
        ))
    })?;

    let loader_version = if detected.loader != ModLoader::Vanilla {
        // The exact version may no longer be listed. The newest one is used then.
        match crate::launcher::get_loader_version_from_profile(
            &detected.game_version,
            detected.loader,
            detected.loader_version.as_deref(),
        )
        .await
        {
            Ok(version) => version,
            Err(error) => {
                tracing::warn!(
                    "Could not resolve loader version {:?}: {error}",
                    detected.loader_version
                );
                crate::launcher::get_loader_version_from_profile(
                    &detected.game_version,
                    detected.loader,
                    None,
                )
                .await?
            }
        }
    } else {
        None
    };

    crate::api::instance::edit(
        instance_id,
        EditInstance {
            install_stage: Some(InstanceInstallStage::PackInstalling),
            name: Some(display_name(&folder_name)),
            content_set_patch: Some(AppliedContentSetPatch {
                source_kind: None,
                game_version: Some(detected.game_version.clone()),
                protocol_version: Some(None),
                loader: Some(detected.loader),
                loader_version: Some(loader_version.map(|version| version.id)),
            }),
            ..EditInstance::default()
        },
    )
    .await?;

    let state = State::get().await?;
    let instance_path =
        crate::api::instance::get_full_path(instance_id).await?;
    let files = files_to_copy(&dotminecraft).await?;
    let total = files.len() as u64;

    for (index, source) in files.into_iter().enumerate() {
        let relative = source.strip_prefix(&dotminecraft).map_err(|_| {
            crate::ErrorKind::InputError(format!(
                "Invalid file: {}",
                source.display()
            ))
        })?;
        fetch::copy(
            &source,
            &instance_path.join(relative),
            &state.io_semaphore,
        )
        .await?;
        reporter
            .update(
                InstallPhaseId::PreparingInstance,
                Some(InstallProgress {
                    current: (index + 1) as u64,
                    total,
                    secondary: None,
                }),
                details.clone(),
            )
            .await?;
    }

    crate::launcher::install_minecraft_for_instance_id_with_reporter(
        instance_id,
        false,
        Some(reporter),
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version_json(
        id: &str,
        inherits: Option<&str>,
        libraries: &[&str],
    ) -> String {
        serde_json::json!({
            "id": id,
            "inheritsFrom": inherits,
            "libraries": libraries
                .iter()
                .map(|name| serde_json::json!({ "name": name }))
                .collect::<Vec<_>>(),
        })
        .to_string()
    }

    fn detect(
        id: &str,
        inherits: Option<&str>,
        libs: &[&str],
    ) -> DetectedVersion {
        let json: VersionJson =
            serde_json::from_str(&version_json(id, inherits, libs)).unwrap();
        detect_from_json(id, &json).unwrap()
    }

    #[test]
    fn forge_version_comes_from_its_library() {
        let found = detect(
            "1.18.2-forge-40.1.52",
            Some("1.18.2"),
            &[
                "net.minecraftforge:forge:1.18.2-40.1.52",
                "org.ow2.asm:asm:9.3",
            ],
        );
        assert_eq!(found.game_version, "1.18.2");
        assert_eq!(found.loader, ModLoader::Forge);
        assert_eq!(found.loader_version.as_deref(), Some("40.1.52"));
    }

    #[test]
    fn old_forge_without_inherits_uses_the_id() {
        let json: VersionJson = serde_json::from_str(
            r#"{"id": "1.7.10-Forge10.13.4.1614-1.7.10",
                "jar": "1.7.10",
                "libraries": [{"name": "net.minecraftforge:forge:1.7.10-10.13.4.1614-1.7.10"}]}"#,
        )
        .unwrap();
        let found = detect_from_json("x", &json).unwrap();
        assert_eq!(found.game_version, "1.7.10");
        assert_eq!(found.loader, ModLoader::Forge);
        assert_eq!(found.loader_version.as_deref(), Some("10.13.4.1614"));

        let no_jar: VersionJson = serde_json::from_str(
            r#"{"id": "1.12.2-forge1.12.2-14.23.5.2860",
                "libraries": [{"name": "net.minecraftforge:forge:1.12.2-14.23.5.2860"}]}"#,
        )
        .unwrap();
        let found = detect_from_json("x", &no_jar).unwrap();
        assert_eq!(found.game_version, "1.12.2");
    }

    #[test]
    fn fabric_and_quilt_loaders() {
        let fabric = detect(
            "fabric-loader-0.15.11-1.20.1",
            Some("1.20.1"),
            &[
                "net.fabricmc:fabric-loader:0.15.11",
                "net.fabricmc:intermediary:1.20.1",
            ],
        );
        assert_eq!(fabric.loader, ModLoader::Fabric);
        assert_eq!(fabric.loader_version.as_deref(), Some("0.15.11"));

        let quilt = detect(
            "quilt-loader-0.26.0-1.20.1",
            Some("1.20.1"),
            &["org.quiltmc:quilt-loader:0.26.0"],
        );
        assert_eq!(quilt.loader, ModLoader::Quilt);
        assert_eq!(quilt.game_version, "1.20.1");
    }

    #[test]
    fn neoforge_in_both_naming_schemes() {
        let new = detect(
            "neoforge-21.1.50",
            Some("1.21.1"),
            &["net.neoforged:neoforge:21.1.50"],
        );
        assert_eq!(new.loader, ModLoader::NeoForge);
        assert_eq!(new.loader_version.as_deref(), Some("21.1.50"));

        let old = detect(
            "1.20.1-forge-47.1.106",
            Some("1.20.1"),
            &["net.neoforged:forge:1.20.1-47.1.106"],
        );
        assert_eq!(old.loader, ModLoader::NeoForge);
        assert_eq!(old.loader_version.as_deref(), Some("47.1.106"));
    }

    #[test]
    fn plain_versions_are_vanilla() {
        let release = detect("1.20.4", None, &[]);
        assert_eq!(release.loader, ModLoader::Vanilla);
        assert_eq!(release.game_version, "1.20.4");
        let snapshot = detect("24w14a", None, &[]);
        assert_eq!(snapshot.game_version, "24w14a");
    }

    #[test]
    fn loader_is_guessed_from_the_id_without_libraries() {
        let found = detect("fabric-loader-0.14.0-1.19.2", Some("1.19.2"), &[]);
        assert_eq!(found.loader, ModLoader::Fabric);
        assert_eq!(found.loader_version, None);
    }

    #[test]
    fn leading_game_versions() {
        assert_eq!(leading_game_version("1.12.2-forge"), Some("1.12.2".into()));
        assert_eq!(leading_game_version("forge-1.12"), None);
        assert_eq!(leading_game_version("24w14a"), None);
    }

    #[test]
    fn skipped_folders_ignore_case() {
        assert!(is_skipped("versions"));
        assert!(is_skipped("Libraries"));
        assert!(is_skipped("crash-reports"));
        assert!(!is_skipped("mods"));
        assert!(!is_skipped("saves"));
        assert!(!is_skipped("options.txt"));
    }

    #[test]
    fn display_names_are_readable() {
        assert_eq!(display_name("Crystal_Lands"), "Crystal Lands (Crystal)");
        assert_eq!(display_name("u.bmc"), "u.bmc (Crystal)");
    }

    #[tokio::test]
    async fn instance_folder_is_detected_and_files_are_filtered() {
        let dir = tempfile::tempdir().unwrap();
        let instance = dir.path().join("instances").join("Pack");
        let dot = instance.join(".minecraft");
        for path in [
            "mods/a.jar",
            "config/a.toml",
            "saves/World/level.dat",
            "options.txt",
            "libraries/org/x.jar",
            "versions/1.18.2/1.18.2.json",
            "logs/latest.log",
            "crash-reports/c.txt",
            ".fabric/remapped/x.jar",
        ] {
            let full = dot.join(path);
            tokio::fs::create_dir_all(full.parent().unwrap())
                .await
                .unwrap();
            tokio::fs::write(&full, "x").await.unwrap();
        }
        assert!(is_valid_crystal(instance.clone()).await);
        assert!(!is_valid_crystal(dir.path().join("instances")).await);

        let mut copied = files_to_copy(&dot)
            .await
            .unwrap()
            .into_iter()
            .map(|file| {
                file.strip_prefix(&dot)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/")
            })
            .collect::<Vec<_>>();
        copied.sort();
        assert_eq!(
            copied,
            vec![
                "config/a.toml",
                "mods/a.jar",
                "options.txt",
                "saves/World/level.dat"
            ]
        );
    }

    #[tokio::test]
    async fn newest_modded_version_wins() {
        let dir = tempfile::tempdir().unwrap();
        let dot = dir.path().join(".minecraft");
        let versions = dot.join("versions");

        let write = |id: &'static str, text: String| {
            let folder = versions.join(id);
            async move {
                tokio::fs::create_dir_all(&folder).await.unwrap();
                tokio::fs::write(folder.join(format!("{id}.json")), text)
                    .await
                    .unwrap();
            }
        };
        write("1.18.2", version_json("1.18.2", None, &[])).await;
        write(
            "fabric-loader-0.14.0-1.18.2",
            version_json(
                "fabric-loader-0.14.0-1.18.2",
                Some("1.18.2"),
                &["net.fabricmc:fabric-loader:0.14.0"],
            ),
        )
        .await;
        // A file that is not a version at all must not break the scan
        write("broken", "not json".to_string()).await;

        let found = detect_version(&dot).await.unwrap();
        assert_eq!(found.loader, ModLoader::Fabric);
        assert_eq!(found.game_version, "1.18.2");

        assert!(detect_version(&dir.path().join("missing")).await.is_none());
    }
}
