use crate::activity::{Kind, record};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::ServerStatus;
use crate::servers::{Error, load};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backup {
    pub name: String,
    pub size: u64,
    pub automatic: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Schedule {
    pub every_hours: u32,
    pub keep: u32,
}

pub const EVERY_HOURS: [u32; 5] = [1, 3, 6, 12, 24];
const AUTOMATIC: &str = "-auto";

pub fn list(home: &Path, server: &str) -> Result<Vec<Backup>, Error> {
    load(home, server)?;
    let folder = folder(home, server);
    if !folder.is_dir() {
        return Ok(Vec::new());
    }
    let mut backups = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if name.ends_with(".zip") && entry.file_type()?.is_file() {
            backups.push(Backup {
                automatic: name.contains(AUTOMATIC),
                name,
                size: entry.metadata()?.len(),
            });
        }
    }
    let stem = |backup: &Backup| backup.name.trim_end_matches(".zip").to_string();
    backups.sort_by_key(|backup| std::cmp::Reverse(stem(backup)));
    Ok(backups)
}

fn noted<T>(
    home: &Path,
    server: &str,
    result: Result<T, Error>,
    done: impl FnOnce(&T) -> String,
) -> Result<T, Error> {
    match &result {
        Ok(value) => record(home, server, Kind::Backup, done(value)),
        Err(Error::Running(_) | Error::BackupNotFound(..)) => {}
        Err(error) => record(
            home,
            server,
            Kind::Failed,
            format!("Backup failed: {error}"),
        ),
    }
    result
}

pub fn create(home: &Path, server: &str) -> Result<Backup, Error> {
    noted(home, server, archive(home, server), |backup| {
        format!("Created backup {}", backup.name)
    })
}

fn archive(home: &Path, server: &str) -> Result<Backup, Error> {
    let source = stopped(home, server)?;
    write(home, server, &source, "")
}

pub fn schedule(home: &Path, server: &str) -> Result<Option<Schedule>, Error> {
    load(home, server)?;
    crate::db::schedule(home, server)
}

pub fn set_schedule(home: &Path, server: &str, schedule: Option<Schedule>) -> Result<(), Error> {
    load(home, server)?;
    if schedule
        .is_some_and(|schedule| !EVERY_HOURS.contains(&schedule.every_hours) || schedule.keep == 0)
    {
        return Err(Error::InvalidSchedule);
    }
    crate::db::set_schedule(home, server, schedule)?;
    let done = match schedule {
        Some(Schedule { every_hours, keep }) => {
            format!("Automatic backups every {every_hours} h, keeping {keep}")
        }
        None => "Automatic backups off".to_string(),
    };
    record(home, server, Kind::Backup, done);
    Ok(())
}

pub(crate) fn due(home: &Path, server: &str) -> Result<bool, Error> {
    let Some(schedule) = crate::db::schedule(home, server)? else {
        return Ok(false);
    };
    let newest = match list(home, server)?
        .into_iter()
        .find(|backup| backup.automatic)
    {
        Some(backup) => Some(
            folder(home, server)
                .join(backup.name)
                .metadata()?
                .modified()?,
        ),
        None => None,
    };
    let every = Duration::from_secs(u64::from(schedule.every_hours) * 3600);
    Ok(newest.is_none_or(|at| SystemTime::now().duration_since(at).unwrap_or_default() >= every))
}

pub(crate) fn snapshot(home: &Path, server: &str) -> Result<Backup, Error> {
    let written = load(home, server)
        .and_then(|found| write(home, server, &found.directory.join("server"), AUTOMATIC));
    let backup = noted(home, server, written, |backup| {
        format!("Created automatic backup {}", backup.name)
    })?;
    if let Some(schedule) = crate::db::schedule(home, server)? {
        let automatic = list(home, server)?
            .into_iter()
            .filter(|backup| backup.automatic);
        for old in automatic.skip(schedule.keep as usize) {
            std::fs::remove_file(folder(home, server).join(old.name))?;
        }
    }
    Ok(backup)
}

fn write(home: &Path, server: &str, source: &Path, suffix: &str) -> Result<Backup, Error> {
    let folder = folder(home, server);
    std::fs::create_dir_all(&folder)?;
    let stamp = format!("{}{suffix}", stamp(crate::db::now()));
    let mut name = format!("{stamp}.zip");
    let mut copy = 1;
    while folder.join(&name).exists() {
        name = format!("{stamp}-{copy}.zip");
        copy += 1;
    }
    let partial = folder.join(format!("{name}.part"));
    let written = std::fs::File::create(&partial)
        .map_err(Error::from)
        .and_then(|file| zip_folder(source, std::io::BufWriter::new(file)).map_err(Error::from));
    if let Err(error) = written {
        let _ = std::fs::remove_file(&partial);
        return Err(error);
    }
    std::fs::rename(&partial, folder.join(&name))?;
    let size = folder.join(&name).metadata()?.len();
    Ok(Backup {
        automatic: !suffix.is_empty(),
        name,
        size,
    })
}

pub fn restore(home: &Path, server: &str, backup: &str) -> Result<Backup, Error> {
    noted(home, server, unpack(home, server, backup), |_| {
        format!("Restored backup {backup}")
    })
}

fn unpack(home: &Path, server: &str, backup: &str) -> Result<Backup, Error> {
    let target = stopped(home, server)?;
    let archive = existing(home, server, backup)?;
    let safety = create(home, server)?;
    let parent = target.parent().expect("server folder has a parent");
    let incoming = parent.join("server.restoring");
    let previous = parent.join("server.previous");
    for leftover in [&incoming, &previous] {
        if leftover.exists() {
            std::fs::remove_dir_all(leftover)?;
        }
    }
    let unpacked = std::fs::File::open(&archive)
        .map_err(Error::from)
        .and_then(|file| zip::ZipArchive::new(file).map_err(broken))
        .and_then(|mut zip| zip.extract(&incoming).map_err(broken));
    if let Err(error) = unpacked {
        let _ = std::fs::remove_dir_all(&incoming);
        return Err(error);
    }
    std::fs::rename(&target, &previous)?;
    if let Err(error) = std::fs::rename(&incoming, &target) {
        std::fs::rename(&previous, &target)?;
        return Err(error.into());
    }
    std::fs::remove_dir_all(&previous)?;
    Ok(safety)
}

pub fn remove(home: &Path, server: &str, backup: &str) -> Result<(), Error> {
    std::fs::remove_file(existing(home, server, backup)?)?;
    record(
        home,
        server,
        Kind::Backup,
        format!("Deleted backup {backup}"),
    );
    Ok(())
}

pub fn zip_folder<W: Write>(folder: &Path, out: W) -> std::io::Result<()> {
    let mut zip = zip::ZipWriter::new_stream(out);
    let mut pending: Vec<(PathBuf, String)> = vec![(folder.to_path_buf(), String::new())];
    while let Some((directory, prefix)) = pending.pop() {
        for entry in std::fs::read_dir(&directory)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            let Ok(file) = entry.file_name().into_string() else {
                continue;
            };
            let inside = format!("{prefix}{file}");
            let options = zip::write::SimpleFileOptions::default()
                .large_file(kind.is_file() && entry.metadata()?.len() > u32::MAX.into());
            if kind.is_dir() {
                zip.add_directory(inside.as_str(), options)
                    .map_err(std::io::Error::other)?;
                pending.push((entry.path(), format!("{inside}/")));
            } else if kind.is_file() {
                zip.start_file(inside.as_str(), options)
                    .map_err(std::io::Error::other)?;
                std::io::copy(&mut std::fs::File::open(entry.path())?, &mut zip)?;
            }
        }
    }
    zip.finish().map_err(std::io::Error::other)?.flush()
}

fn broken(error: zip::result::ZipError) -> Error {
    Error::Io(std::io::Error::other(error))
}

pub(crate) fn folder(home: &Path, server: &str) -> PathBuf {
    home.join("backups").join(server)
}

pub(crate) fn stopped(home: &Path, server: &str) -> Result<PathBuf, Error> {
    let found = load(home, server)?;
    if matches!(
        found.status,
        ServerStatus::Starting | ServerStatus::Running | ServerStatus::Stopping
    ) {
        return Err(Error::Running(server.to_string()));
    }
    Ok(found.directory.join("server"))
}

fn existing(home: &Path, server: &str, backup: &str) -> Result<PathBuf, Error> {
    load(home, server)?;
    let path = folder(home, server).join(backup);
    let plain = !backup.contains(['/', '\\']) && backup.ends_with(".zip");
    if !plain || !path.is_file() {
        return Err(Error::BackupNotFound(
            server.to_string(),
            backup.to_string(),
        ));
    }
    Ok(path)
}

fn stamp(seconds: i64) -> String {
    let days = seconds.div_euclid(86_400);
    let time = seconds.rem_euclid(86_400);
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}_{:02}-{:02}-{:02}",
        time / 3600,
        time % 3600 / 60,
        time % 60
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn stamp_is_utc_calendar_time() {
        assert_eq!(super::stamp(0), "1970-01-01_00-00-00");
        assert_eq!(super::stamp(951_782_400), "2000-02-29_00-00-00");
        assert_eq!(super::stamp(1_797_465_802), "2026-12-17_00-03-22");
    }
}
