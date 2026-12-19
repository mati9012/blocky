use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::ServerType;
use crate::servers::{Error, Sources};

#[derive(Deserialize)]
struct Purpur {
    versions: Vec<String>,
}

#[derive(Deserialize)]
struct Fabric {
    version: String,
    stable: bool,
}

#[derive(Deserialize)]
struct Promotions {
    promos: std::collections::HashMap<String, String>,
}

#[derive(Deserialize)]
struct Releases {
    versions: Vec<String>,
}

fn numbers(version: &str) -> Vec<u32> {
    version
        .split('.')
        .map(|part| part.parse().unwrap_or(0))
        .collect()
}

fn newest_first(mut versions: Vec<String>) -> Vec<String> {
    versions.sort_by_cached_key(|version| std::cmp::Reverse(numbers(version)));
    versions.dedup();
    versions
}

async fn json<T: serde::de::DeserializeOwned>(
    client: &reqwest::Client,
    url: String,
) -> Result<T, Error> {
    Ok(client
        .get(url)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?)
}

fn forge_supported(minecraft: &str) -> bool {
    let parts = numbers(minecraft);
    parts.first() > Some(&1) || parts.get(1) >= Some(&17)
}

fn neoforge_minecraft(release: &str) -> Option<String> {
    if release.contains('-') {
        return None;
    }
    let parts = numbers(release);
    let pick = |base: String, patch: u32| {
        if patch == 0 {
            base
        } else {
            format!("{base}.{patch}")
        }
    };
    match parts[..] {
        [0, ..] => None,
        [year, drop, hotfix, _] if year >= 26 => Some(pick(format!("{year}.{drop}"), hotfix)),
        [minor, patch, _] => Some(pick(format!("1.{minor}"), patch)),
        _ => None,
    }
}

async fn forge_build(
    client: &reqwest::Client,
    sources: &Sources,
    minecraft: &str,
) -> Result<Option<String>, Error> {
    let promotions: Promotions = json(
        client,
        format!(
            "{}/net/minecraftforge/forge/promotions_slim.json",
            sources.forge_files
        ),
    )
    .await?;
    let promoted = |label: &str| {
        promotions
            .promos
            .get(&format!("{minecraft}-{label}"))
            .cloned()
    };
    Ok(promoted("recommended").or_else(|| promoted("latest")))
}

async fn neoforge_releases(
    client: &reqwest::Client,
    sources: &Sources,
) -> Result<Vec<String>, Error> {
    let releases: Releases = json(
        client,
        format!(
            "{}/api/maven/versions/releases/net/neoforged/neoforge",
            sources.neoforge
        ),
    )
    .await?;
    Ok(releases.versions)
}

pub(crate) async fn versions(
    client: &reqwest::Client,
    sources: &Sources,
    server_type: ServerType,
) -> Result<Vec<String>, Error> {
    let found = match server_type {
        ServerType::Purpur => {
            let purpur: Purpur = json(client, format!("{}/v2/purpur", sources.purpur)).await?;
            purpur.versions
        }
        ServerType::Fabric => {
            let games: Vec<Fabric> =
                json(client, format!("{}/v2/versions/game", sources.fabric)).await?;
            return Ok(games
                .into_iter()
                .filter(|game| game.stable)
                .map(|game| game.version)
                .collect());
        }
        ServerType::Forge => {
            let promotions: Promotions = json(
                client,
                format!(
                    "{}/net/minecraftforge/forge/promotions_slim.json",
                    sources.forge_files
                ),
            )
            .await?;
            promotions
                .promos
                .into_keys()
                .filter_map(|key| key.strip_suffix("-latest").map(str::to_string))
                .filter(|minecraft| forge_supported(minecraft))
                .collect()
        }
        ServerType::NeoForge => neoforge_releases(client, sources)
            .await?
            .iter()
            .filter_map(|release| neoforge_minecraft(release))
            .collect(),
        other => return Err(Error::Unsupported(other)),
    };
    Ok(newest_first(found))
}

pub(crate) enum Download {
    Jar(String),
    Installer(String),
}

pub(crate) async fn download(
    client: &reqwest::Client,
    sources: &Sources,
    server_type: ServerType,
    minecraft: &str,
) -> Result<Download, Error> {
    let not_available = || Error::NotAvailable(server_type, minecraft.to_string());
    if !versions(client, sources, server_type)
        .await?
        .iter()
        .any(|version| version == minecraft)
    {
        return Err(not_available());
    }
    Ok(match server_type {
        ServerType::Purpur => Download::Jar(format!(
            "{}/v2/purpur/{minecraft}/latest/download",
            sources.purpur
        )),
        ServerType::Fabric => {
            let stable = |list: Vec<Fabric>| {
                list.into_iter()
                    .find(|item| item.stable)
                    .map(|item| item.version)
                    .ok_or_else(not_available)
            };
            let loader =
                stable(json(client, format!("{}/v2/versions/loader", sources.fabric)).await?)?;
            let installer =
                stable(json(client, format!("{}/v2/versions/installer", sources.fabric)).await?)?;
            Download::Jar(format!(
                "{}/v2/versions/loader/{minecraft}/{loader}/{installer}/server/jar",
                sources.fabric
            ))
        }
        ServerType::Forge => {
            let build = forge_build(client, sources, minecraft)
                .await?
                .ok_or_else(not_available)?;
            let full = format!("{minecraft}-{build}");
            Download::Installer(format!(
                "{}/net/minecraftforge/forge/{full}/forge-{full}-installer.jar",
                sources.forge_maven
            ))
        }
        ServerType::NeoForge => {
            let release = newest_first(
                neoforge_releases(client, sources)
                    .await?
                    .into_iter()
                    .filter(|release| neoforge_minecraft(release).as_deref() == Some(minecraft))
                    .collect(),
            )
            .into_iter()
            .next()
            .ok_or_else(not_available)?;
            Download::Installer(format!(
                "{}/releases/net/neoforged/neoforge/{release}/neoforge-{release}-installer.jar",
                sources.neoforge
            ))
        }
        other => return Err(Error::Unsupported(other)),
    })
}

pub(crate) fn install(
    folder: &Path,
    installer: &[u8],
    java: &Path,
    minecraft: &str,
) -> Result<(), Error> {
    let found = crate::java::version(java)?;
    let needed = crate::java::required(minecraft);
    if found < needed {
        return Err(Error::JavaTooOld {
            minecraft: minecraft.to_string(),
            needed,
            found,
        });
    }
    let jar = folder.join("installer.jar");
    std::fs::write(&jar, installer)?;
    let status = std::process::Command::new(java)
        .args(["-jar", "installer.jar", "--installServer"])
        .current_dir(folder)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map_err(|_| Error::JavaNotFound(java.to_path_buf()))?;
    std::fs::remove_file(&jar)?;
    if !status.success() || arguments(folder).is_none() {
        return Err(Error::InstallFailed(minecraft.to_string()));
    }
    Ok(())
}

fn arguments(folder: &Path) -> Option<PathBuf> {
    let file = if cfg!(windows) {
        "win_args.txt"
    } else {
        "unix_args.txt"
    };
    [
        "libraries/net/minecraftforge/forge",
        "libraries/net/neoforged/neoforge",
    ]
    .iter()
    .filter_map(|loader| std::fs::read_dir(folder.join(loader)).ok())
    .flatten()
    .filter_map(Result::ok)
    .map(|entry| entry.path().join(file))
    .find(|path| path.is_file())
    .and_then(|path| path.strip_prefix(folder).ok().map(Path::to_path_buf))
}

pub(crate) fn launch_arguments(folder: &Path) -> Vec<String> {
    match arguments(folder) {
        Some(path) if !folder.join("server.jar").is_file() => {
            vec![format!("@{}", path.display()), "nogui".into()]
        }
        _ => vec!["-jar".into(), "server.jar".into(), "nogui".into()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neoforge_releases_map_to_minecraft_versions() {
        assert_eq!(neoforge_minecraft("21.4.150").as_deref(), Some("1.21.4"));
        assert_eq!(neoforge_minecraft("21.0.167").as_deref(), Some("1.21"));
        assert_eq!(neoforge_minecraft("26.3.0.119").as_deref(), Some("26.3"));
        assert_eq!(neoforge_minecraft("26.4.1.3").as_deref(), Some("26.4.1"));
        assert_eq!(neoforge_minecraft("26.4.1.3-beta"), None);
        assert_eq!(neoforge_minecraft("0.25w14craftmine.3"), None);
    }

    #[test]
    fn forge_starts_at_minecraft_1_17() {
        assert!(forge_supported("1.17.1"));
        assert!(forge_supported("26.1.2"));
        assert!(!forge_supported("1.16.5"));
    }
}
