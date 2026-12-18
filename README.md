# Quota Ring

[한국어](README.ko.md) · [English](README.md) · [日本語](README.ja.md)

**[Download the latest installer for Windows 11 x64](https://github.com/xinu-labs/quota-ring/releases/latest/download/Quota-Ring_x64-setup.exe)**

Monitor your remaining Codex and Claude quotas from the Windows 11 taskbar. Each ring shows how much you have left. Click it to see when your quota resets.

## Screenshots

<img src="docs/screenshots/claude-ring.png" width="54" alt="Claude taskbar ring showing 98% remaining">

| Claude five-hour and weekly quotas | Codex panel (previous version) |
| --- | --- |
| <img src="docs/screenshots/claude-details.png" width="350" alt="Claude five-hour and weekly quotas"> | <img src="docs/screenshots/codex-details.png" width="350" alt="Codex panel (previous version)"> |

## Reading the rings

A ring appears for each signed-in service. If neither service is connected after the initial check, click the single **?** ring to see each service’s status and its sign-in command. If a refresh fails temporarily, its ring stays visible with the last available data. Hover over the Claude ring to see the time left until the five-hour quota resets and the local reset date and time.

The Claude ring is orange and shows the five-hour quota. Its panel also shows the weekly limit. The Codex ring shows the weekly quota (or the 30-day quota when no weekly limit is available) and turns orange at 70% used and red at 90% used. The Codex panel shows the scheduled reset and a countdown. **Usage limit resets** lists the available reset count, titles and local expiration times when provided. Viewing this information never spends a reset. Both rings gain a warning outline at 20% remaining or below. The outline stays still when Windows reduces animations.

The interface follows the Windows display language. It supports Korean and English, with English as the fallback.

Open **Settings** from any panel to customize each service’s ring color or restore its default. **Check for updates** compares the installed version with the latest GitHub release. Choose **Install and restart** to download the Windows x64 installer. Quota Ring checks its size and SHA-256 digest against GitHub before launching the installer.

## Install and connect

Download the installer using the link above, then run `Quota-Ring_x64-setup.exe` and follow the setup prompts. The app launches at sign-in for the current user. Toggle **Start at Windows sign-in** in the app settings to change this. Click the ring again, click another window, or press Esc to close the panel. **Quit** exits the app.

- **Codex** — Sign in to your ChatGPT account with Codex on Windows. Quota Ring looks for the executable at `CODEX_CLI_PATH`, then for `codex.exe` on PATH, then in the current user’s Codex desktop package. Use an absolute executable path for an override.
- **Claude** — Install Claude Code for Windows and run `claude auth login` in PowerShell with your subscription account. Quota Ring checks `CLAUDE_CLI_PATH`, the default user installation, PATH, and the per-user WinGet installation in that order.

Open **Settings → Usage source** to choose **Auto**, **Windows**, or **WSL** separately for Codex and Claude. Changes apply immediately and persist across restarts. An explicit choice never switches to the other account.

In **Auto** mode (the default), Quota Ring checks Windows first for each service. If the CLI is missing, it uses the default user of the default WSL distribution. Sign in there with `codex login` or `claude auth login`. The search includes `~/.local/bin`, `~/.npm-global/bin`, and `~/.local/share/mise/shims` in addition to the default WSL PATH. An explicit Windows path, a signed-out Windows CLI, or a failed refresh prevents switching to WSL.

## Data and refresh

Every 60 seconds, the Rust backend connects to the Codex App Server over stdio. It reads the 10,080-minute window (falling back to 43,200 minutes) from the Codex bucket in `account/rateLimits/read` and reads `rateLimitResetCredits` from the same response. After a failed refresh, it keeps the last successful values and timestamp and retries on the next cycle.

Claude refreshes independently every 60 seconds using the experimental Claude Code stream-json control request `get_usage`, tested with Claude Code 2.1.347. It reads `five_hour` and `seven_day` without sending a model prompt or saving a session. Each CLI handles its own authentication. Quota Ring keeps usage in memory.

The provider interface and Codex implementation are in `src-tauri/src/provider.rs`, and the Claude implementation is in `src-tauri/src/claude.rs`. TaskbarWindowController restores the widgets when Explorer recreates the taskbar.

## Development

Use Windows 11 x64 with WebView2, Node.js LTS, stable Rust with the MSVC toolchain, Visual Studio C++ Build Tools, and the Windows SDK. From the project root:

```powershell
npm ci
npm run native
npm run tauri -- dev
```

## Tests and release build

```powershell
npm test
npm run build
cargo test --release --manifest-path src-tauri/Cargo.toml
cargo test --release --manifest-path src-tauri/Cargo.toml reads_windows_account -- --ignored --nocapture
npm run tauri -- build
```

Development and release builds run `npm run native` automatically to copy the Deskband11Lib DLL pinned by Cargo.lock. The `reads_windows_account` integration test requires a signed-in Codex account.

[Codex App Server](https://developers.openai.com/codex/app-server/) · [Deskband11Lib](https://github.com/airtaxi/Deskband11Lib)

[Homepage](https://www.xinu.pe.kr) · [MIT License](LICENSE)
