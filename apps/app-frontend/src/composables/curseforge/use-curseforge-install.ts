import { defineMessages, injectNotificationManager, useVIntl } from '@modrinth/ui'

import {
	curseforge_install,
	type CurseforgeInstallReport,
	type CurseforgeProject,
} from '@/helpers/curseforge'

const messages = defineMessages({
	installed: {
		id: 'app.curseforge.install.success',
		defaultMessage: 'Installed {name}',
	},
	alsoInstalled: {
		id: 'app.curseforge.install.dependencies-installed',
		defaultMessage: 'Also installed: {names}.',
	},
	skipped: {
		id: 'app.curseforge.install.dependencies-skipped',
		defaultMessage: 'Not installed: {items}.',
	},
	possibleDuplicate: {
		id: 'app.curseforge.install.possible-duplicate',
		defaultMessage:
			'A mod with a similar name may already be in this instance. Two copies of a mod can stop the game from starting, so check the content list.',
	},
	failed: {
		id: 'app.curseforge.install.failed',
		defaultMessage: 'Could not install {name}',
	},
})

type InstallTarget = Pick<CurseforgeProject, 'mod_id' | 'title'>

export interface CurseforgeInstallOptions {
	fileId?: number | null
	/** Replace the copy that is already installed instead of refusing */
	replaceExisting?: boolean
	/** Install a file even though it is not made for the instance */
	allowIncompatible?: boolean
}

export function useCurseforgeInstall() {
	const { addNotification } = injectNotificationManager()
	const { formatMessage } = useVIntl()

	/** Installs the mod. Returns the report, or `null` after showing why it failed. */
	async function installMod(
		instanceId: string,
		project: InstallTarget,
		options: CurseforgeInstallOptions = {},
	): Promise<CurseforgeInstallReport | null> {
		try {
			const report = await curseforge_install(
				instanceId,
				project.mod_id,
				options.fileId ?? null,
				options.replaceExisting ?? false,
				options.allowIncompatible ?? false,
			)

			const details: string[] = []
			if (report.possible_duplicate) {
				details.push(formatMessage(messages.possibleDuplicate))
			}
			if (report.dependencies_installed.length > 0) {
				details.push(
					formatMessage(messages.alsoInstalled, {
						names: report.dependencies_installed.map((dep) => dep.name).join(', '),
					}),
				)
			}
			if (report.dependencies_skipped.length > 0) {
				details.push(
					formatMessage(messages.skipped, {
						items: report.dependencies_skipped
							.map((dep) => `${dep.name ?? `#${dep.mod_id}`} (${dep.reason})`)
							.join('; '),
					}),
				)
			}
			addNotification({
				type:
					report.dependencies_skipped.length > 0 || report.possible_duplicate
						? 'warning'
						: 'success',
				title: formatMessage(messages.installed, { name: report.name || project.title }),
				text: details.join(' '),
			})
			return report
		} catch (error) {
			addNotification({
				type: 'error',
				title: formatMessage(messages.failed, { name: project.title }),
				text: errorMessage(error),
			})
			return null
		}
	}

	return { installMod }
}

export function errorMessage(error: unknown): string {
	if (typeof error === 'string') return error
	if (error && typeof error === 'object') {
		const candidate = error as { message?: unknown; error?: unknown }
		if (typeof candidate.message === 'string') return candidate.message
		if (typeof candidate.error === 'string') return candidate.error
	}
	return String(error)
}
