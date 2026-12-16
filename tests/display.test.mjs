import test from 'node:test'
import assert from 'node:assert/strict'
import {remaining,color,quotaLeft,isLowQuota} from '../src/display.mjs'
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
