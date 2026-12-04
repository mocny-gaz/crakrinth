<script setup lang="ts">
import { CheckIcon, DownloadIcon, ExternalIcon, LeftArrowIcon, SpinnerIcon } from '@modrinth/assets'
import {
	Avatar,
	Button,
	ContentSourceBadge,
	defineMessages,
	injectNotificationManager,
	useVIntl,
} from '@modrinth/ui'
import { renderString } from '@modrinth/utils'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { openUrl } from '@tauri-apps/plugin-opener'
import dayjs from 'dayjs'
import relativeTime from 'dayjs/plugin/relativeTime'
import { computed, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import CurseforgeInstallModal from '@/components/ui/modal/CurseforgeInstallModal.vue'
import { errorMessage, useCurseforgeInstall } from '@/composables/curseforge/use-curseforge-install'
import {
	curseforge_get_description,
	curseforge_get_files,
	curseforge_get_project,
	curseforge_installed_mod_ids,
	type CurseforgeFile,
	curseforgeFileCompatible,
	curseforgeModId,
	type CurseforgeProject,
} from '@/helpers/curseforge'
import { instanceDetailQueryOptions, instanceKeys } from '@/pages/instance/query-options'
import { useBreadcrumb } from '@/providers/breadcrumbs'

dayjs.extend(relativeTime)

const { formatMessage } = useVIntl()
const { handleError } = injectNotificationManager()
const { installMod } = useCurseforgeInstall()
const route = useRoute()
const router = useRouter()
const queryClient = useQueryClient()

const messages = defineMessages({
	back: {
		id: 'app.curseforge.page.back',
		defaultMessage: 'Back',
	},
	backToInstance: {
		id: 'app.curseforge.page.back-to-instance',
		defaultMessage: 'Back to instance',
	},
	description: {
		id: 'app.curseforge.page.tab.description',
		defaultMessage: 'Description',
	},
	files: {
		id: 'app.curseforge.page.tab.files',
		defaultMessage: 'Files',
	},
	gallery: {
		id: 'app.curseforge.page.tab.gallery',
		defaultMessage: 'Gallery',
	},
	install: {
		id: 'app.curseforge.page.install',
		defaultMessage: 'Install',
	},
	installed: {
		id: 'app.curseforge.page.installed',
		defaultMessage: 'Installed',
	},
	addToInstance: {
		id: 'app.curseforge.page.add-to-instance',
		defaultMessage: 'Add to an instance',
	},
	viewOnCurseforge: {
		id: 'app.curseforge.page.view-on-curseforge',
		defaultMessage: 'View on CurseForge',
	},
	downloadOnCurseforge: {
		id: 'app.curseforge.page.download-on-curseforge',
		defaultMessage: 'Download on CurseForge',
	},
	notFound: {
		id: 'app.curseforge.page.not-found',
		defaultMessage: 'This CurseForge project could not be found.',
	},
	restricted: {
		id: 'app.curseforge.page.restricted',
		defaultMessage:
			'The author only allows downloads from CurseForge. Download it there and add the file to an instance by hand.',
	},
	downloads: {
		id: 'app.curseforge.page.downloads',
		defaultMessage: '{count} downloads',
	},
	updated: {
		id: 'app.curseforge.page.updated',
		defaultMessage: 'Updated {time}',
	},
	loadingFiles: {
		id: 'app.curseforge.page.files.loading',
		defaultMessage: 'Loading files',
	},
	noFiles: {
		id: 'app.curseforge.page.files.none',
		defaultMessage: 'No files match this instance.',
	},
	onlyCompatible: {
		id: 'app.curseforge.page.files.only-compatible',
		defaultMessage: 'Only files for {instance}',
	},
	switchFile: {
		id: 'app.curseforge.page.files.switch',
		defaultMessage: 'Switch to this file',
	},
	installAnyway: {
		id: 'app.curseforge.page.files.install-anyway',
		defaultMessage: 'Install anyway',
	},
	unavailable: {
		id: 'app.curseforge.page.files.unavailable',
		defaultMessage: 'Not downloadable here',
	},
	source: {
		id: 'app.curseforge.page.links.source',
		defaultMessage: 'Source',
	},
	issues: {
		id: 'app.curseforge.page.links.issues',
		defaultMessage: 'Issues',
	},
	wiki: {
		id: 'app.curseforge.page.links.wiki',
		defaultMessage: 'Wiki',
	},
})

const modId = computed(() => curseforgeModId(String(route.params.id ?? '')))
const instanceId = computed(() =>
	typeof route.query.i === 'string' && route.query.i ? route.query.i : null,
)

const tab = ref<'description' | 'files' | 'gallery'>('description')
const showAllFiles = ref(false)
const installingFiles = ref<Set<number>>(new Set())
const installingLatest = ref(false)
const installModal = ref<InstanceType<typeof CurseforgeInstallModal> | null>(null)

const projectQuery = useQuery({
	queryKey: computed(() => ['curseforge', 'project', modId.value]),
	queryFn: () => curseforge_get_project(modId.value as number),
	enabled: computed(() => modId.value !== null),
	staleTime: 5 * 60_000,
	retry: false,
})
const project = computed<CurseforgeProject | null>(() => projectQuery.data.value ?? null)

const instanceQuery = useQuery(
	computed(() => ({
		...instanceDetailQueryOptions(instanceId.value ?? ''),
		enabled: !!instanceId.value,
	})),
)
const instance = computed(() => instanceQuery.data.value ?? null)

const installedIdsQuery = useQuery({
	queryKey: computed(() => ['curseforge', 'installed-ids', instanceId.value]),
	queryFn: () => curseforge_installed_mod_ids(instanceId.value as string),
	enabled: computed(() => !!instanceId.value),
	staleTime: 0,
})
const isInstalled = computed(
	() => !!modId.value && (installedIdsQuery.data.value ?? []).includes(modId.value),
)

const descriptionQuery = useQuery({
	queryKey: computed(() => ['curseforge', 'description', modId.value]),
	queryFn: () => curseforge_get_description(modId.value as number),
	enabled: computed(() => modId.value !== null && tab.value === 'description'),
	staleTime: 10 * 60_000,
	retry: false,
})
const descriptionHtml = computed(() => renderString(descriptionQuery.data.value ?? ''))

const filterByInstance = computed(() => !!instance.value && !showAllFiles.value)
const filesQuery = useQuery({
	queryKey: computed(() => [
		'curseforge',
		'files',
		modId.value,
		filterByInstance.value ? instance.value?.game_version : null,
		filterByInstance.value ? instance.value?.loader : null,
	]),
	queryFn: () =>
		curseforge_get_files(
			modId.value as number,
			filterByInstance.value ? (instance.value?.game_version ?? null) : null,
			filterByInstance.value ? (instance.value?.loader ?? null) : null,
		),
	enabled: computed(
		() => modId.value !== null && tab.value === 'files' && (!instanceId.value || !!instance.value),
	),
	staleTime: 5 * 60_000,
	retry: false,
})
const files = computed(() => filesQuery.data.value?.files ?? [])

const breadcrumbLabel = computed(() => project.value?.title ?? '')
useBreadcrumb({
	slot: 'project',
	id: () => `curseforge:${String(route.params.id ?? '')}`,
	label: breadcrumbLabel,
	visual: () => ({
		type: 'image',
		src: project.value?.icon_url,
		alt: breadcrumbLabel.value,
		tintBy: String(route.params.id ?? ''),
	}),
	to: () => route.fullPath,
})

const backUrl = computed(() => {
	const browsePath = route.query.b
	if (typeof browsePath === 'string' && browsePath.startsWith('/browse/')) return browsePath
	if (instanceId.value) return `/instance/${encodeURIComponent(instanceId.value)}`
	return '/browse/mod?src=curseforge'
})
const backLabel = computed(() =>
	instanceId.value && typeof route.query.b !== 'string'
		? formatMessage(messages.backToInstance)
		: formatMessage(messages.back),
)

const numberFormat = new Intl.NumberFormat(undefined, { notation: 'compact' })

function formatSize(bytes: number): string {
	if (bytes >= 1024 * 1024) return `${(bytes / 1024 / 1024).toFixed(1)} MB`
	if (bytes >= 1024) return `${Math.round(bytes / 1024)} KB`
	return `${bytes} B`
}

const releaseColors: Record<string, string> = {
	release: 'text-green',
	beta: 'text-orange',
	alpha: 'text-red',
}

function fileState(file: CurseforgeFile): 'ok' | 'incompatible' | 'unavailable' {
	if (!file.download_available) return 'unavailable'
	if (instance.value && !curseforgeFileCompatible(file, instance.value)) return 'incompatible'
	return 'ok'
}

async function refreshInstalled() {
	await queryClient.invalidateQueries({ queryKey: ['curseforge', 'installed-ids'] })
	if (instanceId.value) {
		await queryClient.invalidateQueries({ queryKey: instanceKeys.all })
	}
}

async function installLatest() {
	const current = project.value
	if (!current) return
	if (!instance.value) {
		await installModal.value?.show(current)
		return
	}
	installingLatest.value = true
	try {
		const report = await installMod(instance.value.id, current)
		if (report) await refreshInstalled()
	} finally {
		installingLatest.value = false
	}
}

async function installFile(file: CurseforgeFile) {
	const current = project.value
	if (!current || installingFiles.value.has(file.file_id)) return
	if (!instance.value) {
		await installModal.value?.show(current, {
			fileId: file.file_id,
			fileLabel: file.display_name,
		})
		return
	}
	installingFiles.value = new Set([...installingFiles.value, file.file_id])
	try {
		const report = await installMod(instance.value.id, current, {
			fileId: file.file_id,
			replaceExisting: isInstalled.value,
			allowIncompatible: fileState(file) === 'incompatible',
		})
		if (report) await refreshInstalled()
	} finally {
		const rest = new Set(installingFiles.value)
		rest.delete(file.file_id)
		installingFiles.value = rest
	}
}

function open(url: string | null | undefined) {
	if (url) openUrl(url).catch(handleError)
}

function goBack() {
	router.push(backUrl.value)
}
</script>

<template>
	<div class="flex flex-col gap-4 p-6">
		<div>
			<Button @click="goBack">
				<LeftArrowIcon />
				{{ backLabel }}
			</Button>
		</div>

		<p v-if="modId === null" class="m-0 text-secondary">{{ formatMessage(messages.notFound) }}</p>
		<p v-else-if="projectQuery.isError.value" class="m-0 text-secondary">
			{{ errorMessage(projectQuery.error.value) }}
		</p>
		<p v-else-if="projectQuery.isPending.value" class="m-0 text-secondary">…</p>

		<template v-else-if="project">
			<div class="flex flex-col gap-4 rounded-2xl bg-surface-3 p-4 sm:flex-row">
				<Avatar :src="project.icon_url ?? undefined" size="96px" no-shadow />
				<div class="flex min-w-0 grow flex-col gap-2">
					<div class="flex flex-wrap items-center gap-2">
						<h1 class="m-0 text-2xl font-bold text-contrast">{{ project.title }}</h1>
						<ContentSourceBadge source="curseforge" />
					</div>
					<p class="m-0 text-secondary">{{ project.summary }}</p>
					<div class="flex flex-wrap items-center gap-x-4 gap-y-1 text-sm text-secondary">
						<span v-if="project.author">{{ project.author }}</span>
						<span>
							{{
								formatMessage(messages.downloads, { count: numberFormat.format(project.downloads) })
							}}
						</span>
						<span v-if="project.date_modified">
							{{
								formatMessage(messages.updated, { time: dayjs(project.date_modified).fromNow() })
							}}
						</span>
					</div>
					<div v-if="project.categories.length" class="flex flex-wrap gap-1.5">
						<span
							v-for="category in project.categories"
							:key="category.id"
							class="rounded-full bg-surface-5 px-2 py-1 text-xs font-semibold text-secondary"
						>
							{{ category.name }}
						</span>
					</div>
					<div class="mt-1 flex flex-wrap items-center gap-2">
						<Button
							v-if="project.allow_distribution"
							color="brand"
							:disabled="isInstalled || installingLatest"
							@click="installLatest"
						>
							<CheckIcon v-if="isInstalled" />
							<SpinnerIcon v-else-if="installingLatest" class="animate-spin" />
							<DownloadIcon v-else />
							{{
								isInstalled
									? formatMessage(messages.installed)
									: instance
										? formatMessage(messages.install)
										: formatMessage(messages.addToInstance)
							}}
						</Button>
						<Button v-else color="brand" @click="open(project.website_url)">
							<ExternalIcon />
							{{ formatMessage(messages.downloadOnCurseforge) }}
						</Button>
						<Button type="outlined" @click="open(project.website_url)">
							<ExternalIcon />
							{{ formatMessage(messages.viewOnCurseforge) }}
						</Button>
						<Button v-if="project.source_url" type="transparent" @click="open(project.source_url)">
							{{ formatMessage(messages.source) }}
						</Button>
						<Button v-if="project.issues_url" type="transparent" @click="open(project.issues_url)">
							{{ formatMessage(messages.issues) }}
						</Button>
						<Button v-if="project.wiki_url" type="transparent" @click="open(project.wiki_url)">
							{{ formatMessage(messages.wiki) }}
						</Button>
					</div>
					<p v-if="!project.allow_distribution" class="m-0 text-sm text-orange">
						{{ formatMessage(messages.restricted) }}
					</p>
				</div>
			</div>

			<div class="flex gap-1 rounded-xl bg-surface-3 p-1" role="tablist">
				<button
					v-for="entry in [
						{ id: 'description', label: formatMessage(messages.description) },
						{ id: 'files', label: formatMessage(messages.files) },
						...(project.screenshots.length
							? [{ id: 'gallery', label: formatMessage(messages.gallery) }]
							: []),
					] as { id: 'description' | 'files' | 'gallery'; label: string }[]"
					:key="entry.id"
					type="button"
					role="tab"
					:aria-selected="tab === entry.id"
					class="cursor-pointer rounded-lg border-0 px-4 py-2 text-sm font-semibold transition-colors"
					:class="
						tab === entry.id
							? 'bg-surface-5 text-contrast'
							: 'bg-transparent text-secondary hover:text-contrast'
					"
					@click="tab = entry.id"
				>
					{{ entry.label }}
				</button>
			</div>

			<div v-if="tab === 'description'" class="rounded-2xl bg-surface-3 p-4">
				<p v-if="descriptionQuery.isPending.value" class="m-0 text-secondary">…</p>
				<p v-else-if="descriptionQuery.isError.value" class="m-0 text-secondary">
					{{ errorMessage(descriptionQuery.error.value) }}
				</p>
				<!-- eslint-disable-next-line vue/no-v-html -->
				<div v-else class="markdown-body" v-html="descriptionHtml" />
			</div>

			<div v-else-if="tab === 'files'" class="flex flex-col gap-3">
				<label
					v-if="instance"
					class="flex cursor-pointer items-center gap-2 text-sm text-secondary"
				>
					<input
						type="checkbox"
						:checked="!showAllFiles"
						@change="showAllFiles = !($event.target as HTMLInputElement).checked"
					/>
					{{ formatMessage(messages.onlyCompatible, { instance: instance.name }) }}
				</label>
				<p v-if="filesQuery.isPending.value" class="m-0 text-secondary">
					{{ formatMessage(messages.loadingFiles) }}
				</p>
				<p v-else-if="filesQuery.isError.value" class="m-0 text-secondary">
					{{ errorMessage(filesQuery.error.value) }}
				</p>
				<p v-else-if="files.length === 0" class="m-0 text-secondary">
					{{ formatMessage(messages.noFiles) }}
				</p>
				<div
					v-for="file in files"
					v-else
					:key="file.file_id"
					class="flex flex-col gap-2 rounded-xl bg-surface-3 p-3 sm:flex-row sm:items-center"
				>
					<div class="flex min-w-0 grow flex-col gap-1">
						<div class="flex flex-wrap items-center gap-2">
							<span class="truncate font-semibold text-contrast">{{ file.display_name }}</span>
							<span
								class="text-xs font-semibold uppercase"
								:class="releaseColors[file.release_type]"
							>
								{{ file.release_type }}
							</span>
						</div>
						<div class="flex flex-wrap gap-x-3 gap-y-1 text-xs text-secondary">
							<span>{{ file.game_versions.slice(0, 6).join(', ') }}</span>
							<span v-if="file.loaders.length">{{ file.loaders.join(', ') }}</span>
							<span>{{ formatSize(file.size) }}</span>
							<span>{{ numberFormat.format(file.downloads) }} ↓</span>
							<span>{{ dayjs(file.date).format('YYYY-MM-DD') }}</span>
						</div>
					</div>
					<Button
						v-if="fileState(file) === 'unavailable'"
						type="outlined"
						@click="open(project.website_url)"
					>
						<ExternalIcon />
						{{ formatMessage(messages.unavailable) }}
					</Button>
					<Button
						v-else
						:color="fileState(file) === 'incompatible' ? 'orange' : 'brand'"
						type="outlined"
						:disabled="installingFiles.has(file.file_id)"
						@click="installFile(file)"
					>
						<SpinnerIcon v-if="installingFiles.has(file.file_id)" class="animate-spin" />
						<DownloadIcon v-else />
						{{
							fileState(file) === 'incompatible'
								? formatMessage(messages.installAnyway)
								: isInstalled
									? formatMessage(messages.switchFile)
									: formatMessage(messages.install)
						}}
					</Button>
				</div>
			</div>

			<div v-else class="grid grid-cols-1 gap-3 sm:grid-cols-2">
				<a
					v-for="shot in project.screenshots"
					:key="shot.url"
					class="cursor-pointer overflow-hidden rounded-xl bg-surface-3"
					@click.prevent="open(shot.url)"
				>
					<img :src="shot.thumbnail_url ?? shot.url" :alt="shot.title ?? ''" class="w-full" />
					<span v-if="shot.title" class="block p-2 text-sm text-secondary">{{ shot.title }}</span>
				</a>
			</div>
		</template>

		<CurseforgeInstallModal ref="installModal" @installed="refreshInstalled" />
	</div>
</template>
