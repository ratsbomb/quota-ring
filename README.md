# AI Usage Monitor

Windows 11 작업 표시줄에서 Codex 계정의 주간 잔여율을 확인하는 로컬 앱입니다. 링의 94%는 주간 한도의 94%가 남았다는 뜻입니다. 링을 클릭하면 한도 초기화 시각, 남은 시간, 최근 일별 토큰 기록 최대 7개가 표시됩니다. 링은 사용률 70%에서 주황색, 90%에서 빨간색으로 바뀝니다.

앱은 Windows 표시 언어에 따라 한국어 또는 영어로 표시됩니다. 다른 표시 언어에서는 영어를 사용합니다.

## 실행 및 설치

릴리스 설치 파일은 `src-tauri/target/release/bundle/nsis/`에 생성됩니다. 현재 사용자용으로 설치하면 Windows 로그인 시 앱이 실행됩니다. Windows 설정의 시작프로그램에서 비활성화할 수 있습니다. 링을 다시 클릭하거나 다른 창으로 이동하거나 Esc를 누르면 상세 패널이 닫히며, **종료**는 앱을 종료합니다.

Windows Codex에서 ChatGPT 계정에 로그인되어 있어야 합니다. 실행 파일은 `CODEX_CLI_PATH`, PATH의 `codex.exe`, 현재 사용자의 Codex 데스크톱 패키지 순서로 찾습니다. 직접 경로를 지정할 경우 Windows용 CLI 실행 파일의 절대 경로를 사용하세요.

## 데이터와 갱신

Rust 백엔드는 매 60초마다 Windows Codex App Server에 stdio로 연결합니다. 초기화 후 `account/rateLimits/read`의 Codex 버킷에서 10,080분 한도를 선택하고 `account/usage/read`의 일별 토큰 집계를 표시합니다. 조회 실패 시 마지막 성공 시각과 값을 유지하고 다음 주기에 재시도합니다. 계정 인증은 Codex가 처리하며 앱은 사용량을 메모리에 보관합니다.

Provider 인터페이스와 Codex 구현은 `src-tauri/src/provider.rs`에 있습니다. TaskbarWindowController가 Explorer의 작업 표시줄 재생성을 처리합니다.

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
