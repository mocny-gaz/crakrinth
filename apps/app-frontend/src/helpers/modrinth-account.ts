import { ref } from 'vue'

const STORAGE_KEY = 'crakrinth.modrinth_sign_in'

export const modrinthSignInEnabled = ref(localStorage.getItem(STORAGE_KEY) === '1')

export function setModrinthSignInEnabled(enabled: boolean) {
	modrinthSignInEnabled.value = enabled
	localStorage.setItem(STORAGE_KEY, enabled ? '1' : '0')
}
