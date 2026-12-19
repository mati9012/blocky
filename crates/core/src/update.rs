use std::path::Path;

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::servers::{Error, Sources, USER_AGENT};

pub const REPOSITORY: &str = "mati9012/blocky";
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Deserialize)]
pub struct Release {
    #[serde(rename = "tag_name")]
    pub tag: String,
    #[serde(rename = "html_url")]
    pub page: String,
    assets: Vec<Asset>,
}

#[derive(Debug, Clone, Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    digest: Option<String>,
}

impl Release {
    pub fn version(&self) -> &str {
        self.tag.trim_start_matches('v')
    }

    pub fn is_newer(&self) -> bool {
        let parts = |version: &str| -> Vec<u64> {
            version
                .split('.')
                .map(|part| part.parse().unwrap_or(0))
                .collect()
        };
        parts(self.version()) > parts(CURRENT)
    }
}

fn client() -> Result<reqwest::Client, Error> {
    Ok(reqwest::Client::builder().user_agent(USER_AGENT).build()?)
}

pub async fn latest(sources: &Sources) -> Result<Release, Error> {
    Ok(client()?
        .get(format!(
            "{}/repos/{REPOSITORY}/releases/latest",
            sources.github
        ))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?)
}

pub fn asset_name(program: &str) -> String {
    use std::env::consts::{ARCH, EXE_SUFFIX, OS};
    format!("{program}-{OS}-{ARCH}{EXE_SUFFIX}")
}

pub async fn install(release: &Release, program: &str, target: &Path) -> Result<(), Error> {
    let name = asset_name(program);
    let Some(asset) = release.assets.iter().find(|asset| asset.name == name) else {
        return Err(Error::NoReleaseAsset(release.tag.clone(), name));
    };
    let Some(expected) = asset
        .digest
        .as_deref()
        .and_then(|digest| digest.strip_prefix("sha256:"))
    else {
        return Err(Error::UnverifiedRelease(release.tag.clone(), name));
    };
    let bytes = client()?
        .get(&asset.browser_download_url)
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    let actual: String = Sha256::digest(&bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if !actual.eq_ignore_ascii_case(expected) {
        return Err(Error::ChecksumMismatch(name, release.tag.clone()));
    }
    let fresh = target.with_extension("new");
    std::fs::write(&fresh, &bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&fresh, std::fs::Permissions::from_mode(0o755))?;
    }
    let old = target.with_extension("old");
    let _ = std::fs::remove_file(&old);
    std::fs::rename(target, &old)?;
    if let Err(error) = std::fs::rename(&fresh, target) {
        std::fs::rename(&old, target)?;
        return Err(error.into());
    }
    let _ = std::fs::remove_file(&old);
    Ok(())
}
