<script setup lang="ts">
import { ExternalIcon } from '@modrinth/assets'
import {
	Button,
	defineMessages,
	injectNotificationManager,
	StyledInput,
	useVIntl,
} from '@modrinth/ui'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { openUrl } from '@tauri-apps/plugin-opener'
import { computed, ref } from 'vue'

import { errorMessage } from '@/composables/curseforge/use-curseforge-install'
import { curseforge_key_status, curseforge_set_api_key } from '@/helpers/curseforge'

const { handleError, addNotification } = injectNotificationManager()
const { formatMessage } = useVIntl()
const queryClient = useQueryClient()

const messages = defineMessages({
	title: {
		id: 'app.settings.curseforge.title',
		defaultMessage: 'CurseForge API key',
	},
	description: {
		id: 'app.settings.curseforge.description',
		defaultMessage:
			'CurseForge only lets apps search and download mods with an API key. The key stays on this computer and is only sent to CurseForge.',
	},
	getKey: {
		id: 'app.settings.curseforge.get-key',
		defaultMessage: 'Get a free key',
	},
	placeholder: {
		id: 'app.settings.curseforge.placeholder',
		defaultMessage: 'Paste your API key',
	},
	save: {
		id: 'app.settings.curseforge.save',
		defaultMessage: 'Save key',
	},
	remove: {
		id: 'app.settings.curseforge.remove',
		defaultMessage: 'Remove saved key',
	},
	statusUser: {
		id: 'app.settings.curseforge.status.user',
		defaultMessage: 'Using the key you saved.',
	},
	statusBuild: {
		id: 'app.settings.curseforge.status.build',
		defaultMessage: 'Using the key that came with this version of the app.',
	},
	statusNone: {
		id: 'app.settings.curseforge.status.none',
		defaultMessage: 'No key yet. CurseForge stays unavailable until you add one.',
	},
	saved: {
		id: 'app.settings.curseforge.saved',
		defaultMessage: 'CurseForge key saved',
	},
	removed: {
		id: 'app.settings.curseforge.removed',
		defaultMessage: 'CurseForge key removed',
	},
	saveFailed: {
		id: 'app.settings.curseforge.save-failed',
		defaultMessage: 'Could not save the key',
	},
})

const statusQuery = useQuery({
	queryKey: ['curseforge', 'key-status'],
	queryFn: curseforge_key_status,
	staleTime: 60_000,
})
const status = computed(() => statusQuery.data.value ?? null)

const key = ref('')
const saving = ref(false)

const statusText = computed(() => {
	switch (status.value?.source) {
		case 'user':
			return formatMessage(messages.statusUser)
		case 'build':
			return formatMessage(messages.statusBuild)
		default:
			return formatMessage(messages.statusNone)
	}
})

async function applyKey(value: string | null, successMessage: string) {
	saving.value = true
	try {
		const next = await curseforge_set_api_key(value)
		queryClient.setQueryData(['curseforge', 'key-status'], next)
		// Results and categories depend on the key
		await queryClient.invalidateQueries({ queryKey: ['curseforge', 'categories'] })
		queryClient.removeQueries({ queryKey: ['curseforge', 'search'] })
		key.value = ''
		addNotification({ type: 'success', title: successMessage })
	} catch (error) {
		addNotification({
			type: 'error',
			title: formatMessage(messages.saveFailed),
			text: errorMessage(error),
		})
	} finally {
		saving.value = false
	}
}

function openConsole() {
	openUrl('https://console.curseforge.com/').catch(handleError)
}
</script>

<template>
	<div class="flex flex-col gap-3">
		<h2 class="m-0 text-lg font-semibold text-contrast">{{ formatMessage(messages.title) }}</h2>
		<p class="m-0 leading-tight text-secondary">{{ formatMessage(messages.description) }}</p>
		<p class="m-0 text-sm font-semibold text-contrast">{{ statusText }}</p>

		<StyledInput
			v-model="key"
			type="password"
			autocomplete="off"
			wrapper-class="w-full"
			:placeholder="formatMessage(messages.placeholder)"
			@keydown.enter="key.trim() && applyKey(key, formatMessage(messages.saved))"
		/>

		<div class="flex flex-wrap items-center gap-2">
			<Button
				color="brand"
				:disabled="saving || !key.trim()"
				@click="applyKey(key, formatMessage(messages.saved))"
			>
				{{ formatMessage(messages.save) }}
			</Button>
			<Button
				v-if="status?.source === 'user'"
				type="outlined"
				:disabled="saving"
				@click="applyKey(null, formatMessage(messages.removed))"
			>
				{{ formatMessage(messages.remove) }}
			</Button>
			<Button type="transparent" @click="openConsole">
				<ExternalIcon />
				{{ formatMessage(messages.getKey) }}
			</Button>
		</div>
	</div>
</template>
