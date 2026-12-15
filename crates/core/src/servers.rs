use std::path::Path;
use std::process::Stdio;

use serde::Deserialize;

use crate::{MinecraftServer, RuntimeType, ServerId, ServerStatus, ServerType};

pub const PAPER_API: &str = "https://fill.papermc.io";
pub const MOJANG_API: &str = "https://piston-meta.mojang.com";
const USER_AGENT: &str = concat!(
    "blocky/",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/mati9012/blocky)"
);
const DEFAULT_PORT: u16 = 25565;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("server name must use only lowercase letters, digits, - and _")]
    InvalidName,
    #[error("server {0} already exists")]
    AlreadyExists(String),
    #[error("{0:?} {1} is not available")]
    NotAvailable(ServerType, String),
    #[error("{0:?} servers are not supported yet")]
    Unsupported(ServerType),
    #[error("server {0} not found")]
    NotFound(String),
    #[error("Java not found at {0}; install Java or pass --java")]
    JavaNotFound(std::path::PathBuf),
    #[error("Minecraft {minecraft} needs Java {needed}, found Java {found}")]
    JavaTooOld {
        minecraft: String,
        needed: u32,
        found: u32,
    },
    #[error("server {0} crashed ({1})")]
    Crashed(String, std::process::ExitStatus),
    #[error(transparent)]
    Http(#[from] reqwest::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

pub struct Sources {
    pub paper: String,
    pub mojang: String,
}

pub struct NewServer {
    pub name: String,
    pub version: String,
    pub server_type: ServerType,
    pub memory_mb: u32,
}

pub async fn create(
    home: &Path,
    sources: &Sources,
    new: NewServer,
) -> Result<MinecraftServer, Error> {
    if !valid_name(&new.name) {
        return Err(Error::InvalidName);
    }
    let directory = home.join("servers").join(&new.name);
    if directory.exists() {
        return Err(Error::AlreadyExists(new.name));
    }
    let client = reqwest::Client::builder().user_agent(USER_AGENT).build()?;
    let url = jar_url(&client, sources, new.server_type, &new.version).await?;
    let jar = client
        .get(url)
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    for folder in ["server", "backups", "logs"] {
        tokio::fs::create_dir_all(directory.join(folder)).await?;
    }
    tokio::fs::write(directory.join("server").join("server.jar"), jar).await?;
    tokio::fs::write(directory.join("server").join("eula.txt"), "eula=true\n").await?;
    let server = MinecraftServer {
        id: ServerId(new.name.clone()),
        name: new.name,
        version: new.version,
        server_type: new.server_type,
        runtime: RuntimeType::Local,
        status: ServerStatus::Stopped,
        memory_mb: new.memory_mb,
        port: DEFAULT_PORT,
        directory: directory.clone(),
    };
    save(&server)?;
    Ok(server)
}

pub async fn start(home: &Path, name: &str, java: &Path) -> Result<(), Error> {
    let mut server = load(home, name)?;
    let found = crate::java::version(java)?;
    let needed = crate::java::required(&server.version);
    if found < needed {
        return Err(Error::JavaTooOld {
            minecraft: server.version,
            needed,
            found,
        });
    }
    let mut child = tokio::process::Command::new(java)
        .arg(format!("-Xmx{}M", server.memory_mb))
        .args(["-jar", "server.jar", "nogui"])
        .current_dir(server.directory.join("server"))
        .stdin(Stdio::inherit())
        .spawn()?;
    server.status = ServerStatus::Running;
    save(&server)?;
    let status = loop {
        tokio::select! {
            status = child.wait() => break status?,
            _ = tokio::signal::ctrl_c() => {}
        }
    };
    server.status = if status.success() {
        ServerStatus::Stopped
    } else {
        ServerStatus::Crashed
    };
    save(&server)?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::Crashed(server.name, status))
    }
}

fn load(home: &Path, name: &str) -> Result<MinecraftServer, Error> {
    let metadata = home.join("servers").join(name).join("metadata.json");
    if !valid_name(name) || !metadata.exists() {
        return Err(Error::NotFound(name.to_string()));
    }
    Ok(serde_json::from_slice(&std::fs::read(metadata)?)?)
}

fn save(server: &MinecraftServer) -> Result<(), Error> {
    std::fs::write(
        server.directory.join("metadata.json"),
        serde_json::to_vec_pretty(server)?,
    )?;
    Ok(())
}

pub fn list(home: &Path) -> Result<Vec<MinecraftServer>, Error> {
    let Ok(entries) = std::fs::read_dir(home.join("servers")) else {
        return Ok(Vec::new());
    };
    let mut servers = Vec::new();
    for entry in entries {
        let metadata = entry?.path().join("metadata.json");
        if metadata.exists() {
            servers.push(serde_json::from_slice(&std::fs::read(metadata)?)?);
        }
    }
    servers.sort_by(|a: &MinecraftServer, b| a.name.cmp(&b.name));
    Ok(servers)
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

async fn jar_url(
    client: &reqwest::Client,
    sources: &Sources,
    server_type: ServerType,
    version: &str,
) -> Result<String, Error> {
    let not_available = || Error::NotAvailable(server_type, version.to_string());
    match server_type {
        ServerType::Paper => {
            let url = format!(
                "{}/v3/projects/paper/versions/{version}/builds/latest",
                sources.paper
            );
            let response = client.get(url).send().await?;
            if response.status() == reqwest::StatusCode::NOT_FOUND {
                return Err(not_available());
            }
            let build: PaperBuild = response.error_for_status()?.json().await?;
            Ok(build.downloads.server.url)
        }
        ServerType::Vanilla => {
            let url = format!("{}/mc/game/version_manifest_v2.json", sources.mojang);
            let manifest: Manifest = client
                .get(url)
                .send()
                .await?
                .error_for_status()?
                .json()
                .await?;
            let entry = manifest
                .versions
                .into_iter()
                .find(|entry| entry.id == version)
                .ok_or_else(not_available)?;
            let package: Package = client
                .get(entry.url)
                .send()
                .await?
                .error_for_status()?
                .json()
                .await?;
            package
                .downloads
                .server
                .map(|server| server.url)
                .ok_or_else(not_available)
        }
        other => Err(Error::Unsupported(other)),
    }
}

#[derive(Deserialize)]
struct Download {
    url: String,
}

#[derive(Deserialize)]
struct PaperBuild {
    downloads: PaperDownloads,
}

#[derive(Deserialize)]
struct PaperDownloads {
    #[serde(rename = "server:default")]
    server: Download,
}

#[derive(Deserialize)]
struct Manifest {
    versions: Vec<ManifestEntry>,
}

#[derive(Deserialize)]
struct ManifestEntry {
    id: String,
    url: String,
}

#[derive(Deserialize)]
struct Package {
    downloads: PackageDownloads,
}

#[derive(Deserialize)]
struct PackageDownloads {
    server: Option<Download>,
}
