use crate::locale::text;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{path::PathBuf, process::Stdio, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{ChildStdin, ChildStdout, Command},
    time::timeout,
};

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Day {
    start_date: String,
    tokens: u64,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    pub short_window: Option<QuotaWindow>,
    pub percent: f64,
    pub resets_at: Option<i64>,
    pub daily: Option<Vec<Day>>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotaWindow {
    pub percent: f64,
    pub resets_at: Option<i64>,
}

pub trait Provider {
    async fn read(&self) -> Result<Usage, String>;
    // None means the CLI could not confirm either state.
    async fn signed_in(&self) -> Option<bool>;
}
pub struct Codex;

const HIDDEN: u32 = 0x08000000;
async fn executable() -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os("CODEX_CLI_PATH") {
        return Ok(path.into());
    }
    if let Some(path) = std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .map(|p| p.join("codex.exe"))
            .find(|p| p.is_absolute() && p.is_file())
    }) {
        return Ok(path);
    }
    let output = Command::new("powershell.exe").creation_flags(HIDDEN).kill_on_drop(true)
        .args(["-NoProfile","-NonInteractive","-Command","[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false); (Get-AppxPackage OpenAI.Codex).InstallLocation"])
        .output().await.map_err(|_| text("Windows Codex 경로를 확인할 수 없습니다.", "Cannot locate Windows Codex."))?;
    let base = String::from_utf8_lossy(&output.stdout);
    let path = PathBuf::from(base.trim()).join("app/resources/codex.exe");
    if path.is_absolute() && path.is_file() {
        Ok(path)
    } else {
        Err(text(
            "Windows Codex CLI를 찾을 수 없습니다. CODEX_CLI_PATH를 확인하세요.",
            "Windows Codex CLI was not found. Check CODEX_CLI_PATH.",
        )
        .into())
    }
}

struct Rpc {
    input: ChildStdin,
    output: tokio::io::Lines<BufReader<ChildStdout>>,
}
impl Rpc {
    async fn send(&mut self, message: Value) -> Result<(), String> {
        self.input
            .write_all(format!("{message}\n").as_bytes())
            .await
            .map_err(|_| text("Codex 연결이 끊겼습니다.", "Codex disconnected.").to_string())
    }
    async fn request(&mut self, id: u32, method: &str, params: Value) -> Result<Value, String> {
        self.send(json!({"id":id,"method":method,"params":params}))
            .await?;
        while let Some(line) = self
            .output
            .next_line()
            .await
            .map_err(|_| text("Codex 응답 읽기 실패", "Could not read the Codex response."))?
        {
            let msg: Value = serde_json::from_str(&line)
                .map_err(|_| text("Codex 응답 형식 오류", "Invalid Codex response."))?;
            if msg.get("id") == Some(&json!(id)) && msg.get("method").is_none() {
                return msg.get("result").cloned().ok_or_else(|| {
                    format!(
                        "{method} · {}",
                        text(
                            "Windows Codex 로그인 상태를 확인하세요.",
                            "Check your Windows Codex sign-in."
                        )
                    )
                });
            }
        }
        Err(text(
            "Codex 연결이 종료되었습니다.",
            "Codex closed the connection.",
        )
        .into())
    }
}
fn weekly(result: &Value) -> Result<(f64, Option<i64>), String> {
    let bucket = result
        .pointer("/rateLimitsByLimitId/codex")
        .unwrap_or(&result["rateLimits"]);
    for window in [&bucket["primary"], &bucket["secondary"]] {
        if window["windowDurationMins"].as_i64() == Some(10080) {
            if let Some(percent) = window["usedPercent"]
                .as_f64()
                .filter(|p| (0.0..=100.0).contains(p))
            {
                return Ok((percent, window["resetsAt"].as_i64()));
            }
        }
    }
    Err(text(
        "계정 응답에 주간 한도가 없습니다.",
        "No weekly quota was returned.",
    )
    .into())
}
impl Provider for Codex {
    async fn signed_in(&self) -> Option<bool> {
        let output = timeout(Duration::from_secs(10), async {
            Command::new(executable().await.ok()?)
                .args(["login", "status"])
                .creation_flags(HIDDEN)
                .kill_on_drop(true)
                .output()
                .await
                .ok()
        })
        .await
        .ok()??;
        if output.status.success() {
            return Some(true);
        }
        [output.stderr, output.stdout]
            .iter()
            .any(|stream| {
                String::from_utf8_lossy(stream)
                    .lines()
                    .any(|line| line.trim().eq_ignore_ascii_case("Not logged in"))
            })
            .then_some(false)
    }
    async fn read(&self) -> Result<Usage, String> {
        timeout(Duration::from_secs(40), async {
            let mut child = Command::new(executable().await?).arg("app-server").creation_flags(HIDDEN)
                .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true)
                .spawn().map_err(|_| text("Windows Codex를 실행할 수 없습니다.", "Could not start Windows Codex."))?;
            let mut rpc = Rpc { input: child.stdin.take().unwrap(), output: BufReader::new(child.stdout.take().unwrap()).lines() };
            rpc.request(1,"initialize",json!({"clientInfo":{"name":"quota_ring","version":env!("CARGO_PKG_VERSION")},"capabilities":{"experimentalApi":true}})).await?;
            rpc.send(json!({"method":"initialized"})).await?;
            let (percent,resets_at) = weekly(&rpc.request(2,"account/rateLimits/read",Value::Null).await?)?;
            let daily = timeout(Duration::from_secs(8), rpc.request(3,"account/usage/read",Value::Null)).await.ok().and_then(Result::ok)
                .and_then(|v| serde_json::from_value::<Vec<Day>>(v["dailyUsageBuckets"].clone()).ok());
            Ok(Usage { percent, resets_at, daily, short_window: None })
        }).await.map_err(|_| text("Windows Codex 응답 시간이 초과되었습니다.", "Windows Codex timed out."))?
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selects_weekly_codex_bucket() {
        let v = json!({"rateLimitsByLimitId":{"codex":{"primary":{"usedPercent":99,"windowDurationMins":300},"secondary":{"usedPercent":7,"windowDurationMins":10080,"resetsAt":123}}}});
        assert_eq!(weekly(&v).unwrap(), (7.0, Some(123)));
    }
    #[test]
    fn accepts_legacy_primary_week() {
        assert_eq!(
            weekly(&json!({"rateLimits":{"primary":{"usedPercent":0,"windowDurationMins":10080}}}))
                .unwrap(),
            (0.0, None)
        );
    }
    #[test]
    fn rejects_missing_week() {
        assert!(weekly(&json!({})).is_err());
    }
}

#[cfg(test)]
mod live_tests {
    use super::*;
    #[test]
    #[ignore = "requires a logged-in Windows Codex account and network"]
    fn reads_windows_account() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let result = runtime.block_on(Codex.read()).expect("Windows Codex usage");
        println!(
            "weekly={}%, daily buckets={:?}",
            result.percent,
            result.daily.as_ref().map(Vec::len)
        );
    }
}
