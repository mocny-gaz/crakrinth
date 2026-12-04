//! Installing, updating and listing CurseForge mods in instances.
//!
//! A CurseForge file is downloaded like any other file the user adds by hand:
//! it goes through the normal content pipeline as an untracked local file. Its
//! CurseForge identity is kept next to it, keyed by the file's SHA-1, and the
//! content list reads that identity back to show the mod's name, icon, source
//! badge and available update.

use super::client::CurseforgeClient;
use super::mapping::*;
use super::store::{self, InstalledRow};
use super::types::*;
use crate::state::instances::adapters::sqlite::content_rows;
use crate::state::instances::commands::{
    add_project_bytes, list_content, remove_project,
    rename_project_companion_file, resolve_content_scope,
    toggle_disable_project,
};
use crate::state::instances::{ContentSourceKind, Instance};
use crate::state::{
    CacheBehaviour, ContentFile, ContentItem, ContentItemOwner,
    ContentItemProject, ContentItemVersion, ContentPlatform, License,
    ModLoader, OwnerType, ProjectType, ReleaseChannel, State,
};
use crate::util::fetch;
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

/// How long a cached "newest file" answer is trusted.
const UPDATE_CHECK_TTL_SECONDS: i64 = 60 * 60;
/// Longest wait for CurseForge in an explicit refresh.
const REFRESH_TIMEOUT: Duration = Duration::from_secs(12);
const MAX_DEPENDENCIES: usize = 20;
const MAX_DEPENDENCY_DEPTH: usize = 3;

/// Instances whose update check is already running in the background
static REFRESHING: LazyLock<Mutex<HashSet<String>>> =
    LazyLock::new(|| Mutex::new(HashSet::new()));

fn input_error(message: impl Into<String>) -> crate::Error {
    crate::ErrorKind::InputError(message.into()).into()
}

struct Target {
    instance: Instance,
    game_version: String,
    loader: ModLoader,
}

impl Target {
    fn channel(&self) -> ReleaseChannel {
        self.instance.update_channel
    }
}

async fn resolve_target(
    instance_id: &str,
    state: &State,
) -> crate::Result<Target> {
    let scope = resolve_content_scope(instance_id, None, state).await?;
    let content_set =
        content_rows::get_content_set(&scope.content_set_id, &state.pool)
            .await?
            .ok_or_else(|| input_error("Unknown content set"))?;
    Ok(Target {
        instance: scope.instance,
        game_version: content_set.game_version,
        loader: content_set.loader,
    })
}

fn installed_row(item: &CfMod, file: &CfFile, sha1: &str) -> InstalledRow {
    InstalledRow {
        sha1: sha1.to_ascii_lowercase(),
        mod_id: item.id as i64,
        file_id: file.id as i64,
        slug: Some(item.slug.clone()).filter(|slug| !slug.is_empty()),
        name: if item.name.is_empty() {
            file.file_name.clone()
        } else {
            item.name.clone()
        },
        icon_url: to_project_out(item).icon_url,
        author: item.authors.first().map(|author| author.name.clone()),
        website_url: to_project_out_website(item),
        version_name: if file.display_name.is_empty() {
            file.file_name.clone()
        } else {
            file.display_name.clone()
        },
        file_name: file.file_name.clone(),
        file_date: Some(file.file_date.clone()).filter(|d| !d.is_empty()),
        release_type: i64::from(file.release_type),
    }
}

fn to_project_out_website(item: &CfMod) -> Option<String> {
    Some(to_project_out(item).website_url).filter(|url| !url.is_empty())
}

/// The URL a file can be downloaded from, or a message explaining why not.
async fn resolve_download_url(
    client: &CurseforgeClient,
    item: &CfMod,
    file: &CfFile,
) -> crate::Result<String> {
    if let Some(url) = file.download_url.as_deref()
        && is_trusted_download_url(url)
    {
        return Ok(url.to_string());
    }

    // The author may have disabled downloads outside of CurseForge. Asking
    // the dedicated endpoint is the supported way to find out.
    if file.is_available
        && let Ok(url) = client.get_download_url(item.id, file.id).await
        && is_trusted_download_url(&url)
    {
        return Ok(url);
    }

    let website = to_project_out(item).website_url;
    Err(input_error(format!(
        "The author of {} does not allow it to be downloaded outside of \
         CurseForge. Download it from {website} and add the file to the \
         instance by hand.",
        if item.name.is_empty() {
            "this mod"
        } else {
            &item.name
        },
    )))
}

fn looks_like_archive(bytes: &[u8]) -> bool {
    bytes.len() > 4 && bytes.starts_with(b"PK")
}

/// Downloads `file` into the instance and records where it came from. Returns
/// the new relative path and the file's SHA-1.
async fn download_into_instance(
    instance_id: &str,
    client: &CurseforgeClient,
    item: &CfMod,
    file: &CfFile,
    state: &State,
) -> crate::Result<(String, String)> {
    let url = resolve_download_url(client, item, file).await?;
    let expected_sha1 = file_sha1(file);
    let bytes = fetch::fetch(
        &url,
        expected_sha1.as_deref(),
        None,
        None,
        &state.fetch_semaphore,
        &state.pool,
    )
    .await?;
    if !looks_like_archive(&bytes) {
        return Err(input_error(
            "CurseForge sent a file that is not a mod archive. Try again.",
        ));
    }
    let sha1 = fetch::sha1_async(bytes.clone()).await?;

    let relative_path = add_project_bytes(
        instance_id,
        &file.file_name,
        bytes,
        Some(&sha1),
        Some(ProjectType::Mod),
        ContentSourceKind::Local,
        None,
        None,
        state,
    )
    .await?;
    store::upsert_installed(&state.pool, &installed_row(item, file, &sha1))
        .await?;
    Ok((relative_path, sha1))
}

/// Swaps `old_path` for `new_path` the way a Modrinth version switch does:
/// the disabled state carries over and companion files follow the rename.
async fn replace_file(
    instance_id: &str,
    old_path: &str,
    new_path: String,
    state: &State,
) -> crate::Result<String> {
    let mut new_path = new_path;
    if old_path == new_path {
        return Ok(new_path);
    }
    if old_path.ends_with(".disabled") && !new_path.ends_with(".disabled") {
        new_path =
            toggle_disable_project(instance_id, &new_path, Some(false), state)
                .await?;
    }
    if old_path != new_path {
        rename_project_companion_file(instance_id, old_path, &new_path, state)
            .await?;
        remove_project(instance_id, old_path, state).await?;
    }
    Ok(new_path)
}

async fn files_for_target(
    client: &CurseforgeClient,
    item: &CfMod,
    target: &Target,
) -> crate::Result<Vec<CfFile>> {
    let mut files = Vec::new();
    for candidate in loader_candidates(target.loader.as_str()) {
        let (found, _) = client
            .get_files(
                item.id,
                Some(&target.game_version),
                Some(candidate),
                0,
                50,
            )
            .await?;
        files.extend(found);
    }
    // `latestFiles` is already part of the mod response and costs nothing
    files.extend(item.latest_files.iter().cloned());
    Ok(files)
}

async fn pick_file_for_target(
    client: &CurseforgeClient,
    item: &CfMod,
    target: &Target,
) -> crate::Result<CfFile> {
    let files = files_for_target(client, item, target).await?;
    let loader = target.loader.as_str();
    if let Some(file) =
        pick_best_file(&files, &target.game_version, loader, target.channel())
    {
        return Ok(file.clone());
    }

    let name = if item.name.is_empty() {
        "This mod"
    } else {
        &item.name
    };
    if let Some(file) = pick_best_file(
        &files,
        &target.game_version,
        loader,
        ReleaseChannel::Alpha,
    ) {
        return Err(input_error(format!(
            "{name} only has {} builds for Minecraft {} with {loader}. \
             Pick one from its file list to install it anyway.",
            release_type_name(file.release_type),
            target.game_version,
        )));
    }
    Err(input_error(format!(
        "{name} has no file for Minecraft {} with {loader}.",
        target.game_version
    )))
}

/// Names that identify what is installed, for spotting a dependency that is
/// already there under another source.
async fn installed_names(instance_id: &str, state: &State) -> Vec<String> {
    let Ok(items) = list_content(instance_id, None, None, state).await else {
        return Vec::new();
    };
    let mut names = Vec::new();
    for item in items {
        if let Some(project) = &item.project {
            names.push(project.title.clone());
            if let Some(slug) = &project.slug {
                names.push(slug.clone());
            }
        }
        if let Some(name) = item
            .embedded_metadata
            .as_ref()
            .and_then(|meta| meta.name.clone())
        {
            names.push(name);
        }
        names.push(item.file_name.replace(".disabled", ""));
    }
    names
}

struct DependencyPlan {
    install: Vec<(CfMod, CfFile)>,
    skipped: Vec<SkippedDependency>,
}

async fn plan_dependencies(
    client: &CurseforgeClient,
    root: &CfFile,
    installed_mod_ids: &HashSet<u64>,
    installed_names: &[String],
    target: &Target,
) -> DependencyPlan {
    let mut plan = DependencyPlan {
        install: Vec::new(),
        skipped: Vec::new(),
    };
    let mut seen: HashSet<u64> = installed_mod_ids.clone();
    seen.insert(root.mod_id);
    let mut queue: Vec<(u64, usize)> = required_dependency_ids(root)
        .into_iter()
        .map(|id| (id, 1))
        .collect();

    while let Some((mod_id, depth)) = queue.pop() {
        if !seen.insert(mod_id) {
            continue;
        }
        if plan.install.len() + plan.skipped.len() >= MAX_DEPENDENCIES {
            plan.skipped.push(SkippedDependency {
                mod_id,
                name: None,
                reason: "Too many dependencies to install at once".into(),
            });
            continue;
        }

        let item = match client.get_mod(mod_id).await {
            Ok(item) => item,
            Err(error) => {
                plan.skipped.push(SkippedDependency {
                    mod_id,
                    name: None,
                    reason: error.to_string(),
                });
                continue;
            }
        };
        if looks_installed(&item.slug, &item.name, installed_names) {
            plan.skipped.push(SkippedDependency {
                mod_id,
                name: Some(item.name.clone()),
                reason: "Already installed from another source".into(),
            });
            continue;
        }
        match pick_file_for_target(client, &item, target).await {
            Ok(file) => {
                if depth < MAX_DEPENDENCY_DEPTH {
                    queue.extend(
                        required_dependency_ids(&file)
                            .into_iter()
                            .map(|id| (id, depth + 1)),
                    );
                }
                plan.install.push((item, file));
            }
            Err(error) => plan.skipped.push(SkippedDependency {
                mod_id,
                name: Some(item.name.clone()),
                reason: error.to_string(),
            }),
        }
    }
    plan
}

async fn install_dependencies(
    instance_id: &str,
    client: &CurseforgeClient,
    root: &CfFile,
    target: &Target,
    state: &State,
) -> crate::Result<(Vec<InstalledDependency>, Vec<SkippedDependency>)> {
    let installed_mod_ids =
        store::get_instance_installed(&state.pool, instance_id)
            .await?
            .into_iter()
            .map(|row| row.mod_id as u64)
            .collect::<HashSet<_>>();
    let names = installed_names(instance_id, state).await;
    let plan =
        plan_dependencies(client, root, &installed_mod_ids, &names, target)
            .await;

    let mut installed = Vec::new();
    let mut skipped = plan.skipped;
    for (item, file) in plan.install {
        match download_into_instance(instance_id, client, &item, &file, state)
            .await
        {
            Ok(_) => installed.push(InstalledDependency {
                mod_id: item.id,
                name: item.name.clone(),
            }),
            Err(error) => skipped.push(SkippedDependency {
                mod_id: item.id,
                name: Some(item.name.clone()),
                reason: error.to_string(),
            }),
        }
    }
    Ok((installed, skipped))
}

pub(crate) async fn install_mod(
    instance_id: &str,
    client: &CurseforgeClient,
    mod_id: u64,
    file_id: Option<u64>,
    replace_existing: bool,
    allow_incompatible: bool,
    state: &State,
) -> crate::Result<InstallReport> {
    let target = resolve_target(instance_id, state).await?;
    if target.loader == ModLoader::Vanilla {
        return Err(input_error(
            "CurseForge mods need a mod loader. This instance has none.",
        ));
    }

    let item = client.get_mod(mod_id).await?;
    let existing = store::get_instance_installed(&state.pool, instance_id)
        .await?
        .into_iter()
        .filter(|row| row.mod_id as u64 == mod_id)
        .collect::<Vec<_>>();
    if !existing.is_empty() && !replace_existing {
        return Err(input_error(format!(
            "{} is already installed in this instance.",
            item.name
        )));
    }

    let file = match file_id {
        Some(file_id) => {
            let file = client.get_file(mod_id, file_id).await?;
            if !allow_incompatible
                && !file_matches(
                    &file,
                    &target.game_version,
                    target.loader.as_str(),
                )
            {
                return Err(input_error(format!(
                    "That file is not made for Minecraft {} with {}.",
                    target.game_version,
                    target.loader.as_str()
                )));
            }
            file
        }
        None => pick_file_for_target(client, &item, &target).await?,
    };

    // Fail before anything is written if the file cannot be downloaded
    resolve_download_url(client, &item, &file).await?;

    // Checked before the new file lands, or it would match itself
    let possible_duplicate = existing.is_empty()
        && possibly_installed(
            &item.slug,
            &item.name,
            &installed_names(instance_id, state).await,
        );

    let (new_path, new_sha1) =
        download_into_instance(instance_id, client, &item, &file, state)
            .await?;

    // Replace the previous copies: two files of the same mod stop the game
    let mut final_path = new_path;
    for old in existing {
        if old.sha1 == new_sha1 {
            continue;
        }
        final_path =
            replace_file(instance_id, &old.relative_path, final_path, state)
                .await?;
    }

    let (dependencies_installed, dependencies_skipped) =
        install_dependencies(instance_id, client, &file, &target, state)
            .await?;

    Ok(InstallReport {
        mod_id,
        file_id: file.id,
        name: item.name,
        relative_path: final_path,
        possible_duplicate,
        dependencies_installed,
        dependencies_skipped,
    })
}

/// Replaces the file at `project_path` with another file of the same mod.
pub(crate) async fn switch_file(
    instance_id: &str,
    client: &CurseforgeClient,
    project_path: &str,
    file_id: u64,
    state: &State,
) -> crate::Result<String> {
    let rows = store::get_instance_installed(&state.pool, instance_id).await?;
    let current = rows
        .iter()
        .find(|row| row.relative_path == project_path)
        .ok_or_else(|| {
            input_error("This file was not installed from CurseForge.")
        })?;
    let mod_id = current.mod_id as u64;
    let target = resolve_target(instance_id, state).await?;

    let item = client.get_mod(mod_id).await?;
    let file = client.get_file(mod_id, file_id).await?;
    let (new_path, new_sha1) =
        download_into_instance(instance_id, client, &item, &file, state)
            .await?;
    let final_path = if new_sha1 == current.sha1 {
        new_path
    } else {
        replace_file(instance_id, project_path, new_path, state).await?
    };

    // An update can add required mods. Failing to add one is not fatal.
    if let Err(error) =
        install_dependencies(instance_id, client, &file, &target, state).await
    {
        tracing::warn!("Could not install CurseForge dependencies: {error}");
    }
    Ok(final_path)
}

pub(crate) async fn mod_ids_in_instance(
    instance_id: &str,
    state: &State,
) -> crate::Result<Vec<u64>> {
    let mut ids = store::get_instance_installed(&state.pool, instance_id)
        .await?
        .into_iter()
        .map(|row| row.mod_id as u64)
        .collect::<Vec<_>>();
    ids.sort_unstable();
    ids.dedup();
    Ok(ids)
}

fn needs_check(
    check: Option<store::UpdateCheck>,
    force: bool,
    now: i64,
) -> bool {
    match check {
        None => true,
        Some(_) if force => true,
        Some(check) => now - check.checked_at >= UPDATE_CHECK_TTL_SECONDS,
    }
}

/// Looks up the newest file of every CurseForge mod in the instance whose
/// cached answer is stale, and stores it.
pub(crate) async fn refresh_updates(
    instance_id: &str,
    client: &CurseforgeClient,
    force: bool,
    state: &State,
) -> crate::Result<()> {
    let target = resolve_target(instance_id, state).await?;
    refresh_updates_for_target(instance_id, client, &target, force, state).await
}

async fn refresh_updates_for_target(
    instance_id: &str,
    client: &CurseforgeClient,
    target: &Target,
    force: bool,
    state: &State,
) -> crate::Result<()> {
    let rows = store::get_instance_installed(&state.pool, instance_id).await?;
    let loader = target.loader.as_str();
    let channel = target.channel().key();
    let now = chrono::Utc::now().timestamp();

    let mut stale = Vec::new();
    for mod_id in rows.iter().map(|row| row.mod_id).collect::<HashSet<_>>() {
        let check = store::get_update_check(
            &state.pool,
            mod_id,
            &target.game_version,
            loader,
            channel,
        )
        .await?;
        if needs_check(check, force, now) {
            stale.push(mod_id as u64);
        }
    }
    if stale.is_empty() {
        return Ok(());
    }

    let mods = client.get_mods(&stale).await?;
    let found = mods.iter().map(|item| item.id).collect::<HashSet<_>>();
    for item in &mods {
        let latest = pick_latest_index(
            &item.latest_files_indexes,
            &target.game_version,
            loader,
            target.channel(),
        );
        store::set_update_check(
            &state.pool,
            item.id as i64,
            &target.game_version,
            loader,
            channel,
            latest.map(|id| id as i64),
        )
        .await?;
    }
    // A mod CurseForge no longer returns has nothing to update to
    for mod_id in stale.into_iter().filter(|id| !found.contains(id)) {
        store::set_update_check(
            &state.pool,
            mod_id as i64,
            &target.game_version,
            loader,
            channel,
            None,
        )
        .await?;
    }
    Ok(())
}

/// Files in the instance that have a newer CurseForge file, as
/// `(relative_path, new_file_id)`.
async fn pending_updates(
    instance_id: &str,
    target: &Target,
    state: &State,
) -> crate::Result<Vec<(String, u64)>> {
    let rows = store::get_instance_installed(&state.pool, instance_id).await?;
    let mut updates = Vec::new();
    for row in rows {
        let check = store::get_update_check(
            &state.pool,
            row.mod_id,
            &target.game_version,
            target.loader.as_str(),
            target.channel().key(),
        )
        .await?;
        if let Some(latest) = check.and_then(|check| check.latest_file_id)
            && latest > row.file_id
        {
            updates.push((row.relative_path, latest as u64));
        }
    }
    Ok(updates)
}

/// The newest file id for a file path, from the cached update check.
pub(crate) async fn update_for_path(
    instance_id: &str,
    project_path: &str,
    state: &State,
) -> crate::Result<Option<u64>> {
    let target = resolve_target(instance_id, state).await?;
    Ok(pending_updates(instance_id, &target, state)
        .await?
        .into_iter()
        .find(|(path, _)| path == project_path)
        .map(|(_, file_id)| file_id))
}

pub(crate) async fn is_curseforge_file(
    instance_id: &str,
    project_path: &str,
    state: &State,
) -> crate::Result<bool> {
    Ok(store::get_instance_installed(&state.pool, instance_id)
        .await?
        .iter()
        .any(|row| row.relative_path == project_path))
}

/// Updates every CurseForge mod of the instance that has a newer file.
/// Returns `old path -> new path`.
pub(crate) async fn update_all(
    instance_id: &str,
    client: &CurseforgeClient,
    state: &State,
) -> crate::Result<HashMap<String, String>> {
    if mod_ids_in_instance(instance_id, state).await?.is_empty() {
        return Ok(HashMap::new());
    }
    let target = resolve_target(instance_id, state).await?;
    refresh_updates_for_target(instance_id, client, &target, true, state)
        .await?;

    // Locked files are skipped, as they are for Modrinth updates
    let locked = list_content(
        instance_id,
        None,
        Some(CacheBehaviour::StaleWhileRevalidateSkipOffline),
        state,
    )
    .await?
    .into_iter()
    .filter(|item| item.locked)
    .map(|item| item.file_path)
    .collect::<HashSet<_>>();

    let mut changed = HashMap::new();
    let mut failures = Vec::new();
    for (path, file_id) in pending_updates(instance_id, &target, state).await? {
        if locked.contains(&path) {
            continue;
        }
        match switch_file(instance_id, client, &path, file_id, state).await {
            Ok(new_path) => {
                changed.insert(path, new_path);
            }
            Err(error) => failures.push(format!("{path}: {error}")),
        }
    }
    if !failures.is_empty() {
        return Err(input_error(format!(
            "Updated {} CurseForge mod(s), but {} failed. {}",
            changed.len(),
            failures.len(),
            failures.join("; ")
        )));
    }
    Ok(changed)
}

fn spawn_background_refresh(instance: &Instance, state: &State) {
    let instance_id = instance.id.clone();
    {
        let Ok(mut running) = REFRESHING.lock() else {
            return;
        };
        if !running.insert(instance_id.clone()) {
            return;
        }
    }
    let pool = state.pool.clone();
    tokio::spawn(async move {
        let result = async {
            let state = State::get().await?;
            let Some(client) = super::client_if_configured(&pool).await else {
                return Ok(());
            };
            tokio::time::timeout(
                REFRESH_TIMEOUT,
                refresh_updates(&instance_id, &client, false, &state),
            )
            .await
            .map_err(|_| input_error("CurseForge update check timed out"))?
        }
        .await;
        if let Err(error) = result {
            tracing::debug!(
                "CurseForge background update check failed: {error}"
            );
        }
        if let Ok(mut running) = REFRESHING.lock() {
            running.remove(&instance_id);
        }
    });
}

/// Marks content items that came from CurseForge: project, version, owner,
/// platform and update state. `files` and `items` are in the same order.
pub(crate) async fn annotate_content_items(
    instance: &Instance,
    files: &[(String, ContentFile)],
    items: &mut [ContentItem],
    cache_behaviour: Option<CacheBehaviour>,
    state: &State,
) -> crate::Result<()> {
    if files.is_empty() {
        return Ok(());
    }
    let hashes = files
        .iter()
        .map(|(_, file)| file.hash.clone())
        .collect::<Vec<_>>();
    let rows = store::get_installed_by_sha1(&state.pool, &hashes).await?;
    if rows.is_empty() {
        return Ok(());
    }

    let mut latest_by_mod: HashMap<i64, i64> = HashMap::new();
    if let Some(set_id) = instance.applied_content_set_id.as_deref()
        && let Some(content_set) =
            content_rows::get_content_set(set_id, &state.pool).await?
        && content_set.loader != ModLoader::Vanilla
    {
        let loader = content_set.loader.as_str();
        let channel = instance.update_channel;
        let force = matches!(
            cache_behaviour,
            Some(CacheBehaviour::MustRevalidate | CacheBehaviour::Bypass)
        );
        let now = chrono::Utc::now().timestamp();

        let mut stale = Vec::new();
        let mut known = Vec::new();
        for mod_id in
            rows.values().map(|row| row.mod_id).collect::<HashSet<_>>()
        {
            let check = store::get_update_check(
                &state.pool,
                mod_id,
                &content_set.game_version,
                loader,
                channel.key(),
            )
            .await?;
            if needs_check(check, force, now) {
                stale.push(mod_id as u64);
            } else if let Some(latest) = check.and_then(|c| c.latest_file_id) {
                known.push((mod_id, latest));
            }
        }
        latest_by_mod.extend(known);

        // Never wait for the network while a list is built. A slow or missing
        // connection must not hold up the content tab, so the lookup runs in
        // the background and its answer shows up on the next list.
        if !stale.is_empty() {
            spawn_background_refresh(instance, state);
        }
    }

    for (index, (_, file)) in files.iter().enumerate() {
        let Some(row) = rows.get(&file.hash.to_ascii_lowercase()) else {
            continue;
        };
        let Some(item) = items.get_mut(index) else {
            continue;
        };
        let update = latest_by_mod
            .get(&row.mod_id)
            .copied()
            .filter(|latest| *latest > row.file_id);

        item.project = Some(ContentItemProject {
            id: prefixed_id(row.mod_id as u64),
            slug: row.slug.clone(),
            title: row.name.clone(),
            icon_url: row.icon_url.clone(),
            license: License {
                id: String::new(),
                name: String::new(),
                url: None,
            },
            categories: Vec::new(),
            additional_categories: Vec::new(),
        });
        item.version = Some(ContentItemVersion {
            id: prefixed_id(row.file_id as u64),
            version_number: row.version_name.clone(),
            file_name: item.file_name.clone(),
            date_published: row.file_date.clone(),
        });
        item.owner = row.author.as_ref().map(|author| ContentItemOwner {
            id: author.clone(),
            name: author.clone(),
            avatar_url: None,
            owner_type: OwnerType::User,
        });
        item.environment = None;
        item.platform = Some(ContentPlatform::Curseforge);
        item.has_update = update.is_some()
            && !item
                .source_kind
                .is_some_and(ContentSourceKind::is_shared_instance_managed);
        item.update_version_id = update.map(|id| prefixed_id(id as u64));
    }
    Ok(())
}
