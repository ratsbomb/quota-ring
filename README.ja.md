# Quota Ring

[한국어](README.ko.md) · [English](README.md) · [日本語](README.ja.md)

**[Windows 11 x64 用の最新インストーラーをダウンロード](https://github.com/xinu-labs/quota-ring/releases/latest/download/Quota-Ring_x64-setup.exe)**

Windows 11 のタスクバーで Codex と Claude の利用枠を確認できるローカルアプリです。リングの 94% は、利用枠の 94% が残っていることを表します。クリックするとリセット時刻と残り時間を確認できます。

## スクリーンショット

<img src="docs/screenshots/claude-ring.png" width="54" alt="残り98%を示すタスクバーのClaudeリング">

| Claudeの5時間枠と週間枠 | Codex パネル（旧バージョン） |
| --- | --- |
| <img src="docs/screenshots/claude-details.png" width="350" alt="Claudeの5時間枠と週間枠"> | <img src="docs/screenshots/codex-details.png" width="350" alt="Codex パネル（旧バージョン）"> |

## リングの見方

ログインしているサービスごとにリングが1つ表示されます。 初回の確認後、どちらのサービスにも接続できない場合は **?** リングが1つ表示されます。クリックすると、各サービスの状態とログインコマンドを確認できます。一時的に更新に失敗しても、リングと前回取得した値は保持されます。Claude のリングにポインターを合わせると、5時間枠のリセットまでの残り時間と、PC の現地時間でのリセット日時が表示されます。

Claude のオレンジ色のリングは5時間枠の残量を示します。詳細パネルでは、その下に週間枠も表示します。Codex のリングは週間枠（週間枠がない場合は30日枠）の残量を示し、使用率が70%に達するとオレンジ色、90%に達すると赤色になります。パネルには次回のリセット日時と残り時間が表示されます。**Usage limit resets** では利用可能なリセットの件数、種類、有効期限を確認できます。表示するだけでリセットが消費されることはありません。どちらのリングも残量が20%以下になると警告の枠線が付きます。Windows でアニメーションを減らす設定にすると、枠線は点滅しません。

アプリの表示言語は Windows の設定に従います。対応言語は韓国語と英語で、日本語環境では英語で表示されます。

各パネルの **Settings** でサービスごとのリングの色を変更したり、既定の色に戻したりできます。**Check for updates** を押すと、インストール済みのバージョンと GitHub の最新リリースを比較します。 新しいバージョンがある場合は **Install and restart** を選択します。GitHub に記録されたサイズと SHA-256 が一致すると、Windows x64 インストーラーが起動します。

## インストールと接続

上のリンクからインストーラーをダウンロードし、`Quota-Ring_x64-setup.exe` を実行して画面の案内に従ってください。インストールしたユーザーが Windows にサインインすると自動で起動します。アプリの設定にある **Start at Windows sign-in** で自動起動を切り替えられます。リングをもう一度クリックするか、別のウィンドウをクリックするか、Esc キーを押すとパネルが閉じます。**Quit** でアプリを終了します。

- **Codex** — Windows 版 Codex で ChatGPT アカウントにログインしてください。実行ファイルは `CODEX_CLI_PATH`、PATH 上の `codex.exe`、現在のユーザーの Codex デスクトップパッケージの順に検索します。パスを指定する場合は絶対パスを使用してください。
- **Claude** — Windows 版 Claude Code をインストールし、PowerShell で `claude auth login` を実行してサブスクリプションのアカウントにログインしてください。実行ファイルは `CLAUDE_CLI_PATH`、ユーザーの既定のインストール先、PATH、WinGet のユーザー別インストール先の順に検索します。

**Settings → Usage source** で Codex と Claude ごとに **Auto**、**Windows**、**WSL** を選べます。変更はすぐに反映され、再起動後も保持されます。環境を指定した場合は別の環境に切り替わりません。

既定の **Auto** ではサービスごとに Windows を優先し、CLI が見つからない場合は WSL の既定のディストリビューションの既定ユーザーで実行します。WSL で `codex login` または `claude auth login` を実行してください。既定の PATH に加えて `~/.local/bin`、`~/.npm-global/bin`、`~/.local/share/mise/shims` も検索します。Windows のパスを明示した場合や、Windows でログアウト中または取得に失敗した場合は WSL に切り替えません。

## データの取得と更新

Rust バックエンドは60秒ごとに標準入出力を通じて Codex App Server に接続します。`account/rateLimits/read` の Codex 枠から10,080分（週間枠がない場合は43,200分）の制限を読み取り、同じ応答の `rateLimitResetCredits` から利用可能なリセットの情報を取得します。更新に失敗すると、最後に取得できた値と時刻を保持し、次の周期で再試行します。

Claude は独立した60秒周期で、Claude Code の実験的な stream-json 制御リクエスト `get_usage` を呼び出します。Claude Code 2.1.347 で動作を確認しています。`five_hour` と `seven_day` を読み取る際に、モデルへのプロンプト送信やセッション保存は行いません。認証は各サービスの CLI が処理し、Quota Ring は使用量をメモリに保持します。

プロバイダーのインターフェースと Codex の実装は `src-tauri/src/provider.rs`、Claude の実装は `src-tauri/src/claude.rs` にあります。Explorer がタスクバーを再作成すると、TaskbarWindowController がウィジェットを再表示します。

## 開発環境

Windows 11 x64、WebView2、Node.js LTS、Rust 安定版の MSVC ツールチェーン、Visual Studio C++ Build Tools、Windows SDK が必要です。プロジェクトのルートで実行してください。

```powershell
npm ci
npm run native
npm run tauri -- dev
```

## テストとリリースビルド

```powershell
npm test
npm run build
cargo test --release --manifest-path src-tauri/Cargo.toml
cargo test --release --manifest-path src-tauri/Cargo.toml reads_windows_account -- --ignored --nocapture
npm run tauri -- build
```

開発時とリリースビルド時に `npm run native` が自動で実行され、Cargo.lock で固定された Deskband11Lib の DLL がコピーされます。`reads_windows_account` の実行には Windows 版 Codex へのログインが必要です。

[Codex App Server](https://developers.openai.com/codex/app-server/) · [Deskband11Lib](https://github.com/airtaxi/Deskband11Lib)

[ホームページ](https://www.xinu.pe.kr) · [MIT License](LICENSE)
