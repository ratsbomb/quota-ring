# Quota Ring

[한국어](README.ko.md) · [English](README.md) · [日本語](README.ja.md)

**[Windows 11 x64용 최신 설치 파일 다운로드](https://github.com/xinu-labs/quota-ring/releases/latest/download/Quota-Ring_x64-setup.exe)**

Windows 11 작업 표시줄에서 Codex의 주간 잔여율(주간 한도가 없으면 30일 잔여율)과 Claude의 5시간 잔여율을 확인하는 로컬 앱입니다. 링의 94%는 해당 한도의 94%가 남았다는 뜻입니다. 링을 클릭하면 한도 초기화 시각, 남은 시간이 표시됩니다. Codex 패널의 **한도 복원권**에서 사용 가능한 개수와 종류, 만료 시각을 확인할 수 있습니다. 조회만 하므로 복원권이 소모되지 않습니다. Claude 패널에는 5시간 한도가 위에, 주간 한도가 아래에 표시됩니다. Claude 링은 주황색으로 표시합니다. Codex 링은 사용률 70%에서 주황색, 90%에서 빨간색으로 바뀝니다.

표시 중인 잔여율이 **20% 이하**이면 링 바깥에 경고 테두리가 나타납니다. Windows에서 애니메이션 효과를 줄이면 테두리가 정적으로 표시됩니다.

앱은 Windows 표시 언어에 따라 한국어 또는 영어로 표시됩니다. 다른 표시 언어에서는 영어를 사용합니다.

로그인한 서비스마다 링이 하나씩 표시됩니다. 첫 확인 후 연결된 서비스가 없으면 **?** 링 하나가 표시됩니다. 클릭하면 각 서비스의 상태와 로그인 명령을 볼 수 있습니다. 일시적으로 조회에 실패해도 기존 링과 마지막 조회 값은 유지됩니다. Claude 링에 마우스를 올리면 5시간 한도 초기화까지 남은 시간과 초기화 날짜·시각이 PC 현지 시간으로 표시됩니다.

## 화면 캡처

<img src="docs/screenshots/claude-ring.png" width="54" alt="잔여율 98%를 표시하는 Claude 작업 표시줄 링">

| Claude 5시간·주간 잔여율 | Codex 패널(이전 버전) |
| --- | --- |
| <img src="docs/screenshots/claude-details.png" width="350" alt="Claude 5시간·주간 잔여율"> | <img src="docs/screenshots/codex-details.png" width="350" alt="Codex 패널(이전 버전)"> |

각 팝업의 **설정**에서 서비스별 링 색상을 변경하거나 기본값으로 되돌릴 수 있습니다. **업데이트 확인**을 누르면 설치된 버전과 GitHub 최신 릴리스를 비교합니다. 새 버전이 있으면 **설치 후 다시 시작**을 선택하세요. GitHub에 등록된 파일 크기와 SHA-256이 일치하면 Windows x64 설치 파일을 실행합니다.

## 실행 및 설치

위 링크에서 설치 파일을 다운로드한 뒤 `Quota-Ring_x64-setup.exe`를 실행하고 화면 안내에 따라 설치하세요. 현재 사용자용으로 설치하면 Windows 로그인 시 앱이 실행됩니다. 앱 설정의 **Windows 로그인시 시작**에서 자동 실행을 켜거나 끌 수 있습니다. 링을 다시 클릭하거나 다른 창으로 이동하거나 Esc를 누르면 상세 패널이 닫히며, **종료**는 앱을 종료합니다.

Windows에 Codex가 있다면 ChatGPT 계정에 로그인되어 있어야 합니다. 실행 파일은 `CODEX_CLI_PATH`, PATH의 `codex.exe`, 현재 사용자의 Codex 데스크톱 패키지 순서로 찾습니다. 직접 경로를 지정할 경우 Windows용 CLI 실행 파일의 절대 경로를 사용하세요.

Windows용 Claude Code가 있다면 PowerShell에서 `claude auth login`으로 구독 계정에 로그인하세요. 앱은 `CLAUDE_CLI_PATH`, 사용자 기본 설치 위치, PATH의 `claude.exe`, WinGet 사용자 설치 위치 순서로 실행 파일을 찾습니다.

링을 클릭하고 **설정 → 사용량 조회 환경**에서 Codex와 Claude 각각 **자동**, **Windows**, **WSL**을 선택하세요. 선택은 즉시 적용되며 재시작 후에도 유지됩니다. Windows와 WSL 계정이 다르면 원하는 환경을 직접 선택하세요. 직접 선택하면 다른 환경으로 전환하지 않습니다.

기본값인 **자동**에서는 각 서비스의 CLI를 Windows에서 먼저 찾습니다. 해당 CLI가 없으면 WSL 기본 배포판의 기본 사용자로 실행합니다. 예를 들어 Windows에 Codex만 있으면 Claude는 WSL에서 찾습니다. WSL 터미널에서 `codex login` 또는 `claude auth login`으로 로그인하세요. 앱은 WSL의 기본 PATH 외에 `~/.local/bin`, `~/.npm-global/bin`, `~/.local/share/mise/shims`도 확인합니다. Windows 경로를 직접 지정했거나 해당 CLI가 로그아웃 상태 또는 조회 오류인 경우에는 WSL로 전환하지 않습니다.

## 데이터와 갱신

Rust 백엔드는 매 60초마다 Codex App Server에 stdio로 연결합니다. 초기화 후 `account/rateLimits/read`의 Codex 버킷에서 주간 한도(10,080분)를 우선 선택하고 주간 한도가 없으면 30일 한도(43,200분)를 표시합니다. 같은 응답의 `rateLimitResetCredits`에서 한도 복원권 정보를 읽습니다. 조회 실패 시 마지막 성공 시각과 값을 유지하고 다음 주기에 재시도합니다. 계정 인증은 Codex가 처리하며 앱은 사용량을 메모리에 보관합니다.

Claude Provider는 독립적인 60초 주기로 Claude Code의 stream-json 제어 요청 `get_usage`를 호출합니다. 이 인터페이스는 Anthropic SDK에서 실험적으로 제공하며 Claude Code 2.1.347에서 검증했습니다. `seven_day`와 `five_hour` 한도를 읽고 모델 프롬프트 전송과 세션 저장을 생략합니다. 로그인은 해당 CLI가 처리합니다.

Provider 인터페이스와 Codex 구현은 `src-tauri/src/provider.rs`, Claude 구현은 `src-tauri/src/claude.rs`에 있습니다. TaskbarWindowController가 Explorer의 작업 표시줄 재생성을 처리합니다.

## 개발

Windows 11 x64, WebView2, Node.js LTS, Rust stable MSVC, Visual Studio C++ Build Tools와 Windows SDK가 필요합니다. 프로젝트 루트에서 실행합니다.

```powershell
npm ci
npm run native
npm run tauri -- dev
```

## 테스트 및 릴리스

```powershell
npm test
npm run build
cargo test --release --manifest-path src-tauri/Cargo.toml
cargo test --release --manifest-path src-tauri/Cargo.toml reads_windows_account -- --ignored --nocapture
npm run tauri -- build
```

`npm run native`는 Cargo.lock으로 고정된 Deskband11Lib의 네이티브 DLL을 번들 입력 경로에 복사합니다. 빌드 및 개발 실행 시 자동으로 수행됩니다.

- [Codex App Server](https://developers.openai.com/codex/app-server/)
- [Deskband11Lib](https://github.com/airtaxi/Deskband11Lib)

[홈페이지](https://www.xinu.pe.kr) · [MIT 라이선스](LICENSE)
