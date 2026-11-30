import { ref } from 'vue'

const STORAGE_KEY = 'crakrinth.accent_color'

export const DEFAULT_ACCENT_COLOR = '#22d3ee'

export const accentColor = ref(localStorage.getItem(STORAGE_KEY) ?? DEFAULT_ACCENT_COLOR)

export function applyAccentColor() {
	const hex = accentColor.value
	const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16))
	const style = document.documentElement.style
	style.setProperty('--color-brand', hex)
	style.setProperty('--color-brand-highlight', `rgba(${r}, ${g}, ${b}, 0.25)`)
	style.setProperty('--color-brand-shadow', `rgba(${r}, ${g}, ${b}, 0.7)`)
	style.setProperty(
		'--color-accent-contrast',
		0.299 * r + 0.587 * g + 0.114 * b > 150 ? '#000' : '#fff',
	)
}

export function setAccentColor(hex: string) {
	accentColor.value = hex
	localStorage.setItem(STORAGE_KEY, hex)
	applyAccentColor()
}
