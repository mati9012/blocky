use std::path::{Path, PathBuf};
use std::process::Stdio;

use serde::Deserialize;
use tokio::io::AsyncWriteExt;

use crate::{MinecraftServer, RuntimeType, ServerId, ServerStatus, ServerType};

pub const PAPER_API: &str = "https://fill.papermc.io";
pub const MOJANG_API: &str = "https://piston-meta.mojang.com";
pub const MODRINTH_API: &str = "https://api.modrinth.com";
pub const IPIFY_API: &str = "https://api.ipify.org";
pub const PURPUR_API: &str = "https://api.purpurmc.org";
pub const FABRIC_API: &str = "https://meta.fabricmc.net";
pub const FORGE_FILES: &str = "https://files.minecraftforge.net";
pub const FORGE_MAVEN: &str = "https://maven.minecraftforge.net";
pub const NEOFORGE_MAVEN: &str = "https://maven.neoforged.net";
pub const GITHUB_API: &str = "https://api.github.com";
pub(crate) const USER_AGENT: &str = concat!(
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
    #[error("enter the 6-digit code from your authenticator app")]
    CodeNeeded,
    #[error("signed out of {0}: {1}")]
    SignedOut(String, String),
    #[error("{0}")]
    Refused(String),
    #[error("release {0} has no download for this computer ({1})")]
    NoReleaseAsset(String, String),
    #[error("release {0} lists no SHA-256 checksum for {1}, so Blocky will not install it")]
    UnverifiedRelease(String, String),
    #[error("the download of {0} does not match the SHA-256 checksum of release {1}")]
    ChecksumMismatch(String, String),
    #[error("installing the mod loader for Minecraft {0} failed")]
    InstallFailed(String),
    #[error("server {0} crashed ({1})")]
    Crashed(String, std::process::ExitStatus),
    #[error("{key}={value} is invalid: expected {expected}")]
    InvalidProperty {
        key: String,
        value: String,
        expected: &'static str,
    },
    #[error("server {0} has no log file {1}")]
    LogNotFound(String, String),
    #[error("{0} is outside the server folder")]
    OutsideServer(String),
    #[error("{0} not found")]
    FileNotFound(String),
    #[error("{0} already exists")]
    FileExists(String),
    #[error("{0} is not a folder")]
    NotAFolder(String),
    #[error("cannot put {0} at {1}, inside itself")]
    IntoItself(String, String),
    #[error("{0} is binary or larger than 1 MB, download it instead")]
    NotText(String),
    #[error("server {0} is already running in {1}")]
    Busy(String, String),
    #[error("server {0} is Vanilla and runs no plugins or mods")]
    NoPlugins(String),
    #[error("{0} is not a plugin .jar file")]
    NotAPlugin(String),
    #[error("{0} has no version for {1} {2}")]
    NoCompatibleVersion(String, String, String),
    #[error("{1} is not installed on server {0}")]
    PluginNotFound(String, String),
    #[error("{0} is not a Minecraft player name")]
    InvalidPlayer(String),
    #[error("{0} is not answering on port {1}")]
    NotAnswering(String, u16),
    #[error("port {0} is used by server {1}")]
    PortTaken(u16, String),
    #[error("port {0} is already in use on this computer")]
    PortBusy(u16),
    #[error("stop server {0} first")]
    Running(String),
    #[error("back up every 1, 3, 6, 12 or 24 hours and keep at least 1 backup")]
    InvalidSchedule,
    #[error("server {0} has no backup {1}")]
    BackupNotFound(String, String),
    #[error(transparent)]
    Database(#[from] rusqlite::Error),
    #[error(transparent)]
    Http(#[from] reqwest::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone)]
pub struct Sources {
    pub paper: String,
    pub mojang: String,
    pub modrinth: String,
    pub ipify: String,
    pub purpur: String,
    pub fabric: String,
    pub forge_files: String,
    pub forge_maven: String,
    pub neoforge: String,
    pub github: String,
}

impl Sources {
    pub fn at(base: &str) -> Self {
        Self {
            paper: base.into(),
            mojang: base.into(),
            modrinth: base.into(),
            ipify: base.into(),
            purpur: base.into(),
            fabric: base.into(),
            forge_files: base.into(),
            forge_maven: base.into(),
            neoforge: base.into(),
            github: base.into(),
        }
    }
}

impl Default for Sources {
    fn default() -> Self {
        Self {
            paper: PAPER_API.into(),
            mojang: MOJANG_API.into(),
            modrinth: MODRINTH_API.into(),
            ipify: IPIFY_API.into(),
            purpur: PURPUR_API.into(),
            fabric: FABRIC_API.into(),
            forge_files: FORGE_FILES.into(),
            forge_maven: FORGE_MAVEN.into(),
            neoforge: NEOFORGE_MAVEN.into(),
            github: GITHUB_API.into(),
        }
    }
}

pub struct NewServer {
    pub name: String,
    pub version: String,
    pub server_type: ServerType,
    pub memory_mb: u32,
    pub settings: GameSettings,
    pub java: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Gamemode {
    Survival,
    Creative,
    Adventure,
    Spectator,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Difficulty {
    Peaceful,
    Easy,
    Normal,
    Hard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct GameSettings {
    pub gamemode: Gamemode,
    pub difficulty: Difficulty,
    pub pvp: bool,
    pub whitelist: bool,
    pub online_mode: bool,
    pub view_distance: u8,
    pub simulation_distance: u8,
}

impl Default for GameSettings {
    fn default() -> Self {
        Self {
            gamemode: Gamemode::Survival,
            difficulty: Difficulty::Normal,
            pvp: true,
            whitelist: false,
            online_mode: true,
            view_distance: 10,
            simulation_distance: 8,
        }
    }
}

impl GameSettings {
    pub fn pairs(&self) -> Vec<(String, String)> {
        [
            ("gamemode", format!("{:?}", self.gamemode).to_lowercase()),
            (
                "difficulty",
                format!("{:?}", self.difficulty).to_lowercase(),
            ),
            ("pvp", self.pvp.to_string()),
            ("white-list", self.whitelist.to_string()),
            ("online-mode", self.online_mode.to_string()),
            ("view-distance", self.view_distance.to_string()),
            ("simulation-distance", self.simulation_distance.to_string()),
        ]
        .map(|(key, value)| (key.to_string(), value))
        .to_vec()
    }

    pub fn from_pairs(pairs: &[(String, String)]) -> Self {
        let mut settings = Self::default();
        for (key, value) in pairs {
            let flag = value.parse::<bool>().ok();
            let distance = value.parse::<u8>().ok();
            match key.as_str() {
                "gamemode" => {
                    settings.gamemode = match value.as_str() {
                        "creative" => Gamemode::Creative,
                        "adventure" => Gamemode::Adventure,
                        "spectator" => Gamemode::Spectator,
                        _ => Gamemode::Survival,
                    }
                }
                "difficulty" => {
                    settings.difficulty = match value.as_str() {
                        "peaceful" => Difficulty::Peaceful,
                        "easy" => Difficulty::Easy,
                        "hard" => Difficulty::Hard,
                        _ => Difficulty::Normal,
                    }
                }
                "pvp" => settings.pvp = flag.unwrap_or(settings.pvp),
                "white-list" => settings.whitelist = flag.unwrap_or(settings.whitelist),
                "online-mode" => settings.online_mode = flag.unwrap_or(settings.online_mode),
                "view-distance" => {
                    settings.view_distance = distance.unwrap_or(settings.view_distance)
                }
                "simulation-distance" => {
                    settings.simulation_distance = distance.unwrap_or(settings.simulation_distance)
                }
                _ => {}
            }
        }
        settings
    }

    fn properties(&self, port: u16) -> String {
        let mut pairs = self.pairs();
        pairs.push(("server-port".into(), port.to_string()));
        pairs
            .iter()
            .map(|(key, value)| format!("{key}={value}\n"))
            .collect()
    }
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
    if directory.exists() || crate::db::load(home, &new.name)?.is_some() {
        return Err(Error::AlreadyExists(new.name));
    }
    let client = reqwest::Client::builder().user_agent(USER_AGENT).build()?;
    let download = match new.server_type {
        ServerType::Paper | ServerType::Vanilla => crate::loaders::Download::Jar(
            jar_url(&client, sources, new.server_type, &new.version).await?,
        ),
        other => crate::loaders::download(&client, sources, other, &new.version).await?,
    };
    let (crate::loaders::Download::Jar(url) | crate::loaders::Download::Installer(url)) = &download;
    let bytes = client
        .get(url)
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    for folder in ["server", "backups", "logs"] {
        tokio::fs::create_dir_all(directory.join(folder)).await?;
    }
    let folder = directory.join("server");
    match download {
        crate::loaders::Download::Jar(_) => {
            tokio::fs::write(folder.join("server.jar"), bytes).await?
        }
        crate::loaders::Download::Installer(_) => {
            let (java, version) = (new.java.clone(), new.version.clone());
            let target = folder.clone();
            let installed = tokio::task::spawn_blocking(move || {
                crate::loaders::install(&target, &bytes, &java, &version)
            })
            .await
            .map_err(std::io::Error::other)?;
            if let Err(error) = installed {
                let _ = tokio::fs::remove_dir_all(&directory).await;
                return Err(error);
            }
        }
    }
    tokio::fs::write(directory.join("server").join("eula.txt"), "eula=true\n").await?;
    tokio::fs::write(
        directory.join("server").join("server.properties"),
        new.settings.properties(DEFAULT_PORT),
    )
    .await?;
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
    if !crate::db::insert(&crate::db::open(home)?, &server)? {
        return Err(Error::AlreadyExists(server.name));
    }
    let created = format!("Created {:?} {} server", server.server_type, server.version);
    crate::activity::record(home, &server.name, crate::activity::Kind::Created, created);
    Ok(server)
}

pub async fn start(home: &Path, name: &str, java: &Path) -> Result<(), Error> {
    let mut server = prepare(home, name, java)?;
    let _lease = crate::db::claim(home, name)?;
    let (sender, mut input) = tokio::sync::mpsc::unbounded_channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            if sender.send(line).is_err() {
                break;
            }
        }
    });
    loop {
        server.status = ServerStatus::Running;
        save(home, &server)?;
        crate::activity::record(home, name, crate::activity::Kind::Started, "Started");
        let mut child = tokio::process::Command::new(java)
            .arg(format!("-Xmx{}M", server.memory_mb))
            .args(crate::loaders::launch_arguments(
                &server.directory.join("server"),
            ))
            .current_dir(server.directory.join("server"))
            .stdin(Stdio::piped())
            .spawn()?;
        let mut console = child.stdin.take().expect("piped stdin");
        let mut restarting = false;
        let mut sampling = tokio::time::interval(crate::stats::RECORD);
        let mut meter = crate::stats::Meter::default();
        let status = loop {
            tokio::select! {
                status = child.wait() => break status?,
                _ = sampling.tick() => {
                    let usage = child.id().map(|pid| meter.usage(pid)).unwrap_or_default();
                    let port = crate::stats::port(home, name)?;
                    let players = tokio::task::spawn_blocking(move || crate::stats::ping(port))
                        .await
                        .ok()
                        .flatten();
                    crate::stats::record(home, name, usage, players.map(|players| players.online))?;
                }
                Some(line) = input.recv() => {
                    let restart = line.trim() == "restart";
                    restarting |= restart;
                    let command = if restart { "stop" } else { &line };
                    let _ = console.write_all(format!("{command}\n").as_bytes()).await;
                }
                _ = tokio::signal::ctrl_c() => {}
            }
        };
        if restarting && status.success() {
            println!("Restarting {}", server.name);
            crate::activity::record(home, name, crate::activity::Kind::Restarting, "Restarting");
            continue;
        }
        server.status = if status.success() {
            ServerStatus::Stopped
        } else {
            ServerStatus::Crashed
        };
        save(home, &server)?;
        if status.success() {
            crate::activity::record(home, name, crate::activity::Kind::Stopped, "Stopped");
        } else {
            let crashed = crate::activity::crashed(status);
            crate::activity::record(home, name, crate::activity::Kind::Crashed, crashed);
        }
        return if status.success() {
            Ok(())
        } else {
            Err(Error::Crashed(server.name, status))
        };
    }
}

pub(crate) fn prepare(home: &Path, name: &str, java: &Path) -> Result<MinecraftServer, Error> {
    let server = load(home, name)?;
    let found = crate::java::version(java)?;
    let needed = crate::java::required(&server.version);
    if found < needed {
        return Err(Error::JavaTooOld {
            minecraft: server.version,
            needed,
            found,
        });
    }
    Ok(server)
}

pub(crate) fn load(home: &Path, name: &str) -> Result<MinecraftServer, Error> {
    if !valid_name(name) {
        return Err(Error::NotFound(name.to_string()));
    }
    crate::db::load(home, name)?.ok_or_else(|| Error::NotFound(name.to_string()))
}

pub fn remove(home: &Path, name: &str) -> Result<(), Error> {
    let server = load(home, name)?;
    if !server.directory.starts_with(home.join("servers")) {
        return Err(Error::OutsideServer(server.directory.display().to_string()));
    }
    crate::backups::stopped(home, name)?;
    let _lease = crate::db::claim(home, name)?;
    for folder in [server.directory, crate::backups::folder(home, name)] {
        match std::fs::remove_dir_all(folder) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
    }
    crate::db::forget(home, name)
}

pub(crate) fn save(home: &Path, server: &MinecraftServer) -> Result<(), Error> {
    crate::db::set_status(home, &server.name, server.status)
}

pub async fn versions(sources: &Sources, server_type: ServerType) -> Result<Vec<String>, Error> {
    let client = reqwest::Client::builder().user_agent(USER_AGENT).build()?;
    match server_type {
        ServerType::Paper => {
            let url = format!("{}/v3/projects/paper", sources.paper);
            let project: PaperProject = client
                .get(url)
                .send()
                .await?
                .error_for_status()?
                .json()
                .await?;
            let mut versions: Vec<String> = project
                .versions
                .into_values()
                .flatten()
                .filter(|version| version.chars().all(|c| c.is_ascii_digit() || c == '.'))
                .collect();
            versions.sort_by_cached_key(|version| {
                std::cmp::Reverse(
                    version
                        .split('.')
                        .map(|part| part.parse::<u32>().unwrap_or(0))
                        .collect::<Vec<_>>(),
                )
            });
            Ok(versions)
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
            Ok(manifest
                .versions
                .into_iter()
                .filter(|entry| entry.kind == "release")
                .map(|entry| entry.id)
                .collect())
        }
        other => crate::loaders::versions(&client, sources, other).await,
    }
}

pub fn list(home: &Path) -> Result<Vec<MinecraftServer>, Error> {
    crate::db::list(home)
}

pub fn valid_name(name: &str) -> bool {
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
    #[serde(rename = "type", default)]
    kind: String,
}

#[derive(Deserialize)]
struct PaperProject {
    versions: std::collections::HashMap<String, Vec<String>>,
}

#[derive(Deserialize)]
struct Package {
    downloads: PackageDownloads,
}

#[derive(Deserialize)]
struct PackageDownloads {
    server: Option<Download>,
}
