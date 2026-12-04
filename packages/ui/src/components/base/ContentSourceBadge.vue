<script setup lang="ts">
import { computed } from 'vue'

const props = defineProps<{
	source: 'modrinth' | 'curseforge'
}>()

const label = computed(() => (props.source === 'curseforge' ? 'CurseForge' : 'Modrinth'))
</script>

<template>
	<span
		class="inline-flex shrink-0 items-center gap-1.5 rounded-full border border-solid border-surface-5 bg-surface-4 px-2 py-1 text-xs font-semibold leading-none text-secondary"
		:title="label"
	>
		<span
			class="h-1.5 w-1.5 shrink-0 rounded-full"
			:class="source === 'curseforge' ? 'bg-[#f16436]' : 'bg-green'"
			aria-hidden="true"
		/>
		{{ label }}
	</span>
</template>
