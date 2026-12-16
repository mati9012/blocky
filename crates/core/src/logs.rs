use std::cmp::Reverse;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

use flate2::read::GzDecoder;

use crate::servers::{Error, load};

pub const LATEST: &str = "latest.log";

pub fn list(home: &Path, name: &str) -> Result<Vec<String>, Error> {
    let entries = match std::fs::read_dir(directory(home, name)?) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let mut files: Vec<String> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|file| file.ends_with(".log") || file.ends_with(".log.gz"))
        .collect();
    files.sort_by_cached_key(|file| Reverse(newest_first(file)));
    Ok(files)
}

pub fn read(home: &Path, name: &str, file: &str) -> Result<String, Error> {
    if !list(home, name)?.iter().any(|listed| listed == file) {
        return Err(Error::LogNotFound(name.to_string(), file.to_string()));
    }
    let bytes = std::fs::read(directory(home, name)?.join(file))?;
    if !file.ends_with(".gz") {
        return Ok(String::from_utf8_lossy(&bytes).into_owned());
    }
    let mut text = Vec::new();
    GzDecoder::new(&bytes[..]).read_to_end(&mut text)?;
    Ok(String::from_utf8_lossy(&text).into_owned())
}

fn directory(home: &Path, name: &str) -> Result<PathBuf, Error> {
    Ok(load(home, name)?.directory.join("server").join("logs"))
}

fn newest_first(file: &str) -> (bool, String, u32) {
    let stem = file.trim_end_matches(".gz").trim_end_matches(".log");
    let (date, number) = stem.rsplit_once('-').unwrap_or((stem, "0"));
    (
        file == LATEST,
        date.to_string(),
        number.parse().unwrap_or(0),
    )
}
