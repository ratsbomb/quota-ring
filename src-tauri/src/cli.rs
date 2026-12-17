use crate::locale::text;
use std::path::PathBuf;
use tokio::process::Command;

pub const HIDDEN: u32 = 0x08000000;

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    #[default]
    Auto,
    Windows,
    Wsl,
}

const SETTINGS: &str = r"Software\Quota Ring\Preferences";

impl Source {
    pub fn load(name: &str) -> Self {
        let value = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
            .open_subkey(SETTINGS)
            .and_then(|key| key.get_value::<String, _>(name));
        match value.as_deref() {
            Ok("windows") => Self::Windows,
            Ok("wsl") => Self::Wsl,
            _ => Self::Auto,
        }
    }

    pub fn save(self, name: &str) -> std::io::Result<()> {
        let (key, _) =
            winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).create_subkey(SETTINGS)?;
        let value = match self {
            Self::Auto => "auto",
            Self::Windows => "windows",
            Self::Wsl => "wsl",
        };
        key.set_value(name, &value)
    }
}

pub fn command(source: Source, native: Option<PathBuf>, name: &str) -> Result<Command, String> {
    // Only discovery can trigger fallback. Never switch accounts after a CLI error.
    if let Some(path) = native.filter(|_| source != Source::Wsl) {
        return Ok(Command::new(path));
    }
    if source == Source::Windows {
        return Err(format!(
            "{name} · {}",
            text("Windows CLI를 찾을 수 없습니다.", "Windows CLI not found.")
        ));
    }
    // Windows also ships a wsl.exe installation stub on machines without WSL.
    let distribution = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Lxss")
        .and_then(|key| key.get_value::<String, _>("DefaultDistribution"))
        .unwrap_or_default();
    let launcher = std::env::var_os("SystemRoot")
        .map(|root| PathBuf::from(root).join("System32/wsl.exe"))
        .filter(|path| !distribution.is_empty() && path.is_absolute() && path.is_file())
        .ok_or_else(|| {
            format!(
                "{name} · {}",
                text(
                    "WSL 기본 배포판과 실행 파일을 확인하세요.",
                    "Check the WSL launcher and default distribution.",
                )
            )
        })?;
    Ok(wsl_command(launcher, name))
}

fn wsl_command(launcher: PathBuf, name: &str) -> Command {
    // Non-interactive shells skip login profiles. Pass all arguments separately,
    // including Claude's empty --tools and --setting-sources values.
    let mut cmd = Command::new(launcher);
    cmd.args([
        "--cd",
        "/",
        "--exec",
        "/bin/sh",
        "-c",
        r#"export PATH="$HOME/.local/bin:$HOME/.npm-global/bin:$HOME/.local/share/mise/shims:$PATH"; exec "$@""#,
        "quota-ring",
        name,
    ]);
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_path_takes_priority() {
        let path = PathBuf::from(r"C:\Program Files\Codex\codex.exe");
        let cmd = command(Source::Auto, Some(path.clone()), "codex").unwrap();
        assert_eq!(cmd.as_std().get_program(), path.as_os_str());
        assert_eq!(cmd.as_std().get_args().len(), 0);
    }

    #[test]
    fn windows_only_never_launches_wsl() {
        assert!(command(Source::Windows, None, "codex").is_err());
    }

    #[test]
    fn wsl_forwards_cli_and_empty_arguments() {
        let mut cmd = wsl_command("wsl.exe".into(), "claude");
        cmd.args(["--tools", ""]);
        let args: Vec<_> = cmd.as_std().get_args().collect();
        assert_eq!(&args[..5], ["--cd", "/", "--exec", "/bin/sh", "-c"]);
        assert_eq!(&args[6..], ["quota-ring", "claude", "--tools", ""]);
    }
}
