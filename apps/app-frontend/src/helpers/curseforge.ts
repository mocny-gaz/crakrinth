import { invoke } from '@tauri-apps/api/core'

/** Prefix of CurseForge project and file ids, so they never clash with Modrinth ids */
export const CURSEFORGE_ID_PREFIX = 'curseforge:'

export type ContentPlatform = 'modrinth' | 'curseforge'

export type CurseforgeLoader = 'fabric' | 'forge' | 'neoforge' | 'quilt'

export const CURSEFORGE_LOADERS: readonly CurseforgeLoader[] = [
	'fabric',
	'forge',
	'neoforge',
	'quilt',
]

export interface CurseforgeKeyStatus {
	configured: boolean
	source: 'user' | 'build' | 'none'
}

export interface CurseforgeCategory {
	id: number
	name: string
	slug: string
	icon_url: string | null
	parent_category_id: number | null
	is_class: boolean
}

export interface CurseforgeAuthor {
	id: number
	name: string
	url: string | null
}

export interface CurseforgeScreenshot {
	title: string | null
	description: string | null
	url: string
	thumbnail_url: string | null
}

export interface CurseforgeProject {
	mod_id: number
	project_id: string
	slug: string
	title: string
	summary: string
	icon_url: string | null
	author: string
	authors: CurseforgeAuthor[]
	downloads: number
	likes: number
	categories: CurseforgeCategory[]
	game_versions: string[]
	loaders: string[]
	date_created: string
	date_modified: string
	date_released: string
	website_url: string
	source_url: string | null
	issues_url: string | null
	wiki_url: string | null
	screenshots: CurseforgeScreenshot[]
	allow_distribution: boolean
}

export interface CurseforgeFile {
	file_id: number
	version_id: string
	mod_id: number
	display_name: string
	file_name: string
	release_type: 'release' | 'beta' | 'alpha'
	date: string
	size: number
	downloads: number
	game_versions: string[]
	loaders: string[]
	download_available: boolean
	sha1: string | null
	required_dependencies: number[]
}

export interface CurseforgeSearchParams {
	query: string
	game_version: string | null
	loader: string | null
	category_id: number | null
	sort: string
	index: number
	page_size: number
}

export interface CurseforgeSearchResult {
	hits: CurseforgeProject[]
	total_hits: number
	index: number
	page_size: number
}

export interface CurseforgeInstallReport {
	mod_id: number
	file_id: number
	name: string
	relative_path: string
	possible_duplicate: boolean
	dependencies_installed: { mod_id: number; name: string }[]
	dependencies_skipped: { mod_id: number; name: string | null; reason: string }[]
}

export function isCurseforgeId(id: string | null | undefined): boolean {
	return !!id && id.startsWith(CURSEFORGE_ID_PREFIX)
}

export function curseforgeModId(id: string | number): number | null {
	const raw = String(id).startsWith(CURSEFORGE_ID_PREFIX)
		? String(id).slice(CURSEFORGE_ID_PREFIX.length)
		: String(id)
	const parsed = Number(raw)
	return Number.isInteger(parsed) && parsed > 0 ? parsed : null
}

export async function curseforge_key_status(): Promise<CurseforgeKeyStatus> {
	return await invoke('plugin:curseforge|curseforge_key_status')
}

export async function curseforge_set_api_key(key: string | null): Promise<CurseforgeKeyStatus> {
	return await invoke('plugin:curseforge|curseforge_set_api_key', { key })
}

export async function curseforge_search(
	params: CurseforgeSearchParams,
): Promise<CurseforgeSearchResult> {
	return await invoke('plugin:curseforge|curseforge_search', { params })
}

export async function curseforge_categories(): Promise<CurseforgeCategory[]> {
	return await invoke('plugin:curseforge|curseforge_categories')
}

export async function curseforge_get_project(modId: number): Promise<CurseforgeProject> {
	return await invoke('plugin:curseforge|curseforge_get_project', { modId })
}

export async function curseforge_get_description(modId: number): Promise<string> {
	return await invoke('plugin:curseforge|curseforge_get_description', { modId })
}

export async function curseforge_get_files(
	modId: number,
	gameVersion: string | null,
	loader: string | null,
	index = 0,
	pageSize = 50,
): Promise<{ files: CurseforgeFile[]; total: number }> {
	return await invoke('plugin:curseforge|curseforge_get_files', {
		modId,
		gameVersion,
		loader,
		index,
		pageSize,
	})
}

export async function curseforge_installed_mod_ids(instanceId: string): Promise<number[]> {
	return await invoke('plugin:curseforge|curseforge_installed_mod_ids', { instanceId })
}

export async function curseforge_install(
	instanceId: string,
	modId: number,
	fileId: number | null = null,
	replaceExisting = false,
	allowIncompatible = false,
): Promise<CurseforgeInstallReport> {
	return await invoke('plugin:curseforge|curseforge_install', {
		instanceId,
		modId,
		fileId,
		replaceExisting,
		allowIncompatible,
	})
}

/** Loaders a CurseForge file for `loader` can run on, best first. Quilt also runs Fabric mods. */
export function curseforgeLoaderCandidates(loader: string | null | undefined): string[] {
	switch ((loader ?? '').toLowerCase()) {
		case 'quilt':
			return ['quilt', 'fabric']
		case 'fabric':
			return ['fabric']
		case 'forge':
			return ['forge']
		case 'neoforge':
			return ['neoforge']
		default:
			return []
	}
}

export interface CurseforgeInstanceLike {
	id: string
	name: string
	loader: string
	game_version: string
	icon_path?: string | null
}

export type CurseforgeCompatibility = 'ok' | 'no-loader' | 'loader' | 'version'

/**
 * Whether a mod can be installed in an instance, judged from the loaders and game versions
 * CurseForge lists for it. An unknown list is never a reason to refuse: the install itself
 * answers precisely.
 */
export function curseforgeCompatibility(
	project: Pick<CurseforgeProject, 'loaders' | 'game_versions'>,
	instance: Pick<CurseforgeInstanceLike, 'loader' | 'game_version'>,
): CurseforgeCompatibility {
	const candidates = curseforgeLoaderCandidates(instance.loader)
	if (candidates.length === 0) return 'no-loader'
	if (project.loaders.length > 0 && !candidates.some((c) => project.loaders.includes(c))) {
		return 'loader'
	}
	if (project.game_versions.length > 0 && !project.game_versions.includes(instance.game_version)) {
		return 'version'
	}
	return 'ok'
}

/** Whether a file can be installed in an instance */
export function curseforgeFileCompatible(
	file: Pick<CurseforgeFile, 'loaders' | 'game_versions'>,
	instance: Pick<CurseforgeInstanceLike, 'loader' | 'game_version'>,
): boolean {
	const candidates = curseforgeLoaderCandidates(instance.loader)
	if (candidates.length === 0) return false
	if (!file.game_versions.includes(instance.game_version)) return false
	// Old files carry no loader tag and are accepted
	return file.loaders.length === 0 || candidates.some((c) => file.loaders.includes(c))
}
