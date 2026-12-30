<script setup lang="ts">
import { DownloadIcon, UploadIcon } from '@modrinth/assets'
import { Button, defineMessages, injectNotificationManager, useVIntl } from '@modrinth/ui'
import { open, save } from '@tauri-apps/plugin-dialog'
import { computed, ref } from 'vue'

import { accentColor, setAccentColor } from '@/helpers/accent-color.ts'
import { modrinthSignInEnabled, setModrinthSignInEnabled } from '@/helpers/modrinth-account.ts'
import {
	export_shared_settings,
	import_shared_settings,
	preview_shared_settings,
	type SharedSettingsGroup,
	type SharedSettingsPreview,
} from '@/helpers/settings.ts'

function errorMessage(error: unknown): string {
	if (typeof error === 'string') return error
	if (error && typeof error === 'object') {
		const candidate = error as { message?: unknown; error?: unknown }
		if (typeof candidate.message === 'string') return candidate.message
		if (typeof candidate.error === 'string') return candidate.error
	}
	return String(error)
}

const { formatMessage } = useVIntl()
const { addNotification } = injectNotificationManager()

const messages = defineMessages({
	exportTitle: {
		id: 'app.share-settings.export.title',
		defaultMessage: 'Export settings',
	},
	exportDescription: {
		id: 'app.share-settings.export.description',
		defaultMessage:
			'Saves your preferences to a file you can share or keep as a backup. Accounts, keys, folders, launch hooks and environment variables are never included.',
	},
	exportButton: {
		id: 'app.share-settings.export.button',
		defaultMessage: 'Export to a file',
	},
	exported: {
		id: 'app.share-settings.export.done',
		defaultMessage: 'Settings exported',
	},
	exportFailed: {
		id: 'app.share-settings.export.failed',
		defaultMessage: 'Could not export the settings',
	},
	importTitle: {
		id: 'app.share-settings.import.title',
		defaultMessage: 'Import settings',
	},
	importDescription: {
		id: 'app.share-settings.import.description',
		defaultMessage:
			'Reads a settings file from Crakrinth. You choose which parts to apply before anything changes.',
	},
	chooseFile: {
		id: 'app.share-settings.import.choose',
		defaultMessage: 'Choose a settings file',
	},
	fileInfo: {
		id: 'app.share-settings.import.file-info',
		defaultMessage: 'Made with version {version}',
	},
	empty: {
		id: 'app.share-settings.import.empty',
		defaultMessage: 'This file does not hold any settings that can be applied.',
	},
	apply: {
		id: 'app.share-settings.import.apply',
		defaultMessage: 'Apply selected',
	},
	applying: {
		id: 'app.share-settings.import.applying',
		defaultMessage: 'Applying...',
	},
	applied: {
		id: 'app.share-settings.import.done',
		defaultMessage: 'Settings applied',
	},
	appliedText: {
		id: 'app.share-settings.import.done-text',
		defaultMessage: 'The app reloads to use them.',
	},
	importFailed: {
		id: 'app.share-settings.import.failed',
		defaultMessage: 'Could not read the settings file',
	},
	applyFailed: {
		id: 'app.share-settings.import.apply-failed',
		defaultMessage: 'Could not apply the settings',
	},
	filterName: {
		id: 'app.share-settings.filter',
		defaultMessage: 'Crakrinth settings',
	},
	appearance: {
		id: 'app.share-settings.group.appearance',
		defaultMessage: 'Appearance: theme, language, accent color',
	},
	behavior: {
		id: 'app.share-settings.group.behavior',
		defaultMessage: 'Behavior: start page, sidebar, window, Discord status, updates',
	},
	game: {
		id: 'app.share-settings.group.game',
		defaultMessage: 'Game: memory, launch arguments, resolution',
	},
	performance: {
		id: 'app.share-settings.group.performance',
		defaultMessage: 'Performance: concurrent downloads and writes',
	},
	features: {
		id: 'app.share-settings.group.features',
		defaultMessage: 'Features: experimental options, developer mode, Modrinth sign in',
	},
})

const groupMessages = {
	appearance: messages.appearance,
	behavior: messages.behavior,
	game: messages.game,
	performance: messages.performance,
	features: messages.features,
}

const filters = computed(() => [{ name: formatMessage(messages.filterName), extensions: ['json'] }])

const exporting = ref(false)
const applying = ref(false)
const filePath = ref<string | null>(null)
const preview = ref<SharedSettingsPreview | null>(null)
const selected = ref<Set<SharedSettingsGroup>>(new Set())

async function exportSettings() {
	if (exporting.value) return
	exporting.value = true
	try {
		const path = await save({
			defaultPath: 'crakrinth-settings.json',
			filters: filters.value,
		})
		if (!path) return
		await export_shared_settings(path, {
			accent_color: accentColor.value,
			modrinth_account_enabled: modrinthSignInEnabled.value,
		})
		addNotification({ type: 'success', title: formatMessage(messages.exported) })
	} catch (error) {
		addNotification({
			type: 'error',
			title: formatMessage(messages.exportFailed),
			text: errorMessage(error),
		})
	} finally {
		exporting.value = false
	}
}

async function chooseFile() {
	try {
		const path = await open({ multiple: false, directory: false, filters: filters.value })
		if (!path || Array.isArray(path)) return
		const found = await preview_shared_settings(path)
		filePath.value = path
		preview.value = found
		selected.value = new Set(found.groups)
	} catch (error) {
		filePath.value = null
		preview.value = null
		addNotification({
			type: 'error',
			title: formatMessage(messages.importFailed),
			text: errorMessage(error),
		})
	}
}

function toggleGroup(group: SharedSettingsGroup, enabled: boolean) {
	const next = new Set(selected.value)
	if (enabled) next.add(group)
	else next.delete(group)
	selected.value = next
}

async function applySelected() {
	if (!filePath.value || selected.value.size === 0 || applying.value) return
	applying.value = true
	try {
		const outcome = await import_shared_settings(filePath.value, [...selected.value])
		if (outcome.ui.accent_color) setAccentColor(outcome.ui.accent_color)
		if (outcome.ui.modrinth_account_enabled !== null) {
			setModrinthSignInEnabled(outcome.ui.modrinth_account_enabled)
		}
		addNotification({
			type: 'success',
			title: formatMessage(messages.applied),
			text: formatMessage(messages.appliedText),
		})
		setTimeout(() => window.location.reload(), 1200)
	} catch (error) {
		addNotification({
			type: 'error',
			title: formatMessage(messages.applyFailed),
			text: errorMessage(error),
		})
		applying.value = false
	}
}
</script>

<template>
	<div class="flex flex-col gap-6">
		<section class="flex flex-col gap-3">
			<h2 class="m-0 text-lg font-semibold text-contrast">
				{{ formatMessage(messages.exportTitle) }}
			</h2>
			<p class="m-0 leading-tight text-secondary">
				{{ formatMessage(messages.exportDescription) }}
			</p>
			<div>
				<Button color="brand" :disabled="exporting" @click="exportSettings">
					<UploadIcon />
					{{ formatMessage(messages.exportButton) }}
				</Button>
			</div>
		</section>

		<section class="flex flex-col gap-3">
			<h2 class="m-0 text-lg font-semibold text-contrast">
				{{ formatMessage(messages.importTitle) }}
			</h2>
			<p class="m-0 leading-tight text-secondary">
				{{ formatMessage(messages.importDescription) }}
			</p>
			<div>
				<Button :disabled="applying" @click="chooseFile">
					<DownloadIcon />
					{{ formatMessage(messages.chooseFile) }}
				</Button>
			</div>

			<div v-if="preview" class="flex flex-col gap-3 rounded-xl bg-surface-4 p-4">
				<p v-if="preview.app_version" class="m-0 text-sm text-secondary">
					{{ formatMessage(messages.fileInfo, { version: preview.app_version }) }}
				</p>
				<p v-if="preview.groups.length === 0" class="m-0 text-secondary">
					{{ formatMessage(messages.empty) }}
				</p>
				<label
					v-for="group in preview.groups"
					:key="group"
					class="flex cursor-pointer items-center gap-3 text-contrast"
				>
					<input
						type="checkbox"
						:checked="selected.has(group)"
						:disabled="applying"
						@change="toggleGroup(group, ($event.target as HTMLInputElement).checked)"
					/>
					{{ formatMessage(groupMessages[group]) }}
				</label>
				<ul v-if="preview.notes.length" class="m-0 flex flex-col gap-1 pl-4 text-sm text-orange">
					<li v-for="note in preview.notes" :key="note">{{ note }}</li>
				</ul>
				<div>
					<Button color="brand" :disabled="applying || selected.size === 0" @click="applySelected">
						{{ applying ? formatMessage(messages.applying) : formatMessage(messages.apply) }}
					</Button>
				</div>
			</div>
		</section>
	</div>
</template>
