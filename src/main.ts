import {createApp} from 'vue'
import {invoke} from '@tauri-apps/api/core'
import App from './App.vue'

async function mount() {
  const locale = await invoke<'ko' | 'en'>('display_language')
  document.documentElement.lang = locale
  createApp(App, {locale}).mount('#app')
}
void mount()
