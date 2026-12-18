use crate::{
    cli::{self, Source, HIDDEN},
    locale::text,
    provider::{Provider, QuotaWindow, Usage},
};
use serde_json::{json, Value};
use std::{path::PathBuf, process::Stdio, time::Duration};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines},
    process::{ChildStdin, ChildStdout, Command},
    time::timeout,
};

pub struct Claude;

fn command(source: Source) -> Result<Command, String> {
    if source == Source::Wsl {
        return cli::command(source, None, "claude");
    }
    if let Some(path) = std::env::var_os("CLAUDE_CLI_PATH").map(PathBuf::from) {
        if !path.is_absolute() || !path.is_file() {
            return Err(text("CLAUDE_CLI_PATH를 확인하세요.", "Check CLAUDE_CLI_PATH.").into());
        }
        return cli::command(source, Some(path), "claude");
    }
    let native =
        std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join(".local/bin/claude.exe"));
    let path_cli = std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .map(|p| p.join("claude.exe"))
            .find(|p| p.is_absolute() && p.is_file())
    });
    // Explorer can still have its old PATH immediately after a WinGet install.
    let winget = std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p)
        .join("Microsoft/WinGet/Packages/Anthropic.ClaudeCode_Microsoft.Winget.Source_8wekyb3d8bbwe/claude.exe"));
    let path = [native, path_cli, winget]
        .into_iter()
        .flatten()
        .find(|p| p.is_absolute() && p.is_file());
    cli::command(source, path, "claude")
}

fn window(value: &Value) -> Option<QuotaWindow> {
    let percent = value["utilization"]
        .as_f64()
        .filter(|n| (0.0..=100.0).contains(n))?;
    let resets_at = value["resets_at"]
        .as_str()
        .and_then(|s| OffsetDateTime::parse(s, &Rfc3339).ok())
        .map(|d| d.unix_timestamp());
    Some(QuotaWindow { percent, resets_at })
}

fn usage(result: &Value) -> Result<Usage, String> {
    let weekly = window(&result["rate_limits"]["seven_day"])
        .filter(|_| result["rate_limits_available"] == true)
        .ok_or_else(|| {
            text(
                "claude auth login으로 구독 계정에 로그인하세요.",
                "Weekly quota unavailable. Sign in to a subscription with claude auth login.",
            )
            .to_string()
        })?;
    Ok(Usage {
        window_days: 7,
        percent: weekly.percent,
        resets_at: weekly.resets_at,
        reset_credits: None,
        short_window: window(&result["rate_limits"]["five_hour"]),
    })
}

async fn request(
    input: &mut ChildStdin,
    lines: &mut Lines<BufReader<ChildStdout>>,
    id: &str,
    request: Value,
) -> Result<Value, String> {
    let error = text(
        "Windows 또는 WSL의 Claude Code 설치와 로그인을 확인하세요.",
        "Check Claude Code installation and sign-in on Windows or WSL.",
    );
    let msg = json!({"type":"control_request","request_id":id,"request":request});
    input
        .write_all(format!("{msg}\n").as_bytes())
        .await
        .map_err(|_| error)?;
    while let Some(line) = lines.next_line().await.map_err(|_| error)? {
        let msg: Value = serde_json::from_str(&line).map_err(|_| error)?;
        let response = &msg["response"];
        if msg["type"] == "control_response" && response["request_id"] == id {
            return if response["subtype"] == "success" {
                Ok(response["response"].clone())
            } else {
                Err(text(
                    "Claude Code 사용량 요청 실패 · 로그인 상태와 버전을 확인하세요.",
                    "Claude usage request failed. Check sign-in and CLI version.",
                )
                .into())
            };
        }
    }
    Err(error.into())
}

impl Provider for Claude {
    async fn signed_in(&self, source: Source) -> Option<bool> {
        let output = timeout(
            Duration::from_secs(10),
            command(source)
                .ok()?
                .args(["auth", "status", "--json"])
                .creation_flags(HIDDEN)
                .kill_on_drop(true)
                .output(),
        )
        .await
        .ok()?
        .ok()?;
        serde_json::from_slice::<Value>(&output.stdout).ok()?["loggedIn"].as_bool()
    }
    async fn read(&self, source: Source) -> Result<Usage, String> {
        timeout(Duration::from_secs(40), async {
            let mut cmd = command(source)?;
            let mut child = cmd
                .creation_flags(HIDDEN)
                .current_dir(std::env::temp_dir())
                .args([
                    "-p",
                    "--input-format",
                    "stream-json",
                    "--output-format",
                    "stream-json",
                    "--verbose",
                    "--no-session-persistence",
                    "--strict-mcp-config",
                    "--setting-sources",
                    "",
                    "--tools",
                    "",
                ])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .kill_on_drop(true)
                .spawn()
                .map_err(|_| {
                    text(
                        "Claude Code를 실행할 수 없습니다.",
                        "Cannot start Claude Code.",
                    )
                })?;
            let mut input = child.stdin.take().unwrap();
            let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
            request(
                &mut input,
                &mut lines,
                "init",
                json!({"subtype":"initialize"}),
            )
            .await?;
            let result = request(
                &mut input,
                &mut lines,
                "quota",
                json!({"subtype":"get_usage","skip_behaviors":true}),
            )
            .await?;
            drop(input);
            let _ = timeout(Duration::from_secs(2), child.wait()).await;
            usage(&result)
        })
        .await
        .map_err(|_| {
            text(
                "Claude Code 응답 시간이 초과되었습니다.",
                "Claude Code timed out.",
            )
        })?
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_windows_and_reset_time() {
        let v = json!({"rate_limits_available":true,"rate_limits":{"seven_day":{"utilization":38,"resets_at":"2026-12-17T05:00:00.2+00:00"},"five_hour":{"utilization":2}}});
        let u = usage(&v).unwrap();
        assert_eq!(u.percent, 38.0);
        assert_eq!(u.resets_at, Some(1797483600));
        assert_eq!(u.short_window.unwrap().percent, 2.);
    }
    #[test]
    fn rejects_missing_or_invalid_quota() {
        assert!(usage(&json!({"rate_limits_available":false})).is_err());
        assert!(window(&json!({"utilization":101})).is_none());
    }
}
