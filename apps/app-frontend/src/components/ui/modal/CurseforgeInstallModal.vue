<script setup lang="ts">
import { CheckIcon, PlusIcon, SpinnerIcon } from '@modrinth/assets'
import {
	Avatar,
	Button,
	ContentSourceBadge,
	defineMessages,
	NewModal,
	useVIntl,
} from '@modrinth/ui'
import { convertFileSrc } from '@tauri-apps/api/core'
import { computed, ref } from 'vue'

import { useCurseforgeInstall } from '@/composables/curseforge/use-curseforge-install'
import {
	curseforge_installed_mod_ids,
	type CurseforgeCompatibility,
	curseforgeCompatibility,
	type CurseforgeInstanceLike,
	type CurseforgeProject,
} from '@/helpers/curseforge'
import { list as listInstances } from '@/helpers/instance'

const { formatMessage } = useVIntl()
const { installMod } = useCurseforgeInstall()

const emit = defineEmits<{
	installed: [modId: number, instanceId: string]
}>()

const messages = defineMessages({
	header: {
		id: 'app.curseforge.install-modal.header',
		defaultMessage: 'Add {name} to an instance',
	},
	noInstances: {
		id: 'app.curseforge.install-modal.no-instances',
		defaultMessage: 'You have no instances yet. Create one first.',
	},
	loading: {
		id: 'app.curseforge.install-modal.loading',
		defaultMessage: 'Loading instances',
	},
	install: {
		id: 'app.curseforge.install-modal.install',
		defaultMessage: 'Install',
	},
	switchFile: {
		id: 'app.curseforge.install-modal.switch',
		defaultMessage: 'Switch',
	},
	installed: {
		id: 'app.curseforge.install-modal.installed',
		defaultMessage: 'Installed',
	},
	noLoader: {
		id: 'app.curseforge.install-modal.no-loader',
		defaultMessage: 'Needs a mod loader',
	},
	loaderMismatch: {
		id: 'app.curseforge.install-modal.loader-mismatch',
		defaultMessage: 'Not available for this loader',
	},
	versionMismatch: {
		id: 'app.curseforge.install-modal.version-mismatch',
		defaultMessage: 'Not available for this Minecraft version',
	},
	fileHint: {
		id: 'app.curseforge.install-modal.file-hint',
		defaultMessage: 'Installing {file}',
	},
})

type PickerInstance = CurseforgeInstanceLike & {
	compatibility: CurseforgeCompatibility
	installed: boolean
}

const modal = ref<InstanceType<typeof NewModal> | null>(null)
const project = ref<CurseforgeProject | null>(null)
const fileId = ref<number | null>(null)
const fileLabel = ref<string | null>(null)
const instances = ref<PickerInstance[]>([])
const loading = ref(false)
const installing = ref<Set<string>>(new Set())

const sortedInstances = computed(() =>
	[...instances.value].sort((a, b) => {
		const aOk = a.compatibility === 'ok' ? 0 : 1
		const bOk = b.compatibility === 'ok' ? 0 : 1
		return aOk - bOk || a.name.localeCompare(b.name)
	}),
)

function incompatibleReason(compatibility: CurseforgeCompatibility): string | null {
	switch (compatibility) {
		case 'no-loader':
			return formatMessage(messages.noLoader)
		case 'loader':
			return formatMessage(messages.loaderMismatch)
		case 'version':
			return formatMessage(messages.versionMismatch)
		default:
			return null
	}
}

async function show(
	target: CurseforgeProject,
	options: { fileId?: number; fileLabel?: string } = {},
) {
	project.value = target
	fileId.value = options.fileId ?? null
	fileLabel.value = options.fileLabel ?? null
	instances.value = []
	installing.value = new Set()
	loading.value = true
	modal.value?.show()

	try {
		const all = ((await listInstances()) ?? []) as CurseforgeInstanceLike[]
		const picked = await Promise.all(
			all.map(async (instance) => {
				const installedIds = await curseforge_installed_mod_ids(instance.id).catch(() => [])
				return {
					...instance,
					compatibility: curseforgeCompatibility(target, instance),
					installed: installedIds.includes(target.mod_id),
				}
			}),
		)
		// A newer request may have replaced this one while the instances loaded
		if (project.value === target) {
			instances.value = picked
		}
	} finally {
		loading.value = false
	}
}

async function install(instance: PickerInstance) {
	const target = project.value
	if (!target || installing.value.has(instance.id)) return
	installing.value = new Set([...installing.value, instance.id])
	try {
		const report = await installMod(instance.id, target, {
			fileId: fileId.value,
			// Picking a file for an instance that has the mod swaps the file
			replaceExisting: instance.installed,
			// The user chose this exact file, which may be for another version
			allowIncompatible: fileId.value !== null,
		})
		if (report) {
			instance.installed = true
			emit('installed', target.mod_id, instance.id)
		}
	} finally {
		const rest = new Set(installing.value)
		rest.delete(instance.id)
		installing.value = rest
	}
}

defineExpose({ show, hide: () => modal.value?.hide() })
</script>

<template>
	<NewModal
		ref="modal"
		:header="formatMessage(messages.header, { name: project?.title ?? '' })"
		max-width="520px"
	>
		<div class="flex flex-col gap-3">
			<div class="flex items-center gap-2 text-sm text-secondary">
				<ContentSourceBadge source="curseforge" />
				<span v-if="fileLabel" class="truncate">
					{{ formatMessage(messages.fileHint, { file: fileLabel }) }}
				</span>
			</div>

			<p v-if="loading" class="m-0 text-secondary">{{ formatMessage(messages.loading) }}</p>
			<p v-else-if="sortedInstances.length === 0" class="m-0 text-secondary">
				{{ formatMessage(messages.noInstances) }}
			</p>

			<div v-else class="flex max-h-[50vh] flex-col gap-2 overflow-y-auto">
				<div
					v-for="instance in sortedInstances"
					:key="instance.id"
					class="flex items-center gap-3 rounded-xl bg-surface-4 p-3"
					:class="{ 'opacity-60': instance.compatibility !== 'ok' && fileId === null }"
				>
					<Avatar
						:src="instance.icon_path ? convertFileSrc(instance.icon_path) : undefined"
						size="40px"
						no-shadow
					/>
					<div class="flex min-w-0 grow flex-col">
						<span class="truncate font-semibold text-contrast">{{ instance.name }}</span>
						<span class="truncate text-sm text-secondary">
							<template v-if="incompatibleReason(instance.compatibility) && fileId === null">
								{{ incompatibleReason(instance.compatibility) }}
							</template>
							<template v-else> {{ instance.loader }} {{ instance.game_version }} </template>
						</span>
					</div>
					<Button
						v-if="instance.installed && fileId === null"
						disabled
						type="outlined"
						color="brand"
					>
						<CheckIcon />
						{{ formatMessage(messages.installed) }}
					</Button>
					<Button
						v-else
						color="brand"
						type="outlined"
						:disabled="
							installing.has(instance.id) || (instance.compatibility !== 'ok' && fileId === null)
						"
						@click="install(instance)"
					>
						<SpinnerIcon v-if="installing.has(instance.id)" class="animate-spin" />
						<PlusIcon v-else />
						{{
							instance.installed
								? formatMessage(messages.switchFile)
								: formatMessage(messages.install)
						}}
					</Button>
				</div>
			</div>
		</div>
	</NewModal>
</template>
