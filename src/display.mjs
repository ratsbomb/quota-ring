export function color(percent) {
  if (percent == null) return '#89949a'
  if (percent >= 90) return '#df645f'
  if (percent >= 70) return '#e4a53b'
  return '#24ad90'
}
export function remaining(reset, now) {
  if (reset == null) return '초기화 시간 미제공'
  const minutes = Math.ceil((reset - now) / 60)
  if (minutes <= 0) return '새 한도 확인 대기'
  const days = Math.floor(minutes / 1440)
  const hours = Math.floor(minutes % 1440 / 60)
  return days ? days+'일 '+hours+'시간 남음' : hours ? hours+'시간 '+minutes%60+'분 남음' : minutes+'분 남음'
}
export function quotaLeft(used) {
  return used == null ? null : Number((100 - used).toFixed(2))
}
