use crate::{
    cli::{self, Source, HIDDEN},
    locale::text,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{path::PathBuf, process::Stdio, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{ChildStdin, ChildStdout, Command},
    time::timeout,
};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    pub reset_credits: Option<ResetCredits>,
    pub window_days: u32,
    pub short_window: Option<QuotaWindow>,
    pub percent: f64,
    pub resets_at: Option<i64>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotaWindow {
    pub percent: f64,
    pub resets_at: Option<i64>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResetCredits {
    available_count: u64,
    credits: Vec<ResetCredit>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ResetCredit {
    reset_type: String,
    title: Option<String>,
    expires_at: Option<i64>,
}

fn reset_credits(summary: &Value) -> Option<ResetCredits> {
    // The server may return a count without details or cap the list.
    let available_count = summary["availableCount"].as_u64()?;
    let credits = summary["credits"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|row| row["status"] == "available" && row.get("expiresAt").is_some())
        .filter_map(|row| serde_json::from_value::<ResetCredit>(row.clone()).ok())
        .take(available_count as usize)
        .collect();
    Some(ResetCredits {
        available_count,
        credits,
    })
}

pub trait Provider {
    async fn read(&self, source: Source) -> Result<Usage, String>;
    // None means the CLI could not confirm either state.
    async fn signed_in(&self, source: Source) -> Option<bool>;
}
pub struct Codex;

async fn command(source: Source) -> Result<Command, String> {
    if source == Source::Wsl {
        return cli::command(source, None, "codex");
    }
    if let Some(path) = std::env::var_os("CODEX_CLI_PATH") {
        return cli::command(source, Some(path.into()), "codex");
    }
    cli::command(source, windows_executable().await, "codex")
}

async fn windows_executable() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .map(|p| p.join("codex.exe"))
            .find(|p| p.is_absolute() && p.is_file())
    }) {
        return Some(path);
    }
    let output = Command::new("powershell.exe").creation_flags(HIDDEN).kill_on_drop(true)
        .args(["-NoProfile","-NonInteractive","-Command","[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false); (Get-AppxPackage OpenAI.Codex).InstallLocation"])
        .output().await.ok()?;
    let base = String::from_utf8_lossy(&output.stdout);
    let path = PathBuf::from(base.trim()).join("app/resources/codex.exe");
    (path.is_absolute() && path.is_file()).then_some(path)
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
                            "Codex 로그인 상태를 확인하세요.",
                            "Check your Codex sign-in."
                        )
                    )
                });
            }
        }
        Err(text(
            "Codex 연결 종료 · Windows 또는 WSL 설치를 확인하세요.",
            "Codex disconnected. Check the Windows or WSL installation.",
        )
        .into())
    }
}
fn codex_quota(result: &Value) -> Result<Usage, String> {
    let bucket = result
        .pointer("/rateLimitsByLimitId/codex")
        .unwrap_or(&result["rateLimits"]);
    let find_window = |minutes: u64| {
        [&bucket["primary"], &bucket["secondary"]]
            .into_iter()
            .find_map(|window| {
                if window["windowDurationMins"].as_u64() != Some(minutes) {
                    return None;
                }
                let percent = window["usedPercent"]
                    .as_f64()
                    .filter(|p| (0.0..=100.0).contains(p))?;
                Some(QuotaWindow {
                    percent,
                    resets_at: window["resetsAt"].as_i64().filter(|&t| t > 0),
                })
            })
    };
    for window_days in [7, 30] {
        if let Some(window) = find_window(u64::from(window_days) * 1440) {
            return Ok(Usage {
                reset_credits: reset_credits(&result["rateLimitResetCredits"]),
                window_days,
                percent: window.percent,
                resets_at: window.resets_at,
                short_window: find_window(300),
            });
        }
    }
    Err(text(
        "계정 응답에 주간 또는 30일 한도가 없습니다.",
        "No weekly or 30-day quota was returned.",
    )
    .into())
}
impl Provider for Codex {
    async fn signed_in(&self, source: Source) -> Option<bool> {
        let output = timeout(Duration::from_secs(10), async {
            command(source)
                .await
                .ok()?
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
    async fn read(&self, source: Source) -> Result<Usage, String> {
        timeout(Duration::from_secs(40), async {
            let mut child = command(source).await?.arg("app-server").creation_flags(HIDDEN)
                .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true)
                .spawn().map_err(|_| text("Codex를 실행할 수 없습니다.", "Could not start Codex."))?;
            let mut rpc = Rpc { input: child.stdin.take().unwrap(), output: BufReader::new(child.stdout.take().unwrap()).lines() };
            rpc.request(1,"initialize",json!({"clientInfo":{"name":"quota_ring","version":env!("CARGO_PKG_VERSION")},"capabilities":{"experimentalApi":true}})).await?;
            rpc.send(json!({"method":"initialized"})).await?;
            codex_quota(&rpc.request(2,"account/rateLimits/read",Value::Null).await?)
        }).await.map_err(|_| text("Codex 응답 시간이 초과되었습니다.", "Codex timed out."))?
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn separates_reset_times_in_either_order() {
        let short = json!({"usedPercent":99,"windowDurationMins":300,"resetsAt":456});
        for (minutes, days) in [(10080, 7), (43200, 30)] {
            let long = json!({"usedPercent":7,"windowDurationMins":minutes,"resetsAt":123});
            for (primary, secondary) in [(&short, &long), (&long, &short)] {
                let v = json!({"rateLimitsByLimitId":{"codex":{"primary":primary,"secondary":secondary}}});
                let usage = codex_quota(&v).unwrap();
                assert_eq!(
                    (usage.percent, usage.resets_at, usage.window_days),
                    (7.0, Some(123), days)
                );
                let five = usage.short_window.unwrap();
                assert_eq!((five.percent, five.resets_at), (99.0, Some(456)));
            }
        }
    }

    #[test]
    fn accepts_legacy_primary_week() {
        let usage = codex_quota(
            &json!({"rateLimits":{"primary":{"usedPercent":0,"windowDurationMins":10080}}}),
        )
        .unwrap();
        assert_eq!(
            (usage.percent, usage.resets_at, usage.window_days),
            (0.0, None, 7)
        );
        assert!(usage.short_window.is_none());
    }

    #[test]
    fn prefers_weekly_but_accepts_thirty_days() {
        let mut v = json!({"rateLimits":{"primary":{"usedPercent":25,"windowDurationMins":43200}}});
        assert_eq!(codex_quota(&v).unwrap().window_days, 30);
        v["rateLimits"]["secondary"] = json!({"usedPercent":5,"windowDurationMins":10080});
        let usage = codex_quota(&v).unwrap();
        assert_eq!((usage.percent, usage.window_days), (5.0, 7));
        assert!(usage.short_window.is_none());
    }
    #[test]
    fn distinguishes_unknown_empty_and_partial_reset_credits() {
        assert!(reset_credits(&Value::Null).is_none());
        let empty = reset_credits(&json!({"availableCount":0,"credits":[]})).unwrap();
        assert_eq!(empty.available_count, 0);
        let count = reset_credits(&json!({"availableCount":2,"credits":null})).unwrap();
        assert_eq!(count.available_count, 2);
        assert!(count.credits.is_empty());
        let quota = codex_quota(&json!({
            "rateLimits":{"primary":{"usedPercent":10,"windowDurationMins":10080,"resetsAt":123}},
            "rateLimitResetCredits":{"availableCount":3,"credits":[
                {"status":"redeemed","resetType":"codexRateLimits","expiresAt":456},
                {"id":"private","status":"available","resetType":"codexRateLimits","title":"Full reset","expiresAt":999},
                {"status":"available","resetType":"unknown","expiresAt":null}
            ]}
        })).unwrap();
        let credits = serde_json::to_value(quota).unwrap()["resetCredits"].clone();
        assert_eq!(
            credits,
            json!({"availableCount":3,"credits":[
                {"resetType":"codexRateLimits","title":"Full reset","expiresAt":999},
                {"resetType":"unknown","title":null,"expiresAt":null}
            ]})
        );
    }

    #[test]
    fn rejects_missing_quota() {
        assert!(codex_quota(&json!({})).is_err());
    }
}

#[cfg(test)]
mod live_tests {
    use super::*;
    #[test]
    #[ignore = "requires a logged-in Codex account and network"]
    fn reads_wsl_account() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        assert_eq!(runtime.block_on(Codex.signed_in(Source::Wsl)), Some(true));
        let usage = runtime
            .block_on(Codex.read(Source::Wsl))
            .expect("WSL Codex usage");
        println!("WSL Codex window: {} days", usage.window_days);
    }

    #[test]
    #[ignore = "requires a logged-in Windows Codex account and network"]
    fn reads_windows_account() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let result = runtime
            .block_on(Codex.read(Source::Windows))
            .expect("Codex usage");
        println!(
            "Reset credits: {}",
            serde_json::to_string(&result.reset_credits).unwrap()
        );
        println!(
            "days={}, long reset={:?}, five-hour reset={:?}",
            result.window_days,
            result.resets_at,
            result.short_window.and_then(|w| w.resets_at)
        );
    }
}
