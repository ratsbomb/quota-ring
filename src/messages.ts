export const messages = {
  ko: {
    startAtLogin:'Windows 로그인시 시작', startupError:'Windows 시작프로그램 설정을 확인하거나 변경할 수 없습니다.',
    settings:'설정', back:'뒤로', colors:'링 색상', defaultColor:'기본값', apply:'적용',
    updates:'업데이트', checking:'확인 중…', checkUpdate:'업데이트 확인', current:'최신 버전입니다.', available:'새 버전:', viewRelease:'릴리스 열기', updateError:'업데이트를 확인할 수 없습니다. 연결을 확인한 후 다시 시도하세요.',
    status: '서비스 연결 상태', signedOut: '로그아웃 상태입니다.', signIn: 'PowerShell 로그인 명령', checkAgain: '60초마다 자동으로 다시 확인합니다.',
    quota: '주간 잔여량', used: '사용', daily: '일별 토큰 사용량', tokens: '토큰',
    quit: '종료', connecting: (service: string) => service+' 연결 중', fiveHour: '5시간 잔여량', waiting: '조회 대기 중',
    unavailableQuota: '한도 정보 미제공', unavailable: '일별 데이터 미제공', retry: '자동 재시도', updated: '최근 갱신',
    reset: (time: string) => time + ' 초기화',
    tip: (percent: number, service: string) => service+(service==='Claude'?' 5시간 한도 ':' 주간 한도 ') + percent + '% 남음 · 클릭하여 상세 보기',
  },
  en: {
    startAtLogin:'Start at Windows sign-in', startupError:'Could not read or change the Windows startup setting.',
    settings:'Settings', back:'Back', colors:'Ring colors', defaultColor:'Default', apply:'Apply',
    updates:'Updates', checking:'Checking…', checkUpdate:'Check for updates', current:'You’re up to date.', available:'New version:', viewRelease:'Open release', updateError:'Could not check for updates. Check your connection and try again.',
    status: 'Service connection status', signedOut: 'Signed out.', signIn: 'Sign in from PowerShell with', checkAgain: 'Checks again automatically every 60 seconds.',
    quota: 'Weekly quota remaining', used: 'used', daily: 'Daily token usage', tokens: 'tokens',
    quit: 'Quit', connecting: (service: string) => 'Connecting to '+service, fiveHour: 'Five-hour quota remaining', waiting: 'Waiting for usage data',
    unavailableQuota: 'Quota unavailable', unavailable: 'Daily usage unavailable', retry: 'Retrying automatically', updated: 'Last updated',
    reset: (time: string) => 'Resets ' + time,
    tip: (percent: number, service: string) => percent + (service==='Claude'?'% of five-hour ':'% of weekly ')+service+' quota left · Click for details',
  },
}
