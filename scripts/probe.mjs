import { spawn } from 'node:child_process'
import { createInterface } from 'node:readline'
const child = spawn(process.env.CODEX_CLI_PATH || 'codex.exe', ['app-server'], {windowsHide:true, stdio:['pipe','pipe','ignore']})
const timer = setTimeout(() => { console.error('Windows CLI timeout'); child.kill(); process.exitCode=1 }, 45000)
const send = value => child.stdin.write(JSON.stringify(value)+'\n')
child.on('error', err => { console.error(err.code); clearTimeout(timer); process.exitCode=1 })
child.on('exit', () => clearTimeout(timer))
send({method:'initialize',id:1,params:{clientInfo:{name:'ai_usage_monitor',version:'0.1.0'},capabilities:{experimentalApi:true}}})
for await (const line of createInterface({input:child.stdout})) {
  const msg=JSON.parse(line)
  if (msg.id === 1 && msg.result) {
    send({method:'initialized'})
    send({method:'account/rateLimits/read',id:2})
  } else if(msg.id===2 && msg.result) {
    const limits=msg.result.rateLimitsByLimitId?.codex ?? msg.result.rateLimits
    console.log('Quota windows', [limits.primary,limits.secondary].filter(Boolean).map(({usedPercent,windowDurationMins,resetsAt})=>({usedPercent,windowDurationMins,resetsAt})))
    send({method:'account/usage/read',id:3})
  } else if(msg.id===3 && msg.result) {
    console.log('Daily buckets',msg.result.dailyUsageBuckets?.length ?? 'unavailable')
    child.kill()
  } else if(msg.error) {
    console.error('RPC',msg.id,msg.error.code,String(msg.error.message).slice(0,200)); process.exitCode=1; child.kill()
  }
}
