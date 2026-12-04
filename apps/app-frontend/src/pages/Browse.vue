<script setup lang="ts">
import type { Labrinth } from '@modrinth/api-client'
import {
	CheckIcon,
	ClipboardCopyIcon,
	CompassIcon,
	ExternalIcon,
	GlobeIcon,
	PlusIcon,
	SpinnerIcon,
} from '@modrinth/assets'
import type { BrowseInstallContentType, CardAction, ProjectType, Tags } from '@modrinth/ui'
import {
	BrowsePageLayout,
	BrowseSidebar,
	commonMessages,
	defineMessages,
	formatProjectTypeSentence,
	getLatestMatchingInstallVersion,
	getSelectedInstallPreferences,
	getTargetInstallPreferences,
	injectNotificationManager,
	preferencesDiffer,
	provideBrowseManager,
	resolveInstallPlan,
	useBrowseSearch,
	useDebugLogger,
	useVIntl,
} from '@modrinth/ui'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { convertFileSrc } from '@tauri-apps/api/core'
import { openUrl } from '@tauri-apps/plugin-opener'
import type { Ref } from 'vue'
import { computed, inject, ref, shallowRef, watch } from 'vue'
import type { LocationQuery } from 'vue-router'
import { useRoute, useRouter } from 'vue-router'

import ContentSourceSwitch from '@/components/ui/ContentSourceSwitch.vue'
import ContextMenu from '@/components/ui/ContextMenu.vue'
import CurseforgeInstallModal from '@/components/ui/modal/CurseforgeInstallModal.vue'
import { useAppServerBrowse } from '@/composables/browse/use-app-server-browse'
import { errorMessage, useCurseforgeInstall } from '@/composables/curseforge/use-curseforge-install'
import { useAppEvent } from '@/composables/use-app-event'
import { get_project, get_search_results_v3, get_version_many } from '@/helpers/cache.js'
import {
	type ContentPlatform,
	curseforge_categories,
	curseforge_installed_mod_ids,
	curseforge_key_status,
	CURSEFORGE_LOADERS,
	curseforge_search,
	type CurseforgeProject,
	type CurseforgeSearchParams,
} from '@/helpers/curseforge'
import {
	get_installed_project_ids as getInstalledProjectIds,
	list as listInstances,
} from '@/helpers/instance'
import { get as getSettings, set as setSettings } from '@/helpers/settings.ts'
import { get_categories, get_game_versions, get_loaders } from '@/helpers/tags'
import { get_instance_worlds } from '@/helpers/worlds'
import {
	instanceDetailQueryOptions,
	instanceKeys,
	instanceLinkedProjectQueryOptions,
} from '@/pages/instance/query-options'
import { appSettingsModalOpenCurseforgeKey } from '@/providers/app-settings-modal'
import { type BreadcrumbDefinition, injectBreadcrumbManager } from '@/providers/breadcrumbs'
import { injectContentInstall } from '@/providers/content-install'
import { injectServerInstall } from '@/providers/server-install'
import { useTheming } from '@/store/state'

const { handleError } = injectNotificationManager()
const { formatMessage } = useVIntl()
const { installingServerProjects, playServerProject, showAddServerToInstanceModal } =
	injectServerInstall()
const { install: installVersion } = injectContentInstall()
const queryClient = useQueryClient()
const debugLog = useDebugLogger('Browse')

const router = useRouter()
const route = useRoute()
const displayedBrowseRoute = shallowRef(router.currentRoute.value)
watch(
	() => router.currentRoute.value,
	(nextRoute) => {
		if (nextRoute.path.startsWith('/browse/')) {
			displayedBrowseRoute.value = nextRoute
		}
	},
	{ immediate: true },
)
const breadcrumbMessages = defineMessages({
	discoverProjectType: {
		id: 'app.browse.discover-project-type',
		defaultMessage: 'Discover {projectType}',
	},
	discoverServers: {
		id: 'app.browse.discover-servers',
		defaultMessage: 'Discover servers',
	},
})
const breadcrumbLabel = computed(() => {
	const browseRoute = displayedBrowseRoute.value
	if (browseRoute.query.from === 'worlds' || browseRoute.params.projectType === 'server') {
		return formatMessage(breadcrumbMessages.discoverServers)
	}

	return formatMessage(breadcrumbMessages.discoverProjectType, {
		projectType: formatProjectTypeSentence(
			formatMessage,
			String(browseRoute.params.projectType ?? ''),
			2,
		),
	})
})
const themeStore = useTheming()
const browseRouteActive = computed(() => route.path.startsWith('/browse/'))
const isFromWorlds = computed(() => route.query.from === 'worlds')

const initialInstanceId = computed(() => String(route.query.i ?? ''))
const instanceQuery = useQuery(
	computed(() => ({
		...instanceDetailQueryOptions(initialInstanceId.value),
		enabled: !!initialInstanceId.value,
	})),
)
const instance = computed(() => instanceQuery.data.value ?? null)
const linkedInstanceProjectId = computed(() => instance.value?.link?.project_id ?? '')
const linkedInstanceProjectQuery = useQuery(
	computed(() => ({
		...instanceLinkedProjectQueryOptions(linkedInstanceProjectId.value),
		enabled: !!linkedInstanceProjectId.value,
	})),
)
const installedProjectIds: Ref<string[] | null> = ref(null)
const instanceHideInstalled = ref(route.query.ai === 'true')
const newlyInstalled = ref<string[]>([])
const hiddenInstanceProjectIds = ref<Set<string>>(new Set())
const hiddenInstanceProjectIdsInitialized = ref(false)
const isServerInstance = computed(
	() => linkedInstanceProjectQuery.data.value?.minecraft_server != null,
)

const breadcrumbManager = injectBreadcrumbManager()
const instanceBreadcrumbDefinition = {
	slot: 'instance',
	id: () => `instance:${String(displayedBrowseRoute.value.query.i ?? '')}`,
	label: () => instance.value?.name ?? formatMessage(commonMessages.loadingLabel),
	visual: () => ({
		type: 'image' as const,
		src: instance.value?.icon_path ? convertFileSrc(instance.value.icon_path) : undefined,
		alt: instance.value?.name,
		tintBy: String(displayedBrowseRoute.value.query.i ?? ''),
	}),
	to: () => {
		const instancePath = `/instance/${encodeURIComponent(
			String(displayedBrowseRoute.value.query.i ?? ''),
		)}`
		return displayedBrowseRoute.value.query.from === 'worlds'
			? `${instancePath}/worlds`
			: instancePath
	},
} satisfies BreadcrumbDefinition
const breadcrumbDefinition = {
	slot: 'browse',
	id: () =>
		`browse:${String(displayedBrowseRoute.value.params.projectType ?? '')}:${String(
			displayedBrowseRoute.value.query.i ?? '',
		)}:${String(displayedBrowseRoute.value.query.from ?? '')}`,
	label: breadcrumbLabel,
	to: () => displayedBrowseRoute.value.fullPath,
	visual: { type: 'icon', component: CompassIcon },
} satisfies BreadcrumbDefinition

function syncBreadcrumbs() {
	if (displayedBrowseRoute.value.query.i) {
		const instanceBreadcrumb = breadcrumbManager.reset(instanceBreadcrumbDefinition)
		breadcrumbManager.push(breadcrumbDefinition, { parent: instanceBreadcrumb })
		return
	}

	breadcrumbManager.reset(breadcrumbDefinition)
}

watch(displayedBrowseRoute, syncBreadcrumbs, { immediate: true, flush: 'sync' })

debugLog('fetching tags (categories, loaders, gameVersions)')
const [categories, loaders, availableGameVersions] = await Promise.all([
	get_categories()
		.catch(handleError)
		.then(ref<Labrinth.Tags.v2.Category[]>),
	get_loaders()
		.catch(handleError)
		.then(ref<Labrinth.Tags.v2.Loader[]>),
	get_game_versions()
		.catch(handleError)
		.then(ref<Labrinth.Tags.v2.GameVersion[]>),
])

// CurseForge as a second source of mods. The switch only exists on the mods tab, and the
// other tabs always show Modrinth, but the choice is remembered when switching tabs.
const contentSource = ref<ContentPlatform>(
	route.query.src === 'curseforge' ? 'curseforge' : 'modrinth',
)
const sourceSwitchVisible = computed(() => route.params.projectType === 'mod')
const isCurseforge = computed(
	() => sourceSwitchVisible.value && contentSource.value === 'curseforge',
)

const curseforgeKeyQuery = useQuery({
	queryKey: ['curseforge', 'key-status'],
	queryFn: curseforge_key_status,
	staleTime: 60_000,
})
await curseforgeKeyQuery.suspense().catch(() => undefined)
const curseforgeConfigured = computed(() => curseforgeKeyQuery.data.value?.configured ?? false)
const curseforgeCategoriesQuery = useQuery({
	queryKey: ['curseforge', 'categories'],
	queryFn: curseforge_categories,
	enabled: curseforgeConfigured,
	staleTime: 30 * 60_000,
	retry: false,
})
if (contentSource.value === 'curseforge' && curseforgeConfigured.value) {
	// Selected categories in the address are only understood once the list is here
	await curseforgeCategoriesQuery.suspense().catch(() => undefined)
}
const curseforgeCategories = computed(() => curseforgeCategoriesQuery.data.value ?? [])
const curseforgeTagCategories = computed<Labrinth.Tags.v2.Category[]>(() => {
	const seen = new Set<string>()
	return curseforgeCategories.value
		.filter((category) => {
			const key = category.name.toLowerCase()
			if (seen.has(key)) return false
			seen.add(key)
			return true
		})
		.map((category) => ({
			name: category.name,
			project_type: 'mod',
			header: 'categories',
			icon: '',
		}))
})
const curseforgeError = ref<string | null>(null)
const curseforgeNotice = ref<string | null>(null)
const curseforgeProjects = new Map<string, CurseforgeProject>()
const installedCurseforgeIds = ref<Set<number>>(new Set())
const newlyInstalledCurseforgeIds = ref<Set<number>>(new Set())
const hiddenCurseforgeIds = ref<Set<number>>(new Set())
const installingCurseforgeIds = ref<Set<number>>(new Set())
const curseforgeInstallModal = ref<InstanceType<typeof CurseforgeInstallModal> | null>(null)
const openCurseforgeSettings = inject(appSettingsModalOpenCurseforgeKey, null)
const { installMod: installCurseforgeMod } = useCurseforgeInstall()

const tags: Ref<Tags> = computed(() => ({
	gameVersions: availableGameVersions.value ?? [],
	loaders: loaders.value ?? [],
	categories: isCurseforge.value ? curseforgeTagCategories.value : (categories.value ?? []),
}))

if (isFromWorlds.value && route.params.projectType !== 'server') {
	router.replace({
		path: '/browse/server',
		query: route.query,
	})
}

const allInstalledIds = computed(
	() => new Set([...newlyInstalled.value, ...(installedProjectIds.value ?? [])]),
)

function syncHiddenInstanceProjectIds() {
	hiddenInstanceProjectIds.value = new Set([
		...(installedProjectIds.value ?? []),
		...newlyInstalled.value,
	])
	hiddenCurseforgeIds.value = new Set([
		...installedCurseforgeIds.value,
		...newlyInstalledCurseforgeIds.value,
	])
	hiddenInstanceProjectIdsInitialized.value = true
}

watch(
	installedProjectIds,
	(ids) => {
		if (!ids) return
		if (!hiddenInstanceProjectIdsInitialized.value) {
			syncHiddenInstanceProjectIds()
		}
	},
	{ immediate: true },
)

await initInstanceContext()

async function refreshInstalledProjectIds() {
	if (!route.query.i) {
		const instances = await queryClient
			.fetchQuery({
				queryKey: [...instanceKeys.all, 'installed-project-ids'],
				queryFn: listInstances,
				staleTime: 0,
			})
			.catch(handleError)
		if (!instances) return

		const ids = instances
			.map((gameInstance) => gameInstance.link?.project_id)
			.filter((id): id is string => !!id)
		debugLog('installedInstanceProjectIds loaded', { count: ids.length })
		installedProjectIds.value = ids
		return
	}

	if (route.query.from === 'worlds') {
		const targetInstanceId = route.query.i as string
		const worlds = await queryClient
			.fetchQuery({
				queryKey: instanceKeys.installedProjectIds(targetInstanceId, 'worlds'),
				queryFn: () => get_instance_worlds(targetInstanceId),
				staleTime: 0,
			})
			.catch(handleError)
		if (!worlds) return

		const serverProjectIds = worlds
			.filter((w) => w.type === 'server' && 'project_id' in w && w.project_id)
			.map((w) => (w as { project_id: string }).project_id)
		debugLog('installedServerProjectIds loaded', { count: serverProjectIds.length })
		installedProjectIds.value = serverProjectIds
		return
	}

	const targetInstanceId = route.query.i as string
	const ids = await queryClient
		.fetchQuery({
			queryKey: instanceKeys.installedProjectIds(targetInstanceId, 'content'),
			queryFn: () => getInstalledProjectIds(targetInstanceId),
			staleTime: 0,
		})
		.catch(handleError)
	if (!ids) return

	debugLog('installedProjectIds loaded', { count: ids.length })
	installedProjectIds.value = ids
}

async function refreshInstalledCurseforgeIds() {
	const targetInstanceId = route.query.i
	if (typeof targetInstanceId !== 'string' || !targetInstanceId || isFromWorlds.value) {
		installedCurseforgeIds.value = new Set()
		return
	}
	try {
		installedCurseforgeIds.value = new Set(await curseforge_installed_mod_ids(targetInstanceId))
		if (hiddenCurseforgeIds.value.size === 0) {
			hiddenCurseforgeIds.value = new Set(installedCurseforgeIds.value)
		}
	} catch (error) {
		debugLog('curseforge installed ids failed', error)
	}
}

async function initInstanceContext() {
	debugLog('initInstanceContext', {
		queryI: route.query.i,
		queryAi: route.query.ai,
		queryFrom: route.query.from,
	})
	await Promise.all([
		refreshInstalledProjectIds(),
		refreshInstalledCurseforgeIds(),
		route.query.i ? instanceQuery.suspense().catch(handleError) : Promise.resolve(),
	])

	if (route.query.i) {
		debugLog('instance loaded', {
			name: instance.value?.name,
			loader: instance.value?.loader,
			gameVersion: instance.value?.game_version,
		})

		if (instance.value?.link?.project_id) {
			await linkedInstanceProjectQuery.suspense().catch(handleError)
		}
	}
}

function setBrowseHideInstalledFlag(flag: 'hide_installed_modpacks', value: boolean) {
	themeStore.featureFlags[flag] = value
	getSettings()
		.then((settings) => {
			settings.feature_flags[flag] = value
			return setSettings(settings)
		})
		.catch(handleError)
}

const hideInstalledModpacks = computed({
	get: () => themeStore.getFeatureFlag('hide_installed_modpacks'),
	set: (value: boolean) => setBrowseHideInstalledFlag('hide_installed_modpacks', value),
})

const instanceFilters = computed(() => {
	const filters = []

	if (instance.value && projectType.value !== 'resourcepack') {
		const isVanillaShader = projectType.value === 'shader' && instance.value.loader === 'vanilla'
		const gameVersion = instance.value.game_version
		if (gameVersion && !isVanillaShader) {
			filters.push({ type: 'game_version', option: gameVersion })
		}

		const platform = instance.value.loader
		const supportedModLoaders = ['fabric', 'forge', 'quilt', 'neoforge']

		if (platform && projectType.value === 'mod' && supportedModLoaders.includes(platform)) {
			filters.push({ type: 'mod_loader', option: platform })
		}
		if (isVanillaShader) {
			filters.push({ type: 'shader_loader', option: 'vanilla' })
		}

		if (isServerInstance.value) {
			filters.push({ type: 'environment', option: 'client' })
		}
	}

	if (
		(instance.value || projectType.value === 'modpack') &&
		(projectType.value === 'modpack' ? hideInstalledModpacks.value : instanceHideInstalled.value) &&
		hiddenInstanceProjectIds.value.size > 0
	) {
		for (const id of hiddenInstanceProjectIds.value) {
			filters.push({ type: 'project_id', option: `project_id:${id}`, negative: true })
		}
	}

	return filters
})

const {
	serverPings,
	contextMenuRef,
	updateServerHits,
	getServerModpackContent,
	getServerCardActions,
	handleRightClick,
	handleOptionsClick,
} = useAppServerBrowse({
	instance,
	isFromWorlds,
	allInstalledIds,
	newlyInstalled,
	installingServerProjects,
	playServerProject,
	showAddServerToInstanceModal,
	handleError,
	router,
})

const offline = ref(!navigator.onLine)
window.addEventListener('offline', () => {
	debugLog('went offline')
	offline.value = true
})
window.addEventListener('online', () => {
	debugLog('went online')
	offline.value = false
})

const messages = defineMessages({
	contentFromCurseforge: {
		id: 'app.browse.content-from-curseforge',
		defaultMessage: 'Content from CurseForge',
	},
	curseforgeSingleFilter: {
		id: 'app.browse.curseforge.single-filter',
		defaultMessage:
			'CurseForge filters by one version, one loader and one category at a time. Only the first of each is used.',
	},
	downloadOnCurseforge: {
		id: 'app.browse.curseforge.download-on-curseforge',
		defaultMessage: 'Download on CurseForge',
	},
	distributionBlocked: {
		id: 'app.browse.curseforge.distribution-blocked',
		defaultMessage:
			'The author only allows downloads from CurseForge. Open the page to download it there.',
	},
	openOnCurseforge: {
		id: 'app.browse.curseforge.open',
		defaultMessage: 'Open on CurseForge',
	},
	contentFromModrinth: {
		id: 'app.browse.content-from-modrinth',
		defaultMessage: 'Content from Modrinth',
	},
	addServersToInstance: {
		id: 'app.browse.add-servers-to-instance',
		defaultMessage: 'Adding server to instance',
	},
	addToAnInstance: {
		id: 'app.browse.add-to-an-instance',
		defaultMessage: 'Add to an instance',
	},
	environmentProvidedByServer: {
		id: 'search.filter.locked.server-environment.title',
		defaultMessage: 'Only client-side mods can be added to the server instance',
	},
	gameVersionProvidedByInstance: {
		id: 'search.filter.locked.instance-game-version.title',
		defaultMessage: 'Game version is provided by the instance',
	},
	hideAddedServers: {
		id: 'app.browse.hide-added-servers',
		defaultMessage: 'Hide servers already added',
	},
	hideInstalledModpacks: {
		id: 'app.browse.hide-installed-modpacks',
		defaultMessage: 'Hide already installed',
	},
	installingToServer: {
		id: 'app.browse.server.installing',
		defaultMessage: 'Installing',
	},
	backToInstance: {
		id: 'app.browse.back-to-instance',
		defaultMessage: 'Back to instance',
	},
	serverInstanceContentWarning: {
		id: 'app.browse.server-instance-content-warning',
		defaultMessage:
			'Adding content may prevent you from joining this server. Any content you add will be removed when the managed server content is updated.',
	},
	modLoaderProvidedByInstance: {
		id: 'search.filter.locked.instance-loader.title',
		defaultMessage: 'Loader is provided by the instance',
	},
	providedByInstance: {
		id: 'search.filter.locked.instance',
		defaultMessage: 'Provided by the instance',
	},
	syncFilterButton: {
		id: 'search.filter.locked.instance.sync',
		defaultMessage: 'Sync with instance',
	},
})

const projectType = ref<ProjectType>(route.params.projectType as ProjectType)

function resetInstanceContext() {
	debugLog('instance context removed, resetting')
	installedProjectIds.value = null
	instanceHideInstalled.value = false
	newlyInstalled.value = []
	hiddenInstanceProjectIds.value = new Set()
	hiddenInstanceProjectIdsInitialized.value = false
	isServerInstance.value = false
	browseBreadcrumb.reset()
	void refreshInstalledProjectIds()
}

watch(
	() => route.params.projectType as ProjectType,
	async (newType) => {
		if (!browseRouteActive.value) {
			return
		}
		if (!newType || newType === projectType.value) return

		debugLog('projectType route param changed', { from: projectType.value, to: newType })
		projectType.value = newType
	},
)

watch(
	() => route.query.i,
	async (nextInstanceId, previousInstanceId) => {
		if (!route.path.startsWith('/browse') || nextInstanceId === previousInstanceId) return
		if (!nextInstanceId) {
			resetInstanceContext()
			return
		}

		installedProjectIds.value = null
		hiddenInstanceProjectIdsInitialized.value = false
		await Promise.all([instanceQuery.suspense().catch(handleError), refreshInstalledProjectIds()])
		if (instance.value?.link?.project_id) {
			await linkedInstanceProjectQuery.suspense().catch(handleError)
		}
	},
)

const selectableProjectTypes = computed(() => {
	let dataPacks = false,
		mods = false,
		modpacks = false

	if (instance.value) {
		if (
			availableGameVersions.value &&
			availableGameVersions.value.findIndex((x) => x.version === instance.value?.game_version) <=
				availableGameVersions.value.findIndex((x) => x.version === '1.13') &&
			!isServerInstance.value
		) {
			dataPacks = true
		}

		if (instance.value.loader !== 'vanilla') {
			mods = true
		}
	} else {
		dataPacks = true
		mods = true
		modpacks = true
	}

	const params: LocationQuery = {}

	if (route.query.i) params.i = route.query.i
	if (route.query.ai) params.ai = route.query.ai
	if (route.query.from) params.from = route.query.from

	const queryString = new URLSearchParams(params as Record<string, string>).toString()
	const suffix = queryString ? `?${queryString}` : ''

	if (isFromWorlds.value) {
		return [{ label: 'Servers', href: `/browse/server${suffix}` }]
	}

	return [
		{ label: 'Modpacks', href: `/browse/modpack${suffix}`, shown: modpacks },
		{ label: 'Mods', href: `/browse/mod${suffix}`, shown: mods },
		{ label: 'Resource Packs', href: `/browse/resourcepack${suffix}` },
		{ label: 'Data Packs', href: `/browse/datapack${suffix}`, shown: dataPacks },
		{ label: 'Shaders', href: `/browse/shader${suffix}` },
		{ label: 'Servers', href: `/browse/server${suffix}`, shown: !instance.value },
	]
})

const installContext = computed(() => {
	if (instance.value) {
		return {
			name: instance.value.name,
			loader: instance.value.loader,
			gameVersion: instance.value.game_version,
			iconSrc: instance.value.icon_path ? convertFileSrc(instance.value.icon_path) : null,
			backUrl: `/instance/${encodeURIComponent(instance.value.id)}${isFromWorlds.value ? '/worlds' : ''}`,
			backLabel: formatMessage(messages.backToInstance),
			heading: formatMessage(
				isFromWorlds.value ? messages.addServersToInstance : commonMessages.installingContentLabel,
			),
			warning:
				isServerInstance.value && instance.value.loader !== 'vanilla' && !isFromWorlds.value
					? formatMessage(messages.serverInstanceContentWarning)
					: undefined,
		}
	}
	return null
})

const installingProjectIds = ref<Set<string>>(new Set())

function setProjectInstalling(projectId: string, installing: boolean) {
	const next = new Set(installingProjectIds.value)
	if (installing) {
		next.add(projectId)
	} else {
		next.delete(projectId)
	}
	installingProjectIds.value = next
}

function getCurrentSelectedInstallPreferences(projectTypeValue: string) {
	return getSelectedInstallPreferences({
		contentType: projectTypeValue,
		selectedFilters: searchState.currentFilters.value,
		providedFilters: instanceFilters.value,
		overriddenProvidedFilterTypes: searchState.overriddenProvidedFilterTypes.value,
	})
}

function getInstanceInstallTargetPreferences(projectTypeValue: string) {
	return getTargetInstallPreferences(
		{
			gameVersion: instance.value?.game_version,
			loader: instance.value?.loader,
		},
		projectTypeValue,
	)
}

async function getInstallProjectVersions(projectId: string) {
	const project = await get_project(projectId, 'must_revalidate')
	return (await get_version_many(
		project.versions,
		'must_revalidate',
	)) as Labrinth.Versions.v2.Version[]
}

async function chooseInstanceInstallVersion(
	project: Labrinth.Search.v3.ResultSearchProject,
	projectTypeValue: string,
) {
	const targetInstance = instance.value
	if (!targetInstance) {
		return { versionId: null as string | null }
	}

	const selectedPreferences = getCurrentSelectedInstallPreferences(projectTypeValue)
	const targetPreferences = getInstanceInstallTargetPreferences(projectTypeValue)
	if (!preferencesDiffer(selectedPreferences, targetPreferences)) {
		return { versionId: null as string | null }
	}

	const selectedVersion = getLatestMatchingInstallVersion(
		await getInstallProjectVersions(project.project_id),
		selectedPreferences,
	)

	if (!selectedVersion) {
		return { versionId: null as string | null }
	}

	return { versionId: selectedVersion.id }
}

async function chooseFilterMatchingInstallVersion(
	project: Labrinth.Search.v3.ResultSearchProject,
	projectTypeValue: string,
) {
	const plan = await resolveInstallPlan({
		project: {
			project_id: project.project_id,
			title: project.title,
			icon_url: project.icon_url,
		},
		contentType: projectTypeValue as BrowseInstallContentType,
		selectedFilters: searchState.currentFilters.value,
		providedFilters: instanceFilters.value,
		overriddenProvidedFilterTypes: searchState.overriddenProvidedFilterTypes.value,
		targetPreferences: {},
		getProjectVersions: getInstallProjectVersions,
	})

	return { versionId: plan.versionId }
}

function getCardActions(
	result: Labrinth.Search.v3.ResultSearchProject,
	currentProjectType: string,
): CardAction[] {
	if (currentProjectType === 'server') {
		return getServerCardActions(result)
	}
	if (isCurseforgeResult(result)) {
		return getCurseforgeCardActions(result as CurseforgeHit)
	}

	const projectResult = result as Labrinth.Search.v3.ResultSearchProject & {
		installed?: boolean
		installing?: boolean
	}
	const isInstalled =
		projectResult.installed || allInstalledIds.value.has(projectResult.project_id || '')
	const isInstalling = installingProjectIds.value.has(projectResult.project_id)
	const showAsInstalled = isInstalled && currentProjectType !== 'modpack'

	const isModpack = projectResult.project_types?.includes('modpack')
	const shouldUseInstallIcon = !!instance.value || isModpack

	return [
		{
			key: 'install',
			label: formatMessage(
				isInstalling
					? messages.installingToServer
					: showAsInstalled
						? commonMessages.installedLabel
						: shouldUseInstallIcon
							? commonMessages.installButton
							: messages.addToAnInstance,
			),
			icon: isInstalling ? SpinnerIcon : showAsInstalled ? CheckIcon : PlusIcon,
			iconClass: isInstalling ? 'animate-spin' : undefined,
			disabled: showAsInstalled || isInstalling,
			color: 'brand',
			type: 'outlined',
			onClick: async () => {
				setProjectInstalling(projectResult.project_id, true)
				try {
					const selectedInstall = instance.value
						? await chooseInstanceInstallVersion(projectResult, currentProjectType)
						: isModpack
							? await chooseFilterMatchingInstallVersion(projectResult, currentProjectType)
							: { versionId: null as string | null }
					if (selectedInstall === null) {
						setProjectInstalling(projectResult.project_id, false)
						return
					}
					const selectedPreferences = getCurrentSelectedInstallPreferences(currentProjectType)
					await installVersion(
						projectResult.project_id,
						selectedInstall.versionId,
						instance.value ? instance.value.id : null,
						'SearchCard',
						(versionId, installedProjectIds) => {
							setProjectInstalling(projectResult.project_id, false)
							if (versionId) {
								onSearchResultsInstalled(installedProjectIds ?? [projectResult.project_id])
							}
						},
						(profile) => {
							router.push(`/instance/${profile}`)
						},
						{
							preferredLoader: instance.value?.loader ?? selectedPreferences.loaders?.[0],
							preferredGameVersion:
								instance.value?.game_version ?? selectedPreferences.gameVersions?.[0],
						},
					)
				} catch (err) {
					setProjectInstalling(projectResult.project_id, false)
					handleError(err)
				}
			},
		},
	]
}

function onSearchResultInstalled(id: string) {
	if (!newlyInstalled.value.includes(id)) {
		newlyInstalled.value = [...newlyInstalled.value, id]
	}
}

function onSearchResultsInstalled(ids: string[]) {
	newlyInstalled.value = Array.from(new Set([...newlyInstalled.value, ...ids]))
}

async function search(requestParams: string) {
	if (isCurseforge.value) {
		return await searchCurseforge()
	}
	curseforgeError.value = null
	curseforgeNotice.value = null
	debugLog('searching v3', requestParams)
	const isServer = projectType.value === 'server'

	const rawResults = await queryClient.fetchQuery({
		queryKey: ['search', 'v3', requestParams],
		queryFn: () =>
			get_search_results_v3(requestParams, 'must_revalidate') as Promise<{
				result: Labrinth.Search.v3.SearchResults & {
					hits: (Labrinth.Search.v3.ResultSearchProject & { installed?: boolean })[]
				}
			} | null>,
		staleTime: 30_000,
	})

	if (!rawResults) {
		return {
			projectHits: [],
			serverHits: [],
			total_hits: 0,
			per_page: 20,
		}
	}

	for (const hit of rawResults.result.hits) {
		for (const identifier of [hit.project_id, hit.slug]) {
			if (identifier) {
				queryClient.setQueryData(['projects', 'summary', identifier], hit)
			}
		}
	}

	if (isServer) {
		const hits = rawResults.result.hits ?? []
		updateServerHits(hits)
		return {
			projectHits: [],
			serverHits: hits,
			total_hits: rawResults.result.total_hits ?? 0,
			per_page: rawResults.result.hits_per_page,
		}
	}

	const hits = rawResults.result.hits.map((hit) => {
		const mapped: Labrinth.Search.v3.ResultSearchProject & { installed?: boolean } = {
			...hit,
		}

		if (instance.value || projectType.value === 'modpack') {
			const installedIds = new Set([...newlyInstalled.value, ...(installedProjectIds.value ?? [])])
			mapped.installed = installedIds.has(hit.project_id)
		}

		return mapped
	})

	return {
		projectHits: hits,
		serverHits: [],
		total_hits: rawResults.result.total_hits,
		per_page: rawResults.result.hits_per_page,
	}
}

type CurseforgeHit = Labrinth.Search.v3.ResultSearchProject & {
	installed?: boolean
	curseforge_mod_id: number
}

function isCurseforgeResult(result: { project_id?: string | null }): boolean {
	return !!result.project_id?.startsWith('curseforge:')
}

function toCurseforgeHit(project: CurseforgeProject): CurseforgeHit {
	curseforgeProjects.set(project.project_id, project)
	const installedIds = new Set([
		...installedCurseforgeIds.value,
		...newlyInstalledCurseforgeIds.value,
	])
	return {
		version_id: '',
		project_id: project.project_id,
		project_types: ['mod'],
		all_project_types: ['mod'],
		slug: project.slug,
		author: project.author,
		author_id: null,
		organization: null,
		organization_id: null,
		name: project.title,
		summary: project.summary,
		categories: project.categories.map((category) => category.name),
		display_categories: project.categories.slice(0, 3).map((category) => category.name),
		downloads: project.downloads,
		follows: project.likes,
		icon_url: project.icon_url,
		date_created: project.date_created,
		date_modified: project.date_modified,
		license: '',
		gallery: [],
		featured_gallery: project.screenshots[0]?.thumbnail_url ?? project.screenshots[0]?.url ?? null,
		color: null,
		loaders: project.loaders,
		installed: !!instance.value && installedIds.has(project.mod_id),
		curseforge_mod_id: project.mod_id,
	}
}

function currentCurseforgeParams(): CurseforgeSearchParams {
	const overridden = new Set(searchState.overriddenProvidedFilterTypes.value)
	const provided = instanceFilters.value.filter((filter) => !overridden.has(filter.type))
	const active = [...searchState.currentFilters.value, ...provided].filter(
		(filter) => !('negative' in filter && filter.negative),
	)
	const unique = (values: string[]) => [...new Set(values)]
	const options = (match: (type: string) => boolean) =>
		unique(active.filter((filter) => match(filter.type)).map((filter) => filter.option))

	const versions = options((type) => type === 'game_version')
	const modLoaders = options((type) => type === 'mod_loader').filter((loader) =>
		(CURSEFORGE_LOADERS as readonly string[]).includes(loader),
	)
	const categoryIds = options((type) => type.startsWith('category_'))
		.map(
			(name) =>
				curseforgeCategories.value.find((c) => c.name.toLowerCase() === name.toLowerCase())?.id,
		)
		.filter((id): id is number => id !== undefined)

	// CurseForge filters by one version, one loader and one category per search
	const tooMany = versions.length > 1 || modLoaders.length > 1 || categoryIds.length > 1
	curseforgeNotice.value = tooMany ? formatMessage(messages.curseforgeSingleFilter) : null

	// Quilt runs Fabric mods, and almost every mod CurseForge lists for it is a Fabric one
	const loader = modLoaders[0] === 'quilt' ? 'fabric' : (modLoaders[0] ?? null)
	const pageSize = searchState.maxResults.value
	return {
		query: searchState.query.value,
		game_version: versions[0] ?? null,
		loader,
		category_id: categoryIds[0] ?? null,
		sort: searchState.effectiveCurrentSortType.value.name,
		index: (searchState.currentPage.value - 1) * pageSize,
		page_size: pageSize,
	}
}

async function searchCurseforge() {
	const pageSize = searchState.maxResults.value
	const empty = { projectHits: [], serverHits: [], total_hits: 0, per_page: pageSize }
	if (!curseforgeConfigured.value) {
		curseforgeError.value = null
		curseforgeNotice.value = null
		return empty
	}

	const params = currentCurseforgeParams()
	debugLog('searching curseforge', params)
	try {
		const result = await queryClient.fetchQuery({
			queryKey: ['curseforge', 'search', params],
			queryFn: () => curseforge_search(params),
			staleTime: 30_000,
		})
		curseforgeError.value = null

		const hide = !!instance.value && instanceHideInstalled.value
		const hits = result.hits
			.filter((project) => !(hide && hiddenCurseforgeIds.value.has(project.mod_id)))
			.map(toCurseforgeHit)
		return {
			projectHits: hits,
			serverHits: [],
			total_hits: result.total_hits,
			per_page: result.page_size || pageSize,
		}
	} catch (error) {
		// Shown under the source switch. A toast per keystroke would be worse than the problem.
		curseforgeError.value = errorMessage(error)
		return empty
	}
}

function setContentSource(source: ContentPlatform) {
	if (contentSource.value === source) return
	contentSource.value = source

	// Categories are different on each source. Version, loader, sort and the search text carry over.
	const validCategories = new Set(
		(source === 'curseforge' ? curseforgeTagCategories.value : (categories.value ?? [])).map(
			(category) => category.name.toLowerCase(),
		),
	)
	searchState.currentFilters.value = searchState.currentFilters.value.filter(
		(filter) =>
			!filter.type.startsWith('category_') || validCategories.has(filter.option.toLowerCase()),
	)
	searchState.currentPage.value = 1
	void searchState.refreshSearch()
}

const curseforgeSupportedFilterTypes = (id: string) =>
	id === 'game_version' || id === 'mod_loader' || id.startsWith('category_')

const hiddenFilterTypes = computed(() =>
	isCurseforge.value
		? searchState.filters.value
				.map((filter) => filter.id)
				.filter((id) => !curseforgeSupportedFilterTypes(id))
		: [],
)

function markCurseforgeInstalled(modId: number) {
	newlyInstalledCurseforgeIds.value = new Set([...newlyInstalledCurseforgeIds.value, modId])
	installedCurseforgeIds.value = new Set([...installedCurseforgeIds.value, modId])
}

function setCurseforgeInstalling(modId: number, installing: boolean) {
	const next = new Set(installingCurseforgeIds.value)
	if (installing) next.add(modId)
	else next.delete(modId)
	installingCurseforgeIds.value = next
}

function getCurseforgeCardActions(result: CurseforgeHit): CardAction[] {
	const project = curseforgeProjects.get(result.project_id)
	const modId = result.curseforge_mod_id
	if (!project) return []

	if (!project.allow_distribution) {
		return [
			{
				key: 'open',
				label: formatMessage(messages.downloadOnCurseforge),
				icon: ExternalIcon,
				color: 'brand',
				type: 'outlined',
				tooltip: formatMessage(messages.distributionBlocked),
				onClick: () => {
					openUrl(project.website_url).catch(handleError)
				},
			},
		]
	}

	const isInstalling = installingCurseforgeIds.value.has(modId)
	const isInstalled =
		!!instance.value &&
		(installedCurseforgeIds.value.has(modId) || newlyInstalledCurseforgeIds.value.has(modId))
	return [
		{
			key: 'install',
			label: formatMessage(
				isInstalling
					? messages.installingToServer
					: isInstalled
						? commonMessages.installedLabel
						: instance.value
							? commonMessages.installButton
							: messages.addToAnInstance,
			),
			icon: isInstalling ? SpinnerIcon : isInstalled ? CheckIcon : PlusIcon,
			iconClass: isInstalling ? 'animate-spin' : undefined,
			disabled: isInstalled || isInstalling,
			color: 'brand',
			type: 'outlined',
			onClick: async () => {
				if (!instance.value) {
					await curseforgeInstallModal.value?.show(project)
					return
				}
				setCurseforgeInstalling(modId, true)
				try {
					const report = await installCurseforgeMod(instance.value.id, project)
					if (report) markCurseforgeInstalled(modId)
				} finally {
					setCurseforgeInstalling(modId, false)
				}
			},
		},
	]
}

function handleCurseforgeContextMenu(event: MouseEvent, result: CurseforgeHit) {
	contextMenuRef.value?.showMenu(event, result, [
		{ name: 'open_curseforge_link' },
		{ name: 'copy_curseforge_link' },
	])
}

function curseforgeUrlOf(result: { project_id?: string | null }) {
	return result.project_id ? curseforgeProjects.get(result.project_id)?.website_url : undefined
}

function onContextMenu(event: MouseEvent, result: Labrinth.Search.v3.ResultSearchProject) {
	if (isCurseforgeResult(result)) {
		handleCurseforgeContextMenu(event, result as CurseforgeHit)
		return
	}
	handleRightClick(event, result)
}

function onContextMenuOption(args: Parameters<typeof handleOptionsClick>[0]) {
	if (args.option === 'open_curseforge_link' || args.option === 'copy_curseforge_link') {
		const url = curseforgeUrlOf(args.item as { project_id?: string })
		if (!url) return
		if (args.option === 'open_curseforge_link') openUrl(url).catch(handleError)
		else void navigator.clipboard.writeText(url)
		return
	}
	handleOptionsClick(args)
}

watch(contentSource, () => {
	curseforgeError.value = null
	curseforgeNotice.value = null
})

// The key can be added or removed in the settings while this page is open
watch(curseforgeConfigured, () => {
	if (isCurseforge.value) void searchState.refreshSearch()
})

// Back and forward navigation changes the address, not the switch
watch(
	() => route.query.src,
	(source) => {
		if (source === 'curseforge' || source === 'modrinth') {
			if (source !== contentSource.value) setContentSource(source)
		}
	},
)

const lockedFilterMessages = computed(() => ({
	gameVersion: formatMessage(messages.gameVersionProvidedByInstance),
	modLoader: formatMessage(messages.modLoaderProvidedByInstance),
	environment: formatMessage(messages.environmentProvidedByServer),
	syncButton: formatMessage(messages.syncFilterButton),
	providedBy: formatMessage(messages.providedByInstance),
}))

const searchState = useBrowseSearch({
	projectType,
	tags,
	active: browseRouteActive,
	providedFilters: instanceFilters,
	search,
	persistentQueryParams: ['i', 'ai', 'from', 'src'],
	getExtraQueryParams: () => ({
		ai: instanceHideInstalled.value ? 'true' : undefined,
		src: sourceSwitchVisible.value ? contentSource.value : undefined,
	}),
})

watch(
	[
		() => searchState.query.value,
		() =>
			searchState.isServerType.value
				? searchState.serverCurrentFilters.value
				: searchState.currentFilters.value,
		() => projectType.value,
	],
	() => {
		if (instance.value || projectType.value === 'modpack') {
			syncHiddenInstanceProjectIds()
		}
	},
	{ deep: true },
)

if (instance.value?.game_version) {
	const gv = instance.value.game_version
	const alreadyHasGv = searchState.serverCurrentFilters.value.some(
		(f) => f.type === 'server_game_version' && f.option === gv,
	)
	if (!alreadyHasGv) {
		searchState.serverCurrentFilters.value.push({ type: 'server_game_version', option: gv })
	}
}

void searchState.refreshSearch()

useAppEvent('instance', async (event) => {
	if (event.event === 'created' || event.event === 'removed') {
		if (!route.query.i) {
			await refreshInstalledProjectIds()
			if (projectType.value === 'modpack') {
				if (event.event === 'removed') {
					syncHiddenInstanceProjectIds()
				}
				await searchState.refreshSearch()
			}
		}
	}

	if (instance.value && event.instance_id === instance.value.id && event.event === 'synced') {
		await Promise.all([refreshInstalledProjectIds(), refreshInstalledCurseforgeIds()])
		await searchState.refreshSearch()
	}
})

function getProjectBrowseQuery() {
	if (!browseRouteActive.value) {
		return undefined
	}
	if (!installContext.value) return undefined
	return {
		...route.query,
		b: route.fullPath,
	}
}

const advancedFiltersCollapsed = computed({
	get: () => themeStore.getFeatureFlag('advanced_filters_collapsed'),
	set: (value) => {
		themeStore.featureFlags['advanced_filters_collapsed'] = value
		getSettings()
			.then((settings) => {
				settings.feature_flags['advanced_filters_collapsed'] = value
				return setSettings(settings)
			})
			.catch(handleError)
	},
})

const dismissedPhotosensitivityFilterWarning = computed({
	get: () => themeStore.getFeatureFlag('dismissed_photosensitivity_filter_warning'),
	set: (value) => {
		themeStore.featureFlags['dismissed_photosensitivity_filter_warning'] = value
		getSettings()
			.then((settings) => {
				settings.feature_flags['dismissed_photosensitivity_filter_warning'] = value
				return setSettings(settings)
			})
			.catch(handleError)
	},
})

provideBrowseManager({
	tags,
	projectType,
	...searchState,
	advancedFiltersCollapsed,
	dismissedPhotosensitivityFilterWarning,
	getProjectLink: (result: Labrinth.Search.v3.ResultSearchProject) => {
		if (isCurseforgeResult(result)) {
			return {
				path: `/curseforge/${result.project_id.slice('curseforge:'.length)}`,
				// Lets the page lead back to this exact search
				query: { ...getProjectBrowseQuery(), b: route.fullPath },
			}
		}
		return {
			path: `/project/${result.project_id ?? result.slug}`,
			query: getProjectBrowseQuery(),
		}
	},
	getServerProjectLink: (result: Labrinth.Search.v3.ResultSearchProject) => ({
		path: `/project/${result.slug ?? result.project_id}`,
		query: getProjectBrowseQuery(),
	}),
	selectableProjectTypes,
	showProjectTypeTabs: computed(() => true),
	variant: 'app',
	getCardActions,
	installContext,
	providedFilters: instanceFilters,
	hideInstalled: computed({
		get: () => {
			if (projectType.value === 'modpack') return hideInstalledModpacks.value
			return instanceHideInstalled.value
		},
		set: (val: boolean) => {
			if (projectType.value === 'modpack') {
				hideInstalledModpacks.value = val
				if (val) syncHiddenInstanceProjectIds()
				return
			}
			instanceHideInstalled.value = val
			if (val) syncHiddenInstanceProjectIds()
		},
	}),
	showHideInstalled: computed(() => projectType.value === 'modpack' || !!instance.value),
	hideInstalledLabel: computed(() =>
		formatMessage(
			isFromWorlds.value
				? messages.hideAddedServers
				: projectType.value === 'modpack'
					? messages.hideInstalledModpacks
					: commonMessages.hideInstalledContentLabel,
		),
	),
	onInstalled: onSearchResultInstalled,
	serverPings,
	getServerModpackContent,
	onContextMenu,
	hiddenFilterTypes,
	offline,
	lockedFilterMessages,
})
</script>

<template>
	<div class="flex flex-col gap-3 p-6">
		<p class="m-0 text-sm text-secondary">
			{{
				formatMessage(isCurseforge ? messages.contentFromCurseforge : messages.contentFromModrinth)
			}}
		</p>
		<BrowsePageLayout>
			<template #after>
				<ContextMenu ref="contextMenuRef" @option-clicked="onContextMenuOption">
					<template #open_link>
						<GlobeIcon /> {{ formatMessage(commonMessages.openInModrinthButton) }} <ExternalIcon />
					</template>
					<template #copy_link>
						<ClipboardCopyIcon /> {{ formatMessage(commonMessages.copyLinkButton) }}
					</template>
					<template #open_curseforge_link>
						<GlobeIcon /> {{ formatMessage(messages.openOnCurseforge) }} <ExternalIcon />
					</template>
					<template #copy_curseforge_link>
						<ClipboardCopyIcon /> {{ formatMessage(commonMessages.copyLinkButton) }}
					</template>
				</ContextMenu>
			</template>
		</BrowsePageLayout>
		<CurseforgeInstallModal ref="curseforgeInstallModal" @installed="markCurseforgeInstalled" />
		<Teleport v-if="browseRouteActive" to="#sidebar-teleport-target">
			<BrowseSidebar>
				<template #prepend>
					<ContentSourceSwitch
						v-if="sourceSwitchVisible"
						:model-value="contentSource"
						:needs-key="contentSource === 'curseforge' && !curseforgeConfigured"
						:notice="curseforgeNotice"
						:error="curseforgeError"
						@update:model-value="setContentSource"
						@open-settings="openCurseforgeSettings?.()"
					/>
				</template>
			</BrowseSidebar>
		</Teleport>
	</div>
</template>
