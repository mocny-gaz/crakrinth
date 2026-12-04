<script setup lang="ts">
import { defineMessages, useVIntl } from '@modrinth/ui'

import type { ContentPlatform } from '@/helpers/curseforge'

const props = defineProps<{
	modelValue: ContentPlatform
	/** Set when CurseForge is selected but no API key is available */
	needsKey?: boolean
	/** Explains a limit of the current source, shown under the switch */
	notice?: string | null
	/** A problem with the current source. Comes with a link to its settings. */
	error?: string | null
}>()

const emit = defineEmits<{
	'update:modelValue': [value: ContentPlatform]
	'open-settings': []
}>()

const { formatMessage } = useVIntl()

const messages = defineMessages({
	label: {
		id: 'app.browse.source.label',
		defaultMessage: 'Source',
	},
	needsKey: {
		id: 'app.browse.source.needs-key',
		defaultMessage: 'CurseForge needs an API key before it can be searched.',
	},
	addKey: {
		id: 'app.browse.source.add-key',
		defaultMessage: 'Add API key',
	},
	openSettings: {
		id: 'app.browse.source.open-settings',
		defaultMessage: 'CurseForge settings',
	},
})

const sources: { id: ContentPlatform; label: string; dot: string }[] = [
	{ id: 'modrinth', label: 'Modrinth', dot: 'bg-green' },
	{ id: 'curseforge', label: 'CurseForge', dot: 'bg-[#f16436]' },
]

function select(source: ContentPlatform) {
	if (source !== props.modelValue) {
		emit('update:modelValue', source)
	}
}
</script>

<template>
	<div
		class="flex flex-col gap-2 border-0 border-b-[1px] border-solid border-[--brand-gradient-border] p-4"
	>
		<div class="text-base font-semibold text-contrast">{{ formatMessage(messages.label) }}</div>
		<div
			class="grid grid-cols-2 gap-1 rounded-xl bg-surface-4 p-1"
			role="radiogroup"
			:aria-label="formatMessage(messages.label)"
		>
			<button
				v-for="source in sources"
				:key="source.id"
				type="button"
				role="radio"
				:aria-checked="modelValue === source.id"
				class="flex cursor-pointer items-center justify-center gap-2 rounded-lg border-0 px-2 py-2 text-sm font-semibold transition-colors"
				:class="
					modelValue === source.id
						? 'bg-surface-2 text-contrast shadow-sm'
						: 'bg-transparent text-secondary hover:text-contrast'
				"
				@click="select(source.id)"
			>
				<span class="h-2 w-2 shrink-0 rounded-full" :class="source.dot" aria-hidden="true" />
				{{ source.label }}
			</button>
		</div>
		<div v-if="needsKey || error" class="flex flex-col items-start gap-2 text-sm text-secondary">
			<span>{{ needsKey ? formatMessage(messages.needsKey) : error }}</span>
			<button
				type="button"
				class="cursor-pointer border-0 bg-transparent p-0 font-semibold text-brand hover:underline"
				@click="emit('open-settings')"
			>
				{{ needsKey ? formatMessage(messages.addKey) : formatMessage(messages.openSettings) }}
			</button>
		</div>
		<p v-else-if="notice" class="m-0 text-sm text-secondary">{{ notice }}</p>
	</div>
</template>
