//! Types for the CurseForge Core API (v1) and for what the frontend receives.
//!
//! The raw types are deliberately forgiving: every field except the ids has a
//! default, so a field that CurseForge adds, drops or returns as `null` never
//! breaks a search.

use serde::{Deserialize, Serialize};

pub const GAME_ID_MINECRAFT: u32 = 432;
pub const CLASS_ID_MODS: u32 = 6;

/// Prefix of the project and file ids that the frontend and the content tab
/// see, so a CurseForge id can never be mistaken for a Modrinth id.
pub const ID_PREFIX: &str = "curseforge:";

pub fn prefixed_id(id: u64) -> String {
    format!("{ID_PREFIX}{id}")
}

/// Parses `curseforge:123` or a bare `123`.
pub fn parse_prefixed_id(value: &str) -> Option<u64> {
    value
        .strip_prefix(ID_PREFIX)
        .unwrap_or(value)
        .trim()
        .parse()
        .ok()
}

pub fn is_prefixed_id(value: &str) -> bool {
    value.starts_with(ID_PREFIX)
}

// ---------------------------------------------------------------------------
// Raw API types
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub(crate) struct Envelope<T> {
    pub data: T,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Paginated<T> {
    pub data: Vec<T>,
    #[serde(default)]
    pub pagination: Option<RawPagination>,
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct RawPagination {
    pub index: u32,
    pub page_size: u32,
    pub result_count: u32,
    pub total_count: u32,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CfLinks {
    pub website_url: Option<String>,
    pub wiki_url: Option<String>,
    pub issues_url: Option<String>,
    pub source_url: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CfCategory {
    pub id: u32,
    pub name: String,
    pub slug: String,
    pub icon_url: Option<String>,
    pub parent_category_id: Option<u32>,
    pub class_id: Option<u32>,
    pub is_class: Option<bool>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CfAuthor {
    pub id: u64,
    pub name: String,
    pub url: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CfAsset {
    pub title: Option<String>,
    pub description: Option<String>,
    pub thumbnail_url: Option<String>,
    pub url: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CfHash {
    pub value: String,
    pub algo: u32,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CfDependency {
    pub mod_id: u64,
    pub relation_type: u32,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CfFileIndex {
    pub game_version: String,
    pub file_id: u64,
    pub filename: String,
    pub release_type: u32,
    pub mod_loader: Option<u32>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CfFile {
    pub id: u64,
    #[serde(default)]
    pub mod_id: u64,
    #[serde(default = "default_true")]
    pub is_available: bool,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub file_name: String,
    #[serde(default = "default_release_type")]
    pub release_type: u32,
    #[serde(default)]
    pub file_date: String,
    #[serde(default)]
    pub file_length: u64,
    #[serde(default)]
    pub download_count: f64,
    #[serde(default)]
    pub download_url: Option<String>,
    #[serde(default)]
    pub game_versions: Vec<String>,
    #[serde(default)]
    pub hashes: Vec<CfHash>,
    #[serde(default)]
    pub dependencies: Vec<CfDependency>,
}

fn default_true() -> bool {
    true
}

fn default_release_type() -> u32 {
    1
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CfMod {
    pub id: u64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub slug: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub links: Option<CfLinks>,
    #[serde(default)]
    pub download_count: f64,
    #[serde(default)]
    pub thumbs_up_count: f64,
    #[serde(default)]
    pub categories: Vec<CfCategory>,
    #[serde(default)]
    pub authors: Vec<CfAuthor>,
    #[serde(default)]
    pub logo: Option<CfAsset>,
    #[serde(default)]
    pub screenshots: Vec<CfAsset>,
    #[serde(default)]
    pub latest_files: Vec<CfFile>,
    #[serde(default)]
    pub latest_files_indexes: Vec<CfFileIndex>,
    #[serde(default)]
    pub date_created: String,
    #[serde(default)]
    pub date_modified: String,
    #[serde(default)]
    pub date_released: String,
    #[serde(default)]
    pub allow_mod_distribution: Option<bool>,
}

// ---------------------------------------------------------------------------
// Types sent to the frontend
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryOut {
    pub id: u32,
    pub name: String,
    pub slug: String,
    pub icon_url: Option<String>,
    pub parent_category_id: Option<u32>,
    pub is_class: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthorOut {
    pub id: u64,
    pub name: String,
    pub url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScreenshotOut {
    pub title: Option<String>,
    pub description: Option<String>,
    pub url: String,
    pub thumbnail_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectOut {
    pub mod_id: u64,
    /// `curseforge:<mod id>`
    pub project_id: String,
    pub slug: String,
    pub title: String,
    pub summary: String,
    pub icon_url: Option<String>,
    pub author: String,
    pub authors: Vec<AuthorOut>,
    pub downloads: u64,
    pub likes: u64,
    pub categories: Vec<CategoryOut>,
    pub game_versions: Vec<String>,
    pub loaders: Vec<String>,
    pub date_created: String,
    pub date_modified: String,
    pub date_released: String,
    pub website_url: String,
    pub source_url: Option<String>,
    pub issues_url: Option<String>,
    pub wiki_url: Option<String>,
    pub screenshots: Vec<ScreenshotOut>,
    /// `false` when the author blocked downloads outside of CurseForge.
    pub allow_distribution: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileOut {
    pub file_id: u64,
    /// `curseforge:<file id>`
    pub version_id: String,
    pub mod_id: u64,
    pub display_name: String,
    pub file_name: String,
    /// `release`, `beta` or `alpha`
    pub release_type: String,
    pub date: String,
    pub size: u64,
    pub downloads: u64,
    pub game_versions: Vec<String>,
    pub loaders: Vec<String>,
    /// `false` when the file cannot be downloaded by the app.
    pub download_available: bool,
    pub sha1: Option<String>,
    pub required_dependencies: Vec<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchOut {
    pub hits: Vec<ProjectOut>,
    pub total_hits: u32,
    pub index: u32,
    pub page_size: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilesOut {
    pub files: Vec<FileOut>,
    pub total: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SearchParams {
    #[serde(default)]
    pub query: String,
    #[serde(default)]
    pub game_version: Option<String>,
    /// `fabric`, `forge`, `neoforge` or `quilt`
    #[serde(default)]
    pub loader: Option<String>,
    #[serde(default)]
    pub category_id: Option<u32>,
    /// `relevance`, `downloads`, `follows`, `newest` or `updated`
    #[serde(default)]
    pub sort: String,
    #[serde(default)]
    pub index: u32,
    #[serde(default)]
    pub page_size: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyStatus {
    pub configured: bool,
    /// `user`, `build` or `none`
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledDependency {
    pub mod_id: u64,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkippedDependency {
    pub mod_id: u64,
    pub name: Option<String>,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallReport {
    pub mod_id: u64,
    pub file_id: u64,
    pub name: String,
    pub relative_path: String,
    /// A mod with the same name may already be installed from another
    /// source. Two copies of a mod stop the game from starting.
    pub possible_duplicate: bool,
    pub dependencies_installed: Vec<InstalledDependency>,
    pub dependencies_skipped: Vec<SkippedDependency>,
}
