use std::path::{Component, Path, PathBuf};

use crate::servers::{Error, load};

pub const TEXT_LIMIT: u64 = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub folder: bool,
    pub size: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transfer {
    Move,
    Copy,
}

pub fn list(home: &Path, name: &str, folder: &str) -> Result<Vec<Entry>, Error> {
    let path = existing(home, name, folder)?;
    if !path.is_dir() {
        return Err(Error::NotAFolder(folder.to_string()));
    }
    let mut entries = Vec::new();
    for entry in std::fs::read_dir(path)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let Ok(file) = entry.file_name().into_string() else {
            continue;
        };
        if kind.is_symlink() {
            continue;
        }
        entries.push(Entry {
            name: file,
            folder: kind.is_dir(),
            size: if kind.is_dir() {
                0
            } else {
                entry.metadata()?.len()
            },
        });
    }
    entries.sort_by(|a, b| b.folder.cmp(&a.folder).then_with(|| a.name.cmp(&b.name)));
    Ok(entries)
}

pub fn read_text(home: &Path, name: &str, file: &str) -> Result<String, Error> {
    let path = existing(home, name, file)?;
    if path.is_dir() || path.metadata()?.len() > TEXT_LIMIT {
        return Err(Error::NotText(file.to_string()));
    }
    String::from_utf8(std::fs::read(path)?).map_err(|_| Error::NotText(file.to_string()))
}

pub fn write_text(home: &Path, name: &str, file: &str, text: &str) -> Result<(), Error> {
    let path = resolve(home, name, file)?;
    if path.is_dir() {
        return Err(Error::NotText(file.to_string()));
    }
    std::fs::write(path, text)?;
    Ok(())
}

pub fn create_folder(home: &Path, name: &str, folder: &str) -> Result<(), Error> {
    let path = resolve(home, name, folder)?;
    if path.exists() {
        return Err(Error::FileExists(folder.to_string()));
    }
    std::fs::create_dir_all(path)?;
    Ok(())
}

pub fn rename(
    home: &Path,
    name: &str,
    from: &str,
    to: &str,
    overwrite: bool,
) -> Result<String, Error> {
    if to.contains(['/', '\\']) || matches!(to, "" | "." | "..") {
        return Err(Error::OutsideServer(to.to_string()));
    }
    let parent = Path::new(&from.replace('\\', "/"))
        .parent()
        .and_then(Path::to_str)
        .unwrap_or_default()
        .to_string();
    let target = join(&parent, to);
    transfer_to(home, name, from, &target, Transfer::Move, overwrite)?;
    Ok(target)
}

pub fn remove(home: &Path, name: &str, path: &str) -> Result<(), Error> {
    let target = existing(home, name, path)?;
    if target == root(home, name)? {
        return Err(Error::OutsideServer(path.to_string()));
    }
    erase(&target)
}

pub fn transfer(
    home: &Path,
    name: &str,
    from: &str,
    folder: &str,
    mode: Transfer,
    overwrite: bool,
) -> Result<String, Error> {
    let destination = existing(home, name, folder)?;
    if !destination.is_dir() {
        return Err(Error::NotAFolder(folder.to_string()));
    }
    let file = existing(home, name, from)?
        .file_name()
        .and_then(|file| file.to_str())
        .map(str::to_string)
        .ok_or_else(|| Error::OutsideServer(from.to_string()))?;
    let target = join(folder, &file);
    transfer_to(home, name, from, &target, mode, overwrite)?;
    Ok(target)
}

pub fn upload(
    home: &Path,
    name: &str,
    local: &Path,
    folder: &str,
    overwrite: bool,
) -> Result<String, Error> {
    let destination = existing(home, name, folder)?;
    if !destination.is_dir() {
        return Err(Error::NotAFolder(folder.to_string()));
    }
    let file = local
        .file_name()
        .and_then(|file| file.to_str())
        .ok_or_else(|| Error::FileNotFound(local.display().to_string()))?;
    let target = destination.join(file);
    let shown = join(folder, file);
    if !local.exists() {
        return Err(Error::FileNotFound(local.display().to_string()));
    }
    replace(&target, &shown, overwrite)?;
    copy(local, &target)?;
    Ok(shown)
}

pub fn download(
    home: &Path,
    name: &str,
    path: &str,
    local: &Path,
    overwrite: bool,
) -> Result<(), Error> {
    let source = existing(home, name, path)?;
    replace(local, &local.display().to_string(), overwrite)?;
    copy(&source, local)
}

fn transfer_to(
    home: &Path,
    name: &str,
    from: &str,
    to: &str,
    mode: Transfer,
    overwrite: bool,
) -> Result<(), Error> {
    let source = existing(home, name, from)?;
    let target = resolve(home, name, to)?;
    if source == root(home, name)? {
        return Err(Error::OutsideServer(from.to_string()));
    }
    if source == target {
        return Err(Error::FileExists(to.to_string()));
    }
    if target.starts_with(&source) || source.starts_with(&target) {
        return Err(Error::IntoItself(from.to_string(), to.to_string()));
    }
    replace(&target, to, overwrite)?;
    match mode {
        Transfer::Move => std::fs::rename(source, target)?,
        Transfer::Copy => copy(&source, &target)?,
    }
    Ok(())
}

fn replace(target: &Path, shown: &str, overwrite: bool) -> Result<(), Error> {
    if target.symlink_metadata().is_err() {
        return Ok(());
    }
    if !overwrite {
        return Err(Error::FileExists(shown.to_string()));
    }
    erase(target)
}

fn erase(path: &Path) -> Result<(), Error> {
    if path.symlink_metadata()?.is_dir() {
        std::fs::remove_dir_all(path)?;
    } else {
        std::fs::remove_file(path)?;
    }
    Ok(())
}

fn copy(source: &Path, target: &Path) -> Result<(), Error> {
    let kind = source.symlink_metadata()?.file_type();
    if kind.is_dir() {
        std::fs::create_dir(target)?;
        for entry in std::fs::read_dir(source)? {
            let entry = entry?;
            if !entry.file_type()?.is_symlink() {
                copy(&entry.path(), &target.join(entry.file_name()))?;
            }
        }
    } else if kind.is_file() {
        std::fs::copy(source, target)?;
    }
    Ok(())
}

fn join(folder: &str, file: &str) -> String {
    let folder = folder.trim_matches('/');
    if folder.is_empty() {
        file.to_string()
    } else {
        format!("{folder}/{file}")
    }
}

fn root(home: &Path, name: &str) -> Result<PathBuf, Error> {
    Ok(load(home, name)?.directory.join("server"))
}

pub fn existing(home: &Path, name: &str, path: &str) -> Result<PathBuf, Error> {
    let resolved = resolve(home, name, path)?;
    if resolved.symlink_metadata().is_err() {
        return Err(Error::FileNotFound(path.to_string()));
    }
    Ok(resolved)
}

fn resolve(home: &Path, name: &str, path: &str) -> Result<PathBuf, Error> {
    let mut resolved = root(home, name)?;
    for component in Path::new(&path.replace('\\', "/")).components() {
        match component {
            Component::Normal(part) => resolved.push(part),
            Component::CurDir => {}
            _ => return Err(Error::OutsideServer(path.to_string())),
        }
        if resolved
            .symlink_metadata()
            .is_ok_and(|meta| meta.file_type().is_symlink())
        {
            return Err(Error::OutsideServer(path.to_string()));
        }
    }
    Ok(resolved)
}
