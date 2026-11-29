<script setup lang="ts">
import { defineMessages, useVIntl } from '@modrinth/ui'
import { getVersion } from '@tauri-apps/api/app'
import { openUrl } from '@tauri-apps/plugin-opener'
import { ref } from 'vue'

const { formatMessage } = useVIntl()

const messages = defineMessages({
	title: {
		id: 'app.about.title',
		defaultMessage: 'About Crakrinth',
	},
	fork: {
		id: 'app.about.fork',
		defaultMessage:
			'Crakrinth is a fork of Modrinth App 0.17.10. It is not made, reviewed or supported by Modrinth or Rinth, Inc. Please do not ask Modrinth for help with Crakrinth.',
	},
	separateTitle: {
		id: 'app.about.separate.title',
		defaultMessage: 'Not the same app',
	},
	separate: {
		id: 'app.about.separate',
		defaultMessage:
			'Crakrinth has its own name, icon and data folder, so it can be installed next to Modrinth App. Mods, modpacks and other projects still come from Modrinth, so browsing and downloading work as you know them.',
	},
	changesTitle: {
		id: 'app.about.changes.title',
		defaultMessage: 'What it changes',
	},
	noAds: {
		id: 'app.about.changes.no-ads',
		defaultMessage: 'No ads, no analytics, no news feed and no Modrinth Hosting.',
	},
	signIn: {
		id: 'app.about.changes.sign-in',
		defaultMessage: 'Signing in with a Modrinth account is optional and off until you turn it on.',
	},
	offline: {
		id: 'app.about.changes.offline',
		defaultMessage: 'Offline accounts, so you can play without signing in anywhere.',
	},
	updates: {
		id: 'app.about.changes.updates',
		defaultMessage: 'Automatic updates are optional, and you can install any version of Crakrinth.',
	},
	importing: {
		id: 'app.about.changes.import',
		defaultMessage: 'Import instances, accounts and settings from Modrinth App.',
	},
	java: {
		id: 'app.about.changes.java',
		defaultMessage: 'Optimised Java reuses the Java that Modrinth App already downloaded.',
	},
	licenseTitle: {
		id: 'app.about.license.title',
		defaultMessage: 'License and source',
	},
	license: {
		id: 'app.about.license',
		defaultMessage:
			'Crakrinth is free software under the GNU General Public License, version 3 only. The source code is on GitHub.',
	},
	source: {
		id: 'app.about.source',
		defaultMessage: 'Open the source code',
	},
	thanks: {
		id: 'app.about.thanks',
		defaultMessage:
			'Thank you to the Modrinth developers for creating such a wonderful app. Crakrinth exists because of your work.',
	},
})

const version = ref('')
getVersion().then((value) => (version.value = value))
</script>

<template>
	<div class="flex flex-col gap-6">
		<section>
			<h2 class="m-0 text-xl font-semibold text-contrast">
				{{ formatMessage(messages.title) }}
				<span class="ml-2 text-base font-normal text-secondary">{{ version }}</span>
			</h2>
			<p class="m-0 mt-2">{{ formatMessage(messages.fork) }}</p>
		</section>
		<section>
			<h3 class="m-0 text-lg font-semibold text-contrast">
				{{ formatMessage(messages.separateTitle) }}
			</h3>
			<p class="m-0 mt-2">{{ formatMessage(messages.separate) }}</p>
		</section>
		<section>
			<h3 class="m-0 text-lg font-semibold text-contrast">
				{{ formatMessage(messages.changesTitle) }}
			</h3>
			<ul class="m-0 mt-2 flex flex-col gap-1 pl-5">
				<li>{{ formatMessage(messages.noAds) }}</li>
				<li>{{ formatMessage(messages.signIn) }}</li>
				<li>{{ formatMessage(messages.offline) }}</li>
				<li>{{ formatMessage(messages.updates) }}</li>
				<li>{{ formatMessage(messages.importing) }}</li>
				<li>{{ formatMessage(messages.java) }}</li>
			</ul>
		</section>
		<section>
			<h3 class="m-0 text-lg font-semibold text-contrast">
				{{ formatMessage(messages.licenseTitle) }}
			</h3>
			<p class="m-0 mt-2">{{ formatMessage(messages.license) }}</p>
			<button
				type="button"
				class="mt-2 cursor-pointer appearance-none border-0 bg-transparent p-0 font-semibold text-brand underline"
				@click="openUrl('https://github.com/mocny-gaz/crakrinth')"
			>
				{{ formatMessage(messages.source) }}
			</button>
		</section>
		<p class="m-0 border-0 border-t border-solid border-surface-4 pt-4 font-semibold text-contrast">
			{{ formatMessage(messages.thanks) }}
		</p>
	</div>
</template>
