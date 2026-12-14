import { invoke } from '@tauri-apps/api/core'

type WebviewRequest = {
	name: string
	initiator: string
	wire: number
	decoded: number
	ms: number
}

export async function startNetLog() {
	if (!(await invoke<boolean>('net_log_enabled'))) return

	const pending: WebviewRequest[] = []
	new PerformanceObserver((list) => {
		for (const entry of list.getEntries() as PerformanceResourceTiming[]) {
			pending.push({
				name: entry.name,
				initiator: entry.initiatorType,
				wire: entry.transferSize,
				decoded: entry.decodedBodySize,
				ms: Math.round(entry.duration),
			})
		}
	}).observe({ type: 'resource', buffered: true })

	setInterval(() => {
		if (pending.length) {
			invoke('net_log_webview', { entries: pending.splice(0) }).catch(() => {})
		}
	}, 5000)
}
