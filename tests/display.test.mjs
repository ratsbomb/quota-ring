import test from 'node:test'
import assert from 'node:assert/strict'
import {activeResets,creditExpiry,remaining,color,quotaLeft,isLowQuota} from '../src/display.mjs'
test('quota colors change at 70 and 90 percent',()=>{
  assert.notEqual(color(69),color(70))
  assert.equal(color(70),color(89))
  assert.notEqual(color(89),color(90))
  assert.notEqual(color(null),color(0))
})
test('reset countdown handles missing, future and expired values',()=>{
  assert.equal(remaining(null,100,'ko'),'초기화 시간 미제공')
  assert.equal(remaining(60,60,'ko'),'새 한도 확인 대기')
  assert.equal(remaining(61,60,'ko'),'1분 남음')
  assert.equal(remaining(90000,0,'ko'),'1일 1시간 남음')
})
test('shows weekly quota remaining including unknown and boundary cases',()=>{
  for (const [used,left] of [[6,94],[0,100],[100,0],[99.9,0.1],[null,null]]) {
    assert.equal(quotaLeft(used),left)
  }
})
test('English countdown uses the selected display language',()=>{
  assert.equal(remaining(90000,0,'en'),'1d 1h left')
  assert.equal(remaining(null,0,'en'),'Reset time unavailable')
})

test('taskbar warning follows the remaining quota through depletion and reset',()=>{
  assert.deepEqual([20.01,20,19.5,0,100,null,undefined].map(isLowQuota),
    [false,true,true,true,false,false,false])
})

test('reset credits distinguish expiration, no expiry and stale data',()=>{
  assert.equal(creditExpiry(null,10,'ko'),'만료 기한 없음')
  assert.equal(creditExpiry(10,10,'en'),'')
  assert.match(creditExpiry(1798265523,10,'ko'),/만료\n/)
  assert.match(creditExpiry(1798265523,10,'en'),/^Expires /)
  assert.equal(creditExpiry(1e18,10,'en'),'Expiration unavailable')
})

test('reset credit countdown uses whole days and switches units below a day',()=>{
  const left = (seconds,locale='ko') => creditExpiry(100+seconds,100,locale).split('\n')[1]
  assert.equal(left(8*86400+3600),'8일 1시간 남음')
  assert.equal(left(86400),'1일 0시간 남음')
  assert.equal(left(86399),'23시간 59분 남음')
  assert.equal(left(3660,'en'),'1h 1m left')
  assert.equal(left(59),'1분 미만 남음')
  assert.equal(left(0),undefined)
  assert.equal(left(-1),undefined)
})

test('expired credits disappear at the deadline without losing unlisted credits',()=>{
  const summary = {availableCount:3,credits:[{expiresAt:100},{expiresAt:null}]}
  assert.deepEqual(activeResets(summary,99),summary)
  assert.deepEqual(activeResets(summary,100),{availableCount:2,credits:[{expiresAt:null}]})
  assert.deepEqual(activeResets({availableCount:1,credits:[{expiresAt:100}]},101),
    {availableCount:0,credits:[]})
  assert.equal(activeResets(null,100),null)
})
