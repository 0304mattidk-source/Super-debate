use reqwest::Client;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf, process::Command, time::Duration};
use crate::storage;

const RELEASES_URL: &str = "https://api.github.com/repos/0304mattidk-source/Super-debate/releases/latest";
const INSTALLER_NAME: &str = "SuperDebate-Setup.exe";
const CHECKSUM_NAME: &str = "SuperDebate-Setup.exe.sha256";

#[derive(Debug, Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Deserialize)]
struct ReleaseAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Clone, Debug)]
pub struct UpdateInfo {
    pub version: String,
    pub notes: String,
    pub installer_url: String,
    pub checksum_url: String,
}

pub async fn check(client: &Client) -> Result<Option<UpdateInfo>, String> {
    let response = client.get(RELEASES_URL).send().await.map_err(|error| error.to_string())?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !response.status().is_success() {
        return Err(format!("GitHub kunne ikke kontrollere opdateringer (HTTP {}).", response.status()));
    }
    let release: Release = response.json().await.map_err(|error| error.to_string())?;
    let latest = release.tag_name.trim_start_matches('v');
    let current = env!("CARGO_PKG_VERSION");
    let latest_version = semver::Version::parse(latest).map_err(|error| format!("Ugyldigt versionsnummer i release: {error}"))?;
    let current_version = semver::Version::parse(current).map_err(|error| error.to_string())?;
    if latest_version <= current_version {
        return Ok(None);
    }
    let installer_url = release.assets.iter().find(|asset| asset.name == INSTALLER_NAME)
        .map(|asset| asset.browser_download_url.clone())
        .ok_or_else(|| "Den nye release mangler Windows-installationsfilen.".to_owned())?;
    let checksum_url = release.assets.iter().find(|asset| asset.name == CHECKSUM_NAME)
        .map(|asset| asset.browser_download_url.clone())
        .ok_or_else(|| "Den nye release mangler SHA-256-kontrolfilen.".to_owned())?;
    Ok(Some(UpdateInfo {
        version: latest_version.to_string(),
        notes: release.body,
        installer_url,
        checksum_url,
    }))
}

pub async fn download_and_install(info: &UpdateInfo) -> Result<PathBuf, String> {
    // Installationsfiler kan være store; brug en separat, længere timeout end chat-API'et.
    let client = Client::builder()
        .user_agent(concat!("SuperDebate/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(300))
        .build()
        .map_err(|error| error.to_string())?;
    let (installer, checksum) = tokio::try_join!(
        async { client.get(&info.installer_url).send().await.map_err(|error| error.to_string())?.error_for_status().map_err(|error| error.to_string())?.bytes().await.map_err(|error| error.to_string()) },
        async { client.get(&info.checksum_url).send().await.map_err(|error| error.to_string())?.error_for_status().map_err(|error| error.to_string())?.text().await.map_err(|error| error.to_string()) },
    )?;
    let expected = checksum.split_whitespace().next().unwrap_or_default().to_ascii_lowercase();
    let actual = hex::encode(Sha256::digest(&installer));
    if expected.len() != 64 || expected != actual {
        return Err("Opdateringen bestod ikke SHA-256-kontrollen. Installationen blev afbrudt.".to_owned());
    }

    let path = std::env::temp_dir().join(format!("SuperDebate-Update-{}.exe", info.version));
    fs::write(&path, installer).map_err(|error| error.to_string())?;
    storage::save_pending_update(&info.version, &info.notes)?;
    if let Err(error) = Command::new(&path)
        .args(["/VERYSILENT", "/NORESTART", "/CLOSEAPPLICATIONS"])
        .spawn()
    {
        storage::clear_pending_update();
        return Err(format!("Installationsprogrammet kunne ikke startes: {error}"));
    }
    Ok(path)
}
