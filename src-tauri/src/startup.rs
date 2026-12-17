use std::{ffi::OsString, io};
use winreg::{enums::*, RegKey};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const SETTINGS: &str = r"Software\Quota Ring\Preferences";
const NAME: &str = "Quota Ring";

fn optional<T>(result: io::Result<T>) -> io::Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err),
    }
}

fn enabled(user: &RegKey) -> io::Result<bool> {
    let command = optional(
        user.open_subkey(RUN)
            .and_then(|key| key.get_value::<OsString, _>(NAME)),
    )?;
    if command.is_none_or(|value| value.is_empty()) {
        return Ok(false);
    }
    let approval = optional(
        user.open_subkey(APPROVED)
            .and_then(|key| key.get_raw_value(NAME)),
    )?;
    Ok(!approval.is_some_and(|value| matches!(value.bytes.first(), Some(3 | 7))))
}

fn configure(user: &RegKey, start: bool) -> io::Result<bool> {
    let (run, _) = user.create_subkey(RUN)?;
    let (settings, _) = user.create_subkey(SETTINGS)?;
    if start {
        let mut command = OsString::from("\"");
        command.push(std::env::current_exe()?);
        command.push("\"");
        run.set_value(NAME, &command)?;
        // An explicit opt-in also clears any previous per-user Startup apps override.
        if let Some(key) = optional(user.open_subkey_with_flags(APPROVED, KEY_SET_VALUE))? {
            optional(key.delete_value(NAME))?;
        }
    } else {
        optional(run.delete_value(NAME))?;
    }
    settings.set_value("StartAtLogin", &u32::from(start))?;
    enabled(user)
}

#[tauri::command]
pub fn start_at_login() -> Result<bool, String> {
    enabled(&RegKey::predef(HKEY_CURRENT_USER)).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_start_at_login(enabled: bool) -> Result<bool, String> {
    configure(&RegKey::predef(HKEY_CURRENT_USER), enabled).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opt_in_and_out_respect_windows_startup_state() -> io::Result<()> {
        let user = RegKey::predef(HKEY_CURRENT_USER);
        let path = format!(r"Software\Quota Ring\Test-{}", std::process::id());
        let (root, _) = user.create_subkey(&path)?;
        let result = (|| -> io::Result<()> {
            assert!(!enabled(&root)?);
            assert!(configure(&root, true)?);
            let (approval, _) = root.create_subkey(APPROVED)?;
            approval.set_raw_value(
                NAME,
                &winreg::RegValue {
                    vtype: REG_BINARY,
                    bytes: vec![3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0].into(),
                },
            )?;
            assert!(!enabled(&root)?);
            assert!(configure(&root, true)?);
            assert!(!configure(&root, false)?);
            assert_eq!(
                root.open_subkey(SETTINGS)?
                    .get_value::<u32, _>("StartAtLogin")?,
                0
            );
            Ok(())
        })();
        drop(root);
        user.delete_subkey_all(path)?;
        result
    }
}
