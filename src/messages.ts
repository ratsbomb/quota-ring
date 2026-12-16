export const messages = {
  ko: {
    quota: '주간 잔여량', used: '사용', daily: '일별 토큰 사용량', tokens: '토큰',
    quit: '종료', connecting: (service: string) => service+' 연결 중', fiveHour: '5시간 잔여량', waiting: '조회 대기 중',
    unavailableQuota: '한도 정보 미제공', unavailable: '일별 데이터 미제공', retry: '자동 재시도', updated: '최근 갱신',
    reset: (time: string) => time + ' 초기화',
    tip: (percent: number, service: string) => service+(service==='Claude'?' 5시간 한도 ':' 주간 한도 ') + percent + '% 남음 · 클릭하여 상세 보기',
  },
  en: {
    quota: 'Weekly quota remaining', used: 'used', daily: 'Daily token usage', tokens: 'tokens',
    quit: 'Quit', connecting: (service: string) => 'Connecting to '+service, fiveHour: 'Five-hour quota remaining', waiting: 'Waiting for usage data',
    unavailableQuota: 'Quota unavailable', unavailable: 'Daily usage unavailable', retry: 'Retrying automatically', updated: 'Last updated',
    reset: (time: string) => 'Resets ' + time,
    tip: (percent: number, service: string) => percent + (service==='Claude'?'% of five-hour ':'% of weekly ')+service+' quota left · Click for details',
  },
}
