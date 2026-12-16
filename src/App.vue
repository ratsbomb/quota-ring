<script setup lang="ts">
import {computed, ref, onMounted, onUnmounted} from 'vue'
import {invoke} from '@tauri-apps/api/core'
import {listen, type UnlistenFn} from '@tauri-apps/api/event'
import {getCurrentWindow} from '@tauri-apps/api/window'
import {color, remaining, quotaLeft} from './display.mjs'

interface Day { startDate:string; tokens:number }
interface Snapshot {usage:{percent:number;resetsAt:number|null;daily:Day[]|null}|null; updated:number|null;error:string|null}
const widget=getCurrentWindow().label.startsWith('widget-')
const state=ref<Snapshot>({usage:null,updated:null,error:null})
const now=ref(Date.now()/1000)
const percent=computed(()=>state.value.usage?.percent)
const left=computed(()=>quotaLeft(percent.value))
const days=computed(()=>(state.value.usage?.daily??[]).slice().sort((a,b)=>a.startDate.localeCompare(b.startDate)).slice(-7))
const peak=computed(()=>Math.max(1,...days.value.map(d=>d.tokens)))
const tip=computed(()=>state.value.error??(percent.value==null?'Codex 연결 중':'Codex 주간 한도 '+left.value+'% 남음 · 클릭하여 상세 보기'))
let unsubscribe:UnlistenFn|undefined
let clock:ReturnType<typeof setInterval>
onMounted(async()=>{
  clock=setInterval(()=>{now.value=Date.now()/1000},1000)
  unsubscribe=await listen<Snapshot>('usage-updated',event=>{state.value=event.payload})
  state.value=await invoke<Snapshot>('snapshot')
})
onUnmounted(()=>{clearInterval(clock);unsubscribe?.()})
</script>
<template>
  <button v-if="widget" class="widget" :class="{stale:state.error}" :title="tip" :aria-label="tip" @click="invoke('toggle_details')">
    <span class="ring" :style="{'--arc':(left??0)+'%','--ink':color(percent)}"><b>{{left==null?'–':left+'%'}}</b></span>
  </button>
  <main v-else>
    <header><strong>Codex</strong><span>주간 잔여량</span></header>
    <div class="value">{{left??'–'}}<small>%</small> <span v-if="percent!=null" class="used">{{percent}}% 사용</span></div>
    <div class="track"><i :style="{width:(left??0)+'%',background:color(percent)}"/></div>
    <p>{{remaining(state.usage?.resetsAt,now)}}<br><small v-if="state.usage?.resetsAt">{{new Date(state.usage.resetsAt*1000).toLocaleString('ko-KR')}} 초기화</small></p>
    <h2>일별 토큰 사용량</h2>
    <div v-if="days.length" class="chart">
      <div v-for="day in days" :key="day.startDate" :title="day.startDate+' · '+day.tokens.toLocaleString()+' 토큰'">
        <small>{{Intl.NumberFormat('ko',{notation:'compact'}).format(day.tokens)}}</small>
        <i :style="{height:Math.max(1,day.tokens/peak*47)+'px'}"/><small>{{day.startDate.slice(5).replace('-','/')}}</small>
      </div>
    </div>
    <p v-else>{{state.usage?'일별 데이터 미제공':'조회 대기 중'}}</p>
    <footer><span role="status">{{state.error?state.error+' · 자동 재시도':state.updated?'최근 갱신 '+new Date(state.updated*1000).toLocaleTimeString('ko-KR'):'Windows Codex 연결 중'}}</span><button @click="invoke('quit')">종료</button></footer>
  </main>
</template>
<style>
:root{font-family:"Segoe UI",sans-serif;color-scheme:light dark;--panel:#f8faf9;--fg:#182d2a;--sub:#536961;--line:#cddad5;--bar:#238574}
@media(prefers-color-scheme:dark){:root{--panel:#17221f;--fg:#eef5f1;--sub:#a9bdb5;--line:#394b45;--bar:#63bca8}}
*{box-sizing:border-box}body{color:var(--fg);background:transparent}button{font:inherit;color:inherit;cursor:pointer}.widget{height:100vh;width:100vw;display:grid;place-items:center;background:transparent;border:0;padding:0}.ring{display:grid;place-items:center;width:min(34px,94vw,94vh);aspect-ratio:1;border-radius:100%;background:conic-gradient(var(--ink) var(--arc),var(--line) 0)}.ring b{display:grid;place-items:center;background:var(--panel);width:78%;height:78%;border-radius:100%;font-size:9px}.stale .ring{outline:1px dashed var(--sub)}
main{padding:20px 24px;min-height:100vh;background:var(--panel)}header,footer{display:flex;align-items:center;justify-content:space-between}header strong{font-size:20px}header span,small,footer{color:var(--sub)}.value{font-size:46px;font-weight:650;line-height:1.3}.used{font-size:13px;font-weight:500;color:var(--sub)}.value small{font-size:22px;margin-left:3px}.track{height:5px;background:var(--line);border-radius:4px;overflow:hidden}.track i,.chart i{display:block;height:100%}p{font-size:14px;line-height:1.55;margin:12px 0}h2{font-size:15px;margin:16px 0 8px}.chart{display:flex;gap:5px;height:90px}.chart div{flex:1;display:flex;flex-direction:column;justify-content:flex-end;align-items:center;gap:4px}.chart i{background:var(--bar);width:65%;border-radius:3px 3px 0 0}.chart small{font-size:10px}footer{border-top:1px solid var(--line);padding-top:10px;margin-top:14px;font-size:11px;gap:8px}footer button{background:transparent;border:1px solid var(--line);border-radius:5px;padding:3px 8px;white-space:nowrap}
</style>
