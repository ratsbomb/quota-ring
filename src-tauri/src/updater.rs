use reqwest::Client;
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{io::Write, process::Command, time::Duration};
use tokio::sync::Mutex;

const API: &str = "https://api.github.com/repos/xinu-labs/quota-ring/releases/latest";
const ASSET: &str = "Quota-Ring_x64-setup.exe";
const MAX_SIZE: u64 = 64 * 1024 * 1024;
type Result<T> = std::result::Result<T, String>;

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    digest: Option<String>,
}

struct Offer {
    tag: String,
    size: u64,
    digest: String,
}

#[derive(Default)]
pub struct Updates(Mutex<Option<Offer>>);

fn select(release: Release, installed: &Version) -> Result<Option<Offer>> {
    let tag = release.tag_name;
    let version = Version::parse(tag.trim_start_matches('v')).map_err(|_| "Invalid tag")?;
    if release.draft
        || release.prerelease
        || !version.pre.is_empty()
        || !version.build.is_empty()
        || tag != format!("v{version}")
    {
        return Err("Invalid release".into());
    }
    if version <= *installed {
        return Ok(None);
    }
    let asset = release
        .assets
        .into_iter()
        .find(|a| a.name == ASSET && (1..=MAX_SIZE).contains(&a.size))
        .ok_or("Missing x64 installer")?;
    let digest = asset
        .digest
        .as_deref()
        .and_then(|s| s.strip_prefix("sha256:"))
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("Missing SHA-256")?
        .to_ascii_lowercase();
    Ok(Some(Offer {
        tag,
        size: asset.size,
        digest,
    }))
}

fn client() -> Result<Client> {
    Client::builder()
        .https_only(true)
        .user_agent(concat!("Quota-Ring/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|e| e.to_string())
}

async fn latest() -> Result<Release> {
    client()?
        .get(API)
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn check_update(
    app: tauri::AppHandle,
    updates: tauri::State<'_, Updates>,
) -> Result<Option<String>> {
    let mut pending = updates.0.try_lock().map_err(|_| "Busy")?;
    *pending = None;
    *pending = select(latest().await?, &app.package_info().version)?;
    Ok(pending.as_ref().map(|o| o.tag.clone()))
}

fn verify(offer: &Offer, size: u64, hash: Sha256) -> Result<()> {
    if size != offer.size
        || hash
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
            != offer.digest
    {
        return Err("Installer verification failed".into());
    }
    Ok(())
}

async fn download(offer: &Offer) -> Result<tempfile::TempPath> {
    let url = format!(
        "https://github.com/xinu-labs/quota-ring/releases/download/{}/{ASSET}",
        offer.tag
    );
    let mut response = client()?
        .get(url)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|_| "Download failed")?;
    let mut file = tempfile::Builder::new()
        .prefix("Quota-Ring-")
        .suffix(".exe")
        .tempfile()
        .map_err(|e| e.to_string())?;
    let mut hash = Sha256::new();
    let mut size = 0;
    while let Some(chunk) = response.chunk().await.map_err(|_| "Download interrupted")? {
        size += chunk.len() as u64;
        if size > offer.size {
            return Err("Unexpected size".into());
        }
        file.write_all(&chunk).map_err(|e| e.to_string())?;
        hash.update(&chunk);
    }
    verify(offer, size, hash)?;
    Ok(file.into_temp_path())
}

#[tauri::command]
pub async fn install_update(
    app: tauri::AppHandle,
    updates: tauri::State<'_, Updates>,
    tag: String,
) -> Result<()> {
    // Only install the asset approved by the last check. The webview supplies no URL or digest.
    let mut pending = updates.0.try_lock().map_err(|_| "Busy")?;
    let offer = pending
        .as_ref()
        .filter(|o| o.tag == tag)
        .ok_or("Check again")?;
    let installer = download(offer).await?;
    Command::new(&installer)
        .args(["/P", "/UPDATE", "/R"])
        .spawn()
        .map_err(|e| e.to_string())?;
    *pending = None;
    app.exit(0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn release(tag: &str) -> Release {
        Release {
            tag_name: tag.into(),
            draft: false,
            prerelease: false,
            assets: vec![Asset {
                name: ASSET.into(),
                size: 3,
                digest: Some(
                    "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
                        .into(),
                ),
            }],
        }
    }

    #[test]
    fn only_new_stable_versions() {
        let current = Version::new(0, 1, 9);
        for tag in ["v0.1.9", "v0.1.8"] {
            assert!(select(release(tag), &current).unwrap().is_none());
        }
        for tag in ["v0.1.10-beta", "v0.1.10/other", "vv0.1.10"] {
            assert!(select(release(tag), &current).is_err());
        }
        assert!(select(release("v0.1.10"), &current).unwrap().is_some());
    }

    #[test]
    fn requires_matching_installer_and_digest() {
        let current = Version::new(0, 1, 0);
        let mut r = release("v0.1.1");
        r.assets[0].name = "different.exe".into();
        assert!(select(r, &current).is_err());
        let mut r = release("v0.1.1");
        r.assets[0].digest = None;
        assert!(select(r, &current).is_err());
        let offer = select(release("v0.1.1"), &current).unwrap().unwrap();
        assert!(verify(&offer, 3, Sha256::new_with_prefix(b"abc")).is_ok());
        assert!(verify(&offer, 3, Sha256::new_with_prefix(b"abd")).is_err());
        assert!(verify(&offer, 2, Sha256::new_with_prefix(b"ab")).is_err());
    }

    #[tokio::test]
    #[ignore = "downloads the public release without running it"]
    async fn live_download() {
        let offer = select(latest().await.unwrap(), &Version::new(0, 0, 0))
            .unwrap()
            .unwrap();
        let file = download(&offer).await.unwrap();
        println!(
            "Verified {} ({} bytes)",
            offer.tag,
            file.metadata().unwrap().len()
        );
    }
}
