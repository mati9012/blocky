use crate::activity::{Kind, record};
use std::path::{Path, PathBuf};

use crate::servers::{Error, load};
use crate::{ServerStatus, ServerType};

pub(crate) const DISABLED: &str = ".disabled";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plugin {
    pub name: String,
    pub enabled: bool,
    pub size: u64,
    pub icon: Option<String>,
}

pub fn supported(server_type: ServerType) -> bool {
    server_type != ServerType::Vanilla
}

pub fn modded(server_type: ServerType) -> bool {
    matches!(
        server_type,
        ServerType::Fabric | ServerType::Forge | ServerType::NeoForge
    )
}

pub(crate) fn noun(home: &Path, server: &str) -> &'static str {
    match load(home, server) {
        Ok(found) if modded(found.server_type) => "mod",
        _ => "plugin",
    }
}

pub(crate) fn folder(home: &Path, server: &str) -> Result<PathBuf, Error> {
    let found = load(home, server)?;
    if !supported(found.server_type) {
        return Err(Error::NoPlugins(server.to_string()));
    }
    let name = if modded(found.server_type) {
        "mods"
    } else {
        "plugins"
    };
    Ok(found.directory.join("server").join(name))
}

pub(crate) fn jar(name: &str) -> Result<&str, Error> {
    let plain = !name.contains(['/', '\\']) && name.len() > 4 && name.ends_with(".jar");
    if plain {
        Ok(name)
    } else {
        Err(Error::NotAPlugin(name.to_string()))
    }
}

pub fn list(home: &Path, server: &str) -> Result<Vec<Plugin>, Error> {
    let folder = folder(home, server)?;
    let Ok(entries) = std::fs::read_dir(&folder) else {
        return Ok(Vec::new());
    };
    let icons = crate::db::icons(home, server)?;
    let mut plugins = Vec::new();
    for entry in entries {
        let entry = entry?;
        let Ok(file) = entry.file_name().into_string() else {
            continue;
        };
        let (name, enabled) = match file.strip_suffix(DISABLED) {
            Some(name) => (name.to_string(), false),
            None => (file, true),
        };
        if name.ends_with(".jar") && entry.file_type()?.is_file() {
            plugins.push(Plugin {
                enabled,
                size: entry.metadata()?.len(),
                icon: icons
                    .iter()
                    .find(|(file, _)| *file == name)
                    .map(|(_, icon)| icon.clone()),
                name,
            });
        }
    }
    plugins.sort_by_key(|plugin| (plugin.name.to_lowercase(), plugin.enabled));
    Ok(plugins)
}

pub fn set_enabled(home: &Path, server: &str, name: &str, enabled: bool) -> Result<(), Error> {
    let folder = folder(home, server)?;
    let on = folder.join(jar(name)?);
    let off = folder.join(format!("{name}{DISABLED}"));
    let (from, to) = if enabled { (off, on) } else { (on, off) };
    if !from.is_file() {
        return if to.is_file() {
            Ok(())
        } else {
            Err(Error::PluginNotFound(server.to_string(), name.to_string()))
        };
    }
    if to.exists() {
        return Err(Error::FileExists(name.to_string()));
    }
    std::fs::rename(from, to)?;
    let state = if enabled { "Enabled" } else { "Disabled" };
    let noun = noun(home, server);
    record(home, server, Kind::Plugin, format!("{state} {noun} {name}"));
    Ok(())
}

pub fn remove(home: &Path, server: &str, name: &str) -> Result<(), Error> {
    let folder = folder(home, server)?;
    let candidates = [
        folder.join(jar(name)?),
        folder.join(format!("{name}{DISABLED}")),
    ];
    let mut removed = false;
    for path in candidates.iter().filter(|path| path.is_file()) {
        std::fs::remove_file(path)?;
        removed = true;
    }
    if removed {
        crate::db::forget_download(home, server, name)?;
        let noun = noun(home, server);
        record(home, server, Kind::Plugin, format!("Deleted {noun} {name}"));
        Ok(())
    } else {
        Err(Error::PluginNotFound(server.to_string(), name.to_string()))
    }
}

pub fn add(home: &Path, server: &str, source: &Path, overwrite: bool) -> Result<String, Error> {
    let folder = folder(home, server)?;
    let name = source
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| Error::NotAPlugin(source.display().to_string()))?;
    jar(name)?;
    if !source.is_file() {
        return Err(Error::FileNotFound(source.display().to_string()));
    }
    let target = folder.join(name);
    let disabled = folder.join(format!("{name}{DISABLED}"));
    if (target.exists() || disabled.exists()) && !overwrite {
        return Err(Error::FileExists(name.to_string()));
    }
    std::fs::create_dir_all(&folder)?;
    std::fs::copy(source, &target)?;
    if disabled.exists() {
        std::fs::remove_file(disabled)?;
    }
    let noun = noun(home, server);
    record(home, server, Kind::Plugin, format!("Added {noun} {name}"));
    Ok(name.to_string())
}

pub fn applied(home: &Path, server: &str, done: String) -> String {
    let running = load(home, server).is_ok_and(|found| {
        matches!(
            found.status,
            ServerStatus::Starting | ServerStatus::Running | ServerStatus::Stopping
        )
    });
    if running {
        format!("{done}. Restart {server} to apply the changes")
    } else {
        done
    }
}
