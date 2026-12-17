use std::path::Path;

use rusqlite::params;
use serde::Serialize;

use crate::servers::Error;

const KEEP_SECONDS: i64 = 30 * 24 * 60 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Started,
    Stopped,
    Crashed,
    Restarting,
    Joined,
    Left,
    Backup,
    Plugin,
    Created,
    Settings,
    Failed,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Started => "started",
            Kind::Stopped => "stopped",
            Kind::Crashed => "crashed",
            Kind::Restarting => "restarting",
            Kind::Joined => "joined",
            Kind::Left => "left",
            Kind::Backup => "backup",
            Kind::Plugin => "plugin",
            Kind::Created => "created",
            Kind::Settings => "settings",
            Kind::Failed => "failed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub id: i64,
    pub server: String,
    pub at: i64,
    pub kind: String,
    pub message: String,
    pub important: bool,
}

pub fn important(kind: &str) -> bool {
    kind == Kind::Crashed.as_str() || kind == Kind::Failed.as_str()
}

pub fn record(home: &Path, server: &str, kind: Kind, message: impl Into<String>) {
    let _ = try_record(home, server, kind, &message.into());
}

fn try_record(home: &Path, server: &str, kind: Kind, message: &str) -> Result<(), Error> {
    let db = crate::db::open(home)?;
    let now = crate::db::now();
    db.execute(
        "INSERT INTO activity (server, at, kind, message) VALUES (?1, ?2, ?3, ?4)",
        params![server, now, kind.as_str(), message],
    )?;
    db.execute("DELETE FROM activity WHERE at < ?1", [now - KEEP_SECONDS])?;
    Ok(())
}

pub fn list(
    home: &Path,
    server: Option<&str>,
    important_only: bool,
    limit: u32,
) -> Result<Vec<Entry>, Error> {
    let db = crate::db::open(home)?;
    let mut query = db.prepare(
        "SELECT id, server, at, kind, message FROM activity
         WHERE (?1 IS NULL OR server = ?1) AND (?2 = 0 OR kind IN ('crashed', 'failed'))
         ORDER BY id DESC LIMIT ?3",
    )?;
    let rows = query.query_map(params![server, important_only, limit], |row| {
        let kind: String = row.get(3)?;
        Ok(Entry {
            id: row.get(0)?,
            server: row.get(1)?,
            at: row.get(2)?,
            important: important(&kind),
            kind,
            message: row.get(4)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn crashed(status: std::process::ExitStatus) -> String {
    match status.code() {
        Some(code) => format!("Crashed with exit code {code}"),
        None => "Crashed".to_string(),
    }
}

pub fn player(line: &str) -> Option<(Kind, &str)> {
    let (rest, kind) = line
        .strip_suffix(" joined the game")
        .map(|rest| (rest, Kind::Joined))
        .or_else(|| {
            line.strip_suffix(" left the game")
                .map(|rest| (rest, Kind::Left))
        })?;
    let (before, name) = rest.rsplit_once(' ').unwrap_or(("", rest));
    let valid = (1..=16).contains(&name.len())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    (valid && (before.is_empty() || before.ends_with("]:"))).then_some((kind, name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_players_from_console_lines_but_not_from_chat() {
        assert_eq!(player("Alex joined the game"), Some((Kind::Joined, "Alex")));
        assert_eq!(
            player("[12:00:01] [Server thread/INFO]: Steve_2 left the game"),
            Some((Kind::Left, "Steve_2"))
        );
        assert_eq!(
            player("[12:00:01] [Server thread/INFO]: <bob> Alex joined the game"),
            None
        );
        assert_eq!(
            player("[12:00:01] [Server thread/INFO]: Done (1.0s)!"),
            None
        );
    }
}
