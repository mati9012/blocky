use crate::activity::{Kind, record};
use std::path::{Path, PathBuf};

use crate::servers::{Error, load};

const CHOICES: [(&str, &[&str], &str); 2] = [
    (
        "gamemode",
        &["survival", "creative", "adventure", "spectator"],
        "survival, creative, adventure or spectator",
    ),
    (
        "difficulty",
        &["peaceful", "easy", "normal", "hard"],
        "peaceful, easy, normal or hard",
    ),
];
const FLAGS: [&str; 10] = [
    "pvp",
    "white-list",
    "enforce-whitelist",
    "online-mode",
    "hardcore",
    "allow-flight",
    "allow-nether",
    "spawn-monsters",
    "enable-command-block",
    "force-gamemode",
];
const NUMBERS: [(&str, u32, u32, &str); 5] = [
    ("view-distance", 3, 32, "a number from 3 to 32"),
    ("simulation-distance", 3, 32, "a number from 3 to 32"),
    ("max-players", 1, 100_000, "a number from 1 to 100000"),
    ("server-port", 1, 65_535, "a number from 1 to 65535"),
    ("spawn-protection", 0, 1_000, "a number from 0 to 1000"),
];

fn file(home: &Path, name: &str) -> Result<PathBuf, Error> {
    Ok(load(home, name)?
        .directory
        .join("server")
        .join("server.properties"))
}

pub fn read(home: &Path, name: &str) -> Result<Vec<(String, String)>, Error> {
    let path = file(home, name)?;
    let text = std::fs::read_to_string(path).unwrap_or_default();
    Ok(text.lines().filter_map(pair).collect())
}

pub fn write(home: &Path, name: &str, changes: &[(String, String)]) -> Result<(), Error> {
    for (key, value) in changes {
        validate(key, value)?;
    }
    let path = file(home, name)?;
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let mut pending: Vec<&(String, String)> = changes.iter().collect();
    let mut lines: Vec<String> = text
        .lines()
        .map(|line| match pair(line) {
            Some((key, _)) => match pending.iter().position(|(changed, _)| *changed == key) {
                Some(index) => {
                    let (key, value) = pending.remove(index);
                    format!("{key}={value}")
                }
                None => line.to_string(),
            },
            None => line.to_string(),
        })
        .collect();
    lines.extend(pending.iter().map(|(key, value)| format!("{key}={value}")));
    let temporary = path.with_extension("properties.tmp");
    std::fs::write(&temporary, lines.join("\n") + "\n")?;
    std::fs::rename(temporary, path)?;
    let keys: Vec<&str> = changes.iter().map(|(key, _)| key.as_str()).collect();
    record(
        home,
        name,
        Kind::Settings,
        format!("Saved settings: {}", keys.join(", ")),
    );
    Ok(())
}

fn pair(line: &str) -> Option<(String, String)> {
    let line = line.trim_start();
    if line.starts_with('#') || line.starts_with('!') {
        return None;
    }
    let (key, value) = line.split_once('=')?;
    Some((key.trim().to_string(), value.to_string()))
}

fn validate(key: &str, value: &str) -> Result<(), Error> {
    let invalid = |expected| {
        Err(Error::InvalidProperty {
            key: key.to_string(),
            value: value.to_string(),
            expected,
        })
    };
    let key_ok = !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '.');
    if !key_ok {
        return invalid("a key of lowercase letters, digits, - and .");
    }
    if value.contains(['\n', '\r']) {
        return invalid("a single line");
    }
    if let Some((_, options, expected)) = CHOICES.iter().find(|(name, ..)| *name == key)
        && !options.contains(&value)
    {
        return invalid(expected);
    }
    if FLAGS.contains(&key) && value != "true" && value != "false" {
        return invalid("true or false");
    }
    if let Some((_, low, high, expected)) = NUMBERS.iter().find(|(name, ..)| *name == key)
        && !value
            .parse::<u32>()
            .is_ok_and(|number| (*low..=*high).contains(&number))
    {
        return invalid(expected);
    }
    Ok(())
}
