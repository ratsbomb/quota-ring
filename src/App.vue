<script setup lang="ts">
import {computed, ref, onMounted, onUnmounted} from 'vue'
import {invoke} from '@tauri-apps/api/core'
import {listen, type UnlistenFn} from '@tauri-apps/api/event'
import {getCurrentWindow} from '@tauri-apps/api/window'
import {activeResets, creditExpiry, color, remaining, quotaLeft, isLowQuota} from './display.mjs'

import {messages} from './messages'
import Settings from './Settings.vue'
import {useRingColors, providers, type Service} from './ringColors'
const {colors,save} = useRingColors()
const settingsOpen = ref(false)
const {locale} = defineProps<{locale:'ko'|'en'}>()
const t = messages[locale]

interface ResetCredit {resetType:string; title:string|null; expiresAt:number|null}
interface ResetCredits {availableCount:number; credits:ResetCredit[]}
interface Snapshot {source:"auto"|"windows"|"wsl";signed_in:boolean|null;usage:{resetCredits:ResetCredits|null;windowDays:number;percent:number;resetsAt:number|null;shortWindow:{percent:number;resetsAt:number|null}|null}|null; updated:number|null;error:string|null}

interface Dashboard {codex:Snapshot;claude:Snapshot;selected:Service|'status'}
const label=getCurrentWindow().label
const widget=label.startsWith('widget-')
const empty:Snapshot={source:"auto",signed_in:null,usage:null,updated:null,error:null}
const dashboard=ref<Dashboard>({codex:empty,claude:empty,selected:'codex'})
const statusPanel=computed(()=>widget ? label.startsWith('widget-status-') : dashboard.value.selected==='status')

const service=computed<Service>(()=>widget ? (label.startsWith('widget-claude-')?'claude':'codex') : dashboard.value.selected==='claude'?'claude':'codex')
const name=computed(()=>service.value==='claude'?'Claude':'Codex')
const state=computed(()=>dashboard.value[service.value])
const now=ref(Date.now()/1000)
const percent=computed(()=>state.value.usage?.percent)
const accent=computed(()=>colors[service.value] || (service.value==='claude'?'#e17b39':color(percent.value)))
const left=computed(()=>quotaLeft(percent.value))
const primary=computed(()=>service.value==='claude'?state.value.usage?.shortWindow:state.value.usage)
const primaryLeft=computed(()=>quotaLeft(primary.value?.percent))
const resets = computed(() => activeResets(state.value.usage?.resetCredits, now.value))
function creditTitle(credit:ResetCredit) {
  const title = credit.title?.trim()
  return title === 'Full reset' ? t.fullReset : title || t.resetCredit
}
const tip=computed(()=>state.value.error??(primaryLeft.value==null?(state.value.usage?t.unavailableQuota:t.connecting(name.value)):t.tip(primaryLeft.value,name.value,state.value.usage?.windowDays)))
let unsubscribe:UnlistenFn|undefined
let clock:ReturnType<typeof setInterval>
function resetSettings() { if(document.hidden) settingsOpen.value=false }
function dismissOnEscape(event: KeyboardEvent) {
  if (event.key === 'Escape') void invoke('dismiss_details')
}
onMounted(async()=>{
  if (!widget) {window.addEventListener('keydown',dismissOnEscape); document.addEventListener('visibilitychange',resetSettings)}
  clock=setInterval(()=>{now.value=Date.now()/1000},1000)
  unsubscribe=await listen<Dashboard>('usage-updated',event=>{dashboard.value=event.payload})
  dashboard.value=await invoke<Dashboard>('snapshot')
})
onUnmounted(()=>{clearInterval(clock);unsubscribe?.();window.removeEventListener('keydown',dismissOnEscape);document.removeEventListener('visibilitychange',resetSettings)})
</script>
<template>
  <button v-if="widget && statusPanel" class="widget" :aria-label="t.status" @click="invoke('toggle_details')"><span class="ring status-ring"><b>?</b></span></button>
  <button v-else-if="widget" class="widget" :class="{stale:state.error, 'low-quota':isLowQuota(primaryLeft)}" :aria-label="tip" @click="invoke('toggle_details')">
    <span class="ring" :style="{'--arc':(primaryLeft??0)+'%','--ink':accent}"><b>{{primaryLeft==null?'–':primaryLeft+'%'}}</b></span>
  </button>
  <Settings v-else-if="settingsOpen" :locale="locale" :colors="colors" :sources="{codex:dashboard.codex.source,claude:dashboard.claude.source}" @back="settingsOpen=false" @save="save"/>
  <main v-else :aria-label="statusPanel ? t.status : name">
    <header class="panel-header">
      <div><strong>{{statusPanel ? t.status : name}}</strong><small class="source-name" v-if="!statusPanel && state.source!=='auto'"> · {{state.source==='wsl'?'WSL':'Windows'}}</small>
        <small v-if="!statusPanel">{{service === 'claude' ? t.fiveHour : state.usage?.windowDays===30 ? t.thirtyDays : t.quota}}</small>
      </div>
      <div class="panel-actions">
        <button type="button" :title="t.settings" :aria-label="t.settings" @click="settingsOpen=true"><span aria-hidden="true">&#xE713;</span></button>
        <button type="button" :title="t.quit" :aria-label="t.quit" @click="invoke('quit')"><span aria-hidden="true">&#xE7E8;</span></button>
      </div>
    </header>
    <template v-if="statusPanel">
      <section v-for="id in providers" :key="id">
        <h2>{{id === 'codex' ? 'Codex' : 'Claude'}}</h2>
        <p>{{dashboard[id].signed_in === false ? t.signedOut : dashboard[id].error ?? t.waiting}}</p>
        <small>{{t.signIn}} <code>{{id === 'codex' ? 'codex login' : 'claude auth login'}}</code></small>
      </section>
      <footer><span>{{t.checkAgain}}</span></footer>
    </template>
    <template v-else>
      <div class="value">{{primaryLeft??'–'}}<small v-if="primaryLeft!=null">%</small> <span v-if="primary" class="used">{{primary.percent}}% {{t.used}}</span></div>
      <div class="track"><i :style="{width:(primaryLeft??0)+'%',background:accent}"/></div>
      <p>{{remaining(primary?.resetsAt,now,locale)}}<br><small v-if="primary?.resetsAt">{{t.reset(new Date(primary.resetsAt*1000).toLocaleString(locale))}}</small></p>
      <section v-if="service==='codex'" class="resets">
        <h2>{{t.resets}}<span v-if="resets">{{t.availableResets}} {{resets.availableCount}}</span></h2>
        <small v-if="!resets">{{state.usage?t.resetUnavailable:t.waiting}}</small>
        <small v-else-if="!resets.availableCount">{{t.noResets}}</small>
        <template v-else>
          <div v-for="(credit,index) in resets.credits" :key="index" class="reset-row">
            <strong>{{creditTitle(credit)}}</strong>
            <small>{{creditExpiry(credit.expiresAt,now,locale)}}</small>
          </div>
          <small v-if="resets.credits.length < resets.availableCount">{{t.resetPartial}}</small>
        </template>
      </section>
      <section v-else>
        <h2>{{t.quota}}</h2>
        <strong>{{left==null?'–':left+'%'}}</strong>
        <div v-if="left!=null" class="track weekly-track" role="meter" :aria-label="t.quota" aria-valuemin="0" aria-valuemax="100" :aria-valuenow="left"><i :style="{width:left+'%',background:accent}"/></div>
        <p>{{remaining(state.usage?.resetsAt,now,locale)}}<br><small v-if="state.usage?.resetsAt">{{t.reset(new Date(state.usage.resetsAt*1000).toLocaleString(locale))}}</small></p>
      </section>
      <footer><span role="status">{{state.error?state.error+' · '+t.retry:state.updated?t.updated+' '+new Date(state.updated*1000).toLocaleTimeString(locale):t.connecting(name)}}</span></footer>
    </template>
  </main>
</template>
<style>
:root{font-family:"Segoe UI",sans-serif;color-scheme:light dark;--panel:#f8faf9;--fg:#182d2a;--sub:#536961;--line:#cddad5}
@media(prefers-color-scheme:dark){:root{--panel:#17221f;--fg:#eef5f1;--sub:#a9bdb5;--line:#394b45}}
*{box-sizing:border-box}body{color:var(--fg);background:transparent}button{font:inherit;color:inherit;cursor:pointer}.widget{height:100vh;width:100vw;display:flex;flex-direction:column;align-items:center;justify-content:center;background:transparent;border:0;padding:0}.ring{display:grid;place-items:center;width:min(34px,94vw,94vh);aspect-ratio:1;border-radius:100%;background:conic-gradient(var(--ink) var(--arc),var(--line) 0)}.ring b{display:grid;place-items:center;background:var(--panel);width:78%;height:78%;border-radius:100%;font-size:9px}.stale .ring{outline:1px dashed var(--sub)}
main{margin:8px;padding:18px 20px;height:calc(100vh - 16px);overflow:auto;background:var(--panel);border:1px solid var(--line);border-radius:14px;box-shadow:0 2px 7px #0003}header,footer{display:flex;align-items:center;justify-content:space-between}header strong{font-size:20px}header span,small,footer{color:var(--sub)}.value{font-size:46px;font-weight:650;line-height:1.3}.used{font-size:13px;font-weight:500;color:var(--sub)}.value small{font-size:22px;margin-left:3px}.track{height:5px;background:var(--line);border-radius:4px;overflow:hidden}.weekly-track{margin-top:6px}.track i{display:block;height:100%}p{font-size:14px;line-height:1.55;margin:12px 0}h2{font-size:15px;margin:16px 0 8px}footer{border-top:1px solid var(--line);padding-top:10px;margin-top:14px;font-size:11px;gap:8px}
.resets h2{display:flex;align-items:center;justify-content:space-between;gap:6px}
.resets h2 span{font-size:12px;font-weight:600;padding:3px 8px;border-radius:12px;border:1px solid var(--line);white-space:nowrap}
.reset-row{display:grid;gap:4px;padding:8px 0;border-top:1px solid var(--line);font-size:14px;overflow-wrap:anywhere}
.resets small{font-size:13px;color:var(--sub)}
.reset-row small{white-space:pre-line;line-height:1.5;font-variant-numeric:tabular-nums}
.panel-header { align-items: flex-start; gap: 8px }
.panel-header small { display: block }
.panel-header .source-name { display: inline }
.panel-actions { display: flex; gap: 2px; flex-shrink: 0 }
.panel-actions button { display: grid; place-items: center; width: 32px; height: 32px; padding: 0; background: transparent; border: 0; border-radius: 5px }
.panel-actions span { font: 16px "Segoe Fluent Icons", "Segoe MDL2 Assets"; color: var(--fg) }
.panel-actions button:hover { background: var(--line) }
.panel-actions button:focus-visible { outline: 2px solid var(--fg) }
.status-ring { background: var(--sub) }
.status-ring b { font-size: 15px }
.ring-hover .widget, .widget:focus-visible {
  border-radius: 5px;
  background: color-mix(in srgb, CanvasText 12%, transparent);
  box-shadow: inset 0 0 0 1px color-mix(in srgb, CanvasText 25%, transparent);
}
.low-quota .ring {
  position: relative;
  width: min(34px, calc(100vw - 8px), calc(100vh - 8px));
}
.low-quota .ring::after {
  content: '';
  position: absolute;
  inset: -3px;
  border: 2px solid var(--warning, #b83c2e);
  border-radius: 50%;
  pointer-events: none;
}
@media (prefers-color-scheme: dark) {
  .low-quota { --warning: #ff907f; }
}
@media (prefers-reduced-motion: no-preference) {
  .low-quota .ring::after { animation: quota-warning 2.4s ease-in-out infinite alternate; }
  @keyframes quota-warning { from { opacity: .5; } to { opacity: 1; } }
}
</style>
