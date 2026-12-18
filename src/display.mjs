export function color(percent) {
  if (percent == null) return '#89949a'
  if (percent >= 90) return '#df645f'
  if (percent >= 70) return '#e4a53b'
  return '#24ad90'
}
export function remaining(reset, now, locale) {
  if (reset == null) return locale === 'ko' ? '초기화 시간 미제공' : 'Reset time unavailable'
  const minutes = Math.ceil((reset - now) / 60)
  if (minutes <= 0) return locale === 'ko' ? '새 한도 확인 대기' : 'Waiting for quota reset'
  return durationLeft(minutes, locale)
}
function durationLeft(minutes, locale) {
  const days = Math.floor(minutes / 1440)
  const hours = Math.floor(minutes % 1440 / 60)
  if (locale !== 'ko') {
    const duration = days ? days+'d '+hours+'h' : hours ? hours+'h '+minutes%60+'m' : minutes+'m'
    return duration+' left'
  }
  return days ? days+'일 '+hours+'시간 남음' : hours ? hours+'시간 '+minutes%60+'분 남음' : minutes+'분 남음'
}
export function quotaLeft(used) {
  return used == null ? null : Number((100 - used).toFixed(2))
}

export function isLowQuota(remainingPercent) {
  return Number.isFinite(remainingPercent) && remainingPercent >= 0 && remainingPercent <= 20
}

// The server may return fewer details than the total. Subtract only known expirations.
export function activeResets(summary, now) {
  if (!summary) return null
  const credits = summary.credits.filter(c => c.expiresAt == null || c.expiresAt > now)
  const expired = summary.credits.length - credits.length
  return {availableCount: Math.max(0, summary.availableCount - expired), credits}
}

export function creditExpiry(expiresAt, now, locale) {
  const ko = locale === 'ko'
  if (expiresAt == null) return ko ? '만료 기한 없음' : 'No expiration'
  if (!Number.isFinite(expiresAt) || Math.abs(expiresAt) > 8640000000000) {
    return ko ? '만료 시각 미제공' : 'Expiration unavailable'
  }
  if (expiresAt <= now) return ''
  const date = new Intl.DateTimeFormat(locale, {
    month:'short', day:'numeric', hour:'numeric', minute:'2-digit', timeZoneName:'shortOffset'
  }).format(expiresAt * 1000)
  // Count only complete hours and days, even one second before a boundary.
  const minutes = Math.floor((expiresAt - now) / 60)
  const left = minutes > 0
    ? durationLeft(minutes, locale)
    : ko ? '1분 미만 남음' : 'Less than 1m left'
  return (ko ? date+' 만료' : 'Expires '+date) + '\n' + left
}
