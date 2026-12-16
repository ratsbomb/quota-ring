import {onMounted, onUnmounted, reactive} from 'vue'

export const providers = ['codex', 'claude'] as const
export type Service = typeof providers[number]
export const validColor = (value:string) => /^#[0-9a-f]{6}$/i.test(value)
const key = (service:Service) => 'quota-ring.color.' + service

export function useRingColors() {
  const colors = reactive({codex:'', claude:''})
  function read() {
    for (const service of providers) {
      const value = localStorage.getItem(key(service)) ?? ''
      colors[service] = validColor(value) ? value : ''
    }
  }
  function save(service:Service, value:string) {
    if (value && !validColor(value)) return
    if (value) localStorage.setItem(key(service), value)
    else localStorage.removeItem(key(service))
    colors[service] = value
  }
  onMounted(() => { window.addEventListener('storage', read); read() })
  onUnmounted(() => window.removeEventListener('storage', read))
  return {colors, save}
}
