use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::activity::{Kind, record};
use crate::plugins::{DISABLED, folder, jar};
use crate::servers::{Error, Sources, USER_AGENT, load};
use crate::{MinecraftServer, ServerType};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Project {
    pub slug: String,
    pub title: String,
    pub description: String,
    pub downloads: u64,
    pub icon: Option<String>,
    pub compatible: bool,
}

pub const PAGE: u64 = 20;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Found {
    pub projects: Vec<Project>,
    pub pages: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Update {
    pub file: String,
    pub version: String,
}

#[derive(Deserialize)]
struct Hits {
    hits: Vec<Hit>,
    total_hits: u64,
}

#[derive(Deserialize)]
struct Hit {
    slug: String,
    title: String,
    description: String,
    downloads: u64,
    icon_url: Option<String>,
    versions: Vec<String>,
}

#[derive(Deserialize)]
struct Icon {
    icon_url: Option<String>,
}

#[derive(Deserialize)]
struct Version {
    id: String,
    project_id: String,
    version_number: String,
    files: Vec<File>,
    dependencies: Vec<Dependency>,
}

#[derive(Deserialize)]
struct File {
    url: String,
    filename: String,
    primary: bool,
}

#[derive(Deserialize)]
struct Dependency {
    project_id: Option<String>,
    version_id: Option<String>,
    dependency_type: String,
}

fn loaders(server_type: ServerType) -> &'static [&'static str] {
    match server_type {
        ServerType::Purpur => &["purpur", "paper", "spigot", "bukkit"],
        ServerType::Fabric => &["fabric"],
        ServerType::Forge => &["forge"],
        ServerType::NeoForge => &["neoforge"],
        _ => &["paper", "spigot", "bukkit"],
    }
}

fn client() -> Result<reqwest::Client, Error> {
    Ok(reqwest::Client::builder().user_agent(USER_AGENT).build()?)
}

fn plugin_server(home: &Path, server: &str) -> Result<MinecraftServer, Error> {
    folder(home, server)?;
    load(home, server)
}

pub async fn search(
    home: &Path,
    sources: &Sources,
    server: &str,
    query: &str,
    page: u64,
) -> Result<Found, Error> {
    let found = plugin_server(home, server)?;
    let categories: Vec<String> = loaders(found.server_type)
        .iter()
        .map(|loader| format!("categories:{loader}"))
        .collect();
    let project_type = if crate::plugins::modded(found.server_type) {
        "project_type:mod"
    } else {
        "project_type:plugin"
    };
    let facets = serde_json::to_string(&[vec![project_type.to_string()], categories])?;
    let index = if query.is_empty() {
        "downloads"
    } else {
        "relevance"
    };
    let offset = (page.max(1) - 1) * PAGE;
    let hits: Hits = client()?
        .get(format!("{}/v2/search", sources.modrinth))
        .query(&[
            ("query", query),
            ("index", index),
            ("offset", &offset.to_string()),
            ("limit", &PAGE.to_string()),
            ("facets", &facets),
        ])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let mut projects: Vec<Project> = hits
        .hits
        .into_iter()
        .map(|hit| Project {
            compatible: hit.versions.contains(&found.version),
            slug: hit.slug,
            title: hit.title,
            description: hit.description,
            downloads: hit.downloads,
            icon: hit.icon_url.filter(|icon| !icon.is_empty()),
        })
        .collect();
    projects.sort_by_key(|project| !project.compatible);
    Ok(Found {
        projects,
        pages: hits.total_hits.div_ceil(PAGE),
    })
}

pub async fn picture(url: &str) -> Result<Vec<u8>, Error> {
    Ok(client()?
        .get(url)
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?
        .to_vec())
}

async fn icon(client: &reqwest::Client, sources: &Sources, project: &str) -> Option<String> {
    let response = client
        .get(format!("{}/v2/project/{project}", sources.modrinth))
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?;
    let found: Icon = response.json().await.ok()?;
    found.icon_url.filter(|icon| !icon.is_empty())
}

async fn latest(
    client: &reqwest::Client,
    sources: &Sources,
    project: &str,
    server: &MinecraftServer,
) -> Result<Version, Error> {
    let versions: Vec<Version> = client
        .get(format!("{}/v2/project/{project}/version", sources.modrinth))
        .query(&[
            (
                "loaders",
                serde_json::to_string(loaders(server.server_type))?,
            ),
            ("game_versions", serde_json::to_string(&[&server.version])?),
        ])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    versions.into_iter().next().ok_or_else(|| {
        Error::NoCompatibleVersion(
            project.to_string(),
            format!("{:?}", server.server_type),
            server.version.clone(),
        )
    })
}

async fn download(
    client: &reqwest::Client,
    sources: &Sources,
    home: &Path,
    server: &str,
    version: &Version,
) -> Result<String, Error> {
    let file = version
        .files
        .iter()
        .find(|file| file.primary)
        .or(version.files.first())
        .ok_or_else(|| Error::NotAPlugin(version.version_number.clone()))?;
    let name = jar(&file.filename)?.to_string();
    let bytes = client
        .get(&file.url)
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    let folder = folder(home, server)?;
    std::fs::create_dir_all(&folder)?;
    let partial = folder.join(format!("{name}.part"));
    std::fs::write(&partial, &bytes)?;
    std::fs::rename(&partial, folder.join(&name))?;
    let icon = icon(client, sources, &version.project_id).await;
    crate::db::remember_download(
        home,
        server,
        &name,
        &version.project_id,
        &version.id,
        icon.as_deref(),
    )?;
    Ok(name)
}

pub async fn install(
    home: &Path,
    sources: &Sources,
    server: &str,
    project: &str,
) -> Result<Vec<String>, Error> {
    let found = plugin_server(home, server)?;
    let client = client()?;
    let mut pending = vec![latest(&client, sources, project, &found).await?];
    let mut installed = Vec::new();
    while let Some(version) = pending.pop() {
        let name = download(&client, sources, home, server, &version).await?;
        record(
            home,
            server,
            Kind::Plugin,
            format!(
                "Installed {} {name} from Modrinth",
                crate::plugins::noun(home, server)
            ),
        );
        installed.push(name);
        let have: Vec<String> = crate::db::downloads(home, server)?
            .into_iter()
            .map(|(_, project, _)| project)
            .collect();
        for dependency in version
            .dependencies
            .iter()
            .filter(|dependency| dependency.dependency_type == "required")
        {
            let needed = match (&dependency.project_id, &dependency.version_id) {
                (Some(project), _) if have.contains(project) => continue,
                (Some(project), _) => latest(&client, sources, project, &found).await?,
                (None, Some(id)) => {
                    client
                        .get(format!("{}/v2/version/{id}", sources.modrinth))
                        .send()
                        .await?
                        .error_for_status()?
                        .json()
                        .await?
                }
                (None, None) => continue,
            };
            if !have.contains(&needed.project_id)
                && !pending
                    .iter()
                    .any(|queued| queued.project_id == needed.project_id)
            {
                pending.push(needed);
            }
        }
    }
    Ok(installed)
}

pub async fn updates(home: &Path, sources: &Sources, server: &str) -> Result<Vec<Update>, Error> {
    let found = plugin_server(home, server)?;
    let client = client()?;
    let mut updates = Vec::new();
    for (file, project, version) in crate::db::downloads(home, server)? {
        let newest = latest(&client, sources, &project, &found).await?;
        if newest.id != version {
            updates.push(Update {
                file,
                version: newest.version_number,
            });
        }
    }
    Ok(updates)
}

pub async fn update(
    home: &Path,
    sources: &Sources,
    server: &str,
    file: &str,
) -> Result<Update, Error> {
    let found = plugin_server(home, server)?;
    let Some((_, project, _)) = crate::db::downloads(home, server)?
        .into_iter()
        .find(|(name, _, _)| name == file)
    else {
        return Err(Error::PluginNotFound(server.to_string(), file.to_string()));
    };
    let client = client()?;
    let newest = latest(&client, sources, &project, &found).await?;
    crate::backups::create(home, server)?;
    let folder = folder(home, server)?;
    let disabled = folder.join(format!("{file}{DISABLED}"));
    let was_disabled = disabled.is_file();
    let name = download(&client, sources, home, server, &newest).await?;
    if name != file {
        crate::db::forget_download(home, server, file)?;
        let enabled = folder.join(file);
        if enabled.is_file() {
            std::fs::remove_file(enabled)?;
        }
    }
    if was_disabled {
        std::fs::remove_file(&disabled)?;
        std::fs::rename(folder.join(&name), folder.join(format!("{name}{DISABLED}")))?;
    }
    record(
        home,
        server,
        Kind::Plugin,
        format!(
            "Updated {} {file} to {}",
            crate::plugins::noun(home, server),
            newest.version_number
        ),
    );
    Ok(Update {
        file: name,
        version: newest.version_number,
    })
}
