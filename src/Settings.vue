<script lang="ts">
// Keep the download visible if the taskbar popup is dismissed and reopened.
const latest = ref("")
const update = ref<"idle"|"checking"|"current"|"available"|"error"|"installing"|"failed">("idle")
</script>

<script setup lang="ts">
import {computed, nextTick, onMounted, onUnmounted, reactive, ref} from 'vue'
import {invoke} from '@tauri-apps/api/core'
import {getVersion} from '@tauri-apps/api/app'
import {messages} from './messages'
import {providers, validColor, type Service} from './ringColors'

const choices = ['auto','windows','wsl'] as const
type Source = typeof choices[number]
const savingSource = ref(false)
const sourceError = ref(false)
async function changeSource(service:Service, source:Source) {
  if (savingSource.value || props.sources[service] === source) return
  savingSource.value = true
  try {
    await invoke('set_source', {service, source})
    sourceError.value = false
  } catch {
    sourceError.value = true
  } finally {
    savingSource.value = false
  }
}
const props = defineProps<{locale:'en'|'ko'; colors:Record<Service,string>; sources:Record<Service,Source>}>()
const emit = defineEmits<{back:[]; save:[service:Service, value:string]}>()
const t = messages[props.locale]
const draft = reactive({...props.colors})
const installed = ref('')
const startAtLogin = ref<boolean | null>(null)
const savingStartup = ref(false)
const startupError = ref(false)
let readId = 0
async function readStartup() {
  if (savingStartup.value) return
  const id = ++readId
  try {
    const enabled = await invoke<boolean>('start_at_login')
    if (id === readId) { startAtLogin.value = enabled; startupError.value = false }
  } catch {
    if (id === readId) { startAtLogin.value = null; startupError.value = true }
  }
}
async function changeStartup(event: Event) {
  const checkbox = event.target as HTMLInputElement
  const enabled = checkbox.checked
  ++readId
  savingStartup.value = true
  try {
    startAtLogin.value = await invoke<boolean>('set_start_at_login', {enabled})
    startupError.value = false
  } catch {
    savingStartup.value = false
    await readStartup()
    startupError.value = true
  } finally {
    checkbox.checked = startAtLogin.value === true
    savingStartup.value = false
  }
}
const palette = ['#258574','#e17b39','#4285dc','#a368d5','#d05475']
function select(service:Service, value:string) {
  draft[service] = value
  emit('save',service,value)
}
async function check() {
  update.value = 'checking'
  try {
    latest.value = await invoke<string|null>('check_update') ?? ''
    update.value = latest.value ? 'available' : 'current'
  } catch { update.value = 'error' }
  await reveal()
}
const status = ref<HTMLElement>()
async function reveal() {
  await nextTick()
  status.value?.scrollIntoView({block:'nearest'})
}
const busy = computed(() => update.value==='checking' || update.value==='installing')
const message = computed(() => ({
  idle:'', checking:'', current:t.current, available:t.available+' '+latest.value,
  error:t.updateError, installing:t.installing, failed:t.installError
})[update.value])
async function install() {
  if (busy.value) return
  update.value = 'installing'
  try {
    await invoke('install_update',{tag:latest.value})
  } catch {
    update.value = 'failed'
    await reveal()
  }
}
onMounted(async () => {
  window.addEventListener('focus', readStartup)
  void readStartup()
  installed.value = await getVersion()
})
onUnmounted(() => window.removeEventListener('focus', readStartup))
</script>

<template>
  <main class="settings">
    <header><strong>{{t.settings}}</strong><button @click="emit('back')">{{t.back}}</button></header>
    <label class="startup"><input type="checkbox" :checked="startAtLogin===true" :disabled="startAtLogin===null || savingStartup" @change="changeStartup"> {{t.startAtLogin}}</label>
    <p v-if="startupError" role="alert">{{t.startupError}}</p>
    <h2>{{t.source}}</h2>
    <div v-for="id in providers" :key="'source-'+id" class="source" role="group" :aria-label="id">
      <strong>{{id==='codex'?'Codex':'Claude'}}</strong>
      <button v-for="choice in choices" :key="choice" :aria-pressed="sources[id]===choice"
        :disabled="savingSource" @click="changeSource(id,choice)">{{choice==='auto'?t.auto:choice==='wsl'?'WSL':'Windows'}}</button>
    </div>
    <small>{{t.autoHint}}</small>
    <p v-if="sourceError" role="alert">{{t.sourceError}}</p>
    <h2>{{t.colors}}</h2>
    <form v-for="id in providers" :key="id" @submit.prevent="select(id,draft[id])">
      <label :for="id">{{id === 'codex' ? 'Codex' : 'Claude'}}</label>
      <div class="controls">
        <button v-for="color in palette" :key="color" type="button" class="swatch" :style="{background:color}" :aria-label="id+' '+color" :aria-pressed="colors[id].toLowerCase()===color" @click="select(id,color)"></button>
        <button type="button" @click="select(id,'')">{{t.defaultColor}}</button>
      </div>
      <div class="controls"><input :id="id" v-model.trim="draft[id]" placeholder="#RRGGBB" pattern="#[0-9a-fA-F]{6}" maxlength="7" required><button :disabled="!validColor(draft[id])">{{t.apply}}</button></div>
    </form>
    <h2>{{t.updates}} <small>v{{installed}}</small></h2>
    <div ref="status">
      <button :disabled="busy" @click="check">{{update==='checking'?t.checking:t.checkUpdate}}</button>
      <button v-if="update==='available'||update==='failed'" class="install" @click="install">{{t.install}}</button>
      <p role="status" aria-live="polite">{{message}}</p>
      <button v-if="update==='available'||update==='failed'||update==='error'" @click="invoke('open_release')">{{t.viewRelease}}</button>
    </div>
  </main>
</template>

<style scoped>
.settings button,.settings input{font:inherit;font-size:12px;color:var(--fg);background:var(--panel);border:1px solid var(--line);border-radius:4px;padding:3px 7px}
.settings .install{margin-left:6px;background:#16695d;color:white;border-color:#16695d;font-weight:600}
.source{display:grid;grid-template-columns:1fr 56px 82px 56px;align-items:center;gap:4px;margin:6px 0;font-size:13px}
.source button[aria-pressed=true]{background:#16695d;color:white;border-color:#16695d;font-weight:600}
.settings form{margin:8px 0 12px}
.settings label{font-weight:600;font-size:13px}
.startup{display:flex;align-items:center;gap:6px;margin-top:12px}
.controls{display:flex;align-items:center;gap:5px;margin-top:4px}
.controls .swatch{height:21px;width:21px;padding:0;border-radius:50%}
.swatch[aria-pressed=true]{outline:2px solid var(--fg);outline-offset:1px}
.controls input{width:90px}.settings button:disabled{opacity:.5}.settings p:empty{display:none}
</style>
