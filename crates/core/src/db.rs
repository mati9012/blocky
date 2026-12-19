use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::backups::Schedule;
use crate::servers::Error;
use crate::{MinecraftServer, ServerId, ServerStatus};

const HEARTBEAT: Duration = Duration::from_secs(5);
const STALE_SECONDS: i64 = 15;

const MIGRATIONS: [&str; 10] = [
    "CREATE TABLE servers (
    name TEXT PRIMARY KEY,
    version TEXT NOT NULL,
    server_type TEXT NOT NULL,
    runtime TEXT NOT NULL,
    status TEXT NOT NULL,
    memory_mb INTEGER NOT NULL,
    port INTEGER NOT NULL,
    directory TEXT NOT NULL,
    owner TEXT,
    heartbeat INTEGER
)",
    "CREATE TABLE users (
    id INTEGER PRIMARY KEY,
    username TEXT NOT NULL UNIQUE,
    password_hash TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE TABLE sessions (
    token_hash TEXT PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    expires_at INTEGER NOT NULL
)",
    "CREATE TABLE samples (
    server TEXT NOT NULL,
    at INTEGER NOT NULL,
    cpu REAL NOT NULL,
    memory_mb INTEGER NOT NULL,
    players INTEGER
);
CREATE INDEX samples_by_server ON samples (server, at)",
    "CREATE TABLE activity (
    id INTEGER PRIMARY KEY,
    server TEXT NOT NULL,
    at INTEGER NOT NULL,
    kind TEXT NOT NULL,
    message TEXT NOT NULL
);
CREATE INDEX activity_by_server ON activity (server, id)",
    "ALTER TABLE users ADD COLUMN role TEXT NOT NULL DEFAULT 'admin'",
    "ALTER TABLE servers ADD COLUMN backup_every_hours INTEGER;
ALTER TABLE servers ADD COLUMN backup_keep INTEGER",
    "CREATE TABLE downloads (
    server TEXT NOT NULL,
    file TEXT NOT NULL,
    project TEXT NOT NULL,
    version TEXT NOT NULL,
    PRIMARY KEY (server, file)
)",
    "ALTER TABLE users ADD COLUMN totp_secret TEXT",
    "CREATE TABLE panels (
    id INTEGER PRIMARY KEY,
    url TEXT NOT NULL UNIQUE,
    username TEXT NOT NULL,
    token TEXT NOT NULL
)",
    "ALTER TABLE downloads ADD COLUMN icon TEXT",
];

pub fn open(home: &Path) -> Result<Connection, Error> {
    std::fs::create_dir_all(home)?;
    let mut db = Connection::open(home.join("blocky.db"))?;
    db.busy_timeout(Duration::from_secs(5))?;
    db.pragma_update(None, "journal_mode", "WAL")?;
    let version: i64 = db.pragma_query_value(None, "user_version", |row| row.get(0))?;
    for (index, migration) in MIGRATIONS.iter().enumerate().skip(version as usize) {
        let transaction = db.transaction()?;
        transaction.execute_batch(migration)?;
        transaction.pragma_update(None, "user_version", (index + 1) as i64)?;
        transaction.commit()?;
    }
    import_metadata(home, &db)?;
    Ok(db)
}

fn import_metadata(home: &Path, db: &Connection) -> Result<(), Error> {
    let Ok(entries) = std::fs::read_dir(home.join("servers")) else {
        return Ok(());
    };
    for entry in entries {
        let metadata = entry?.path().join("metadata.json");
        if !metadata.exists() {
            continue;
        }
        let server: MinecraftServer = serde_json::from_slice(&std::fs::read(&metadata)?)?;
        insert(db, &server)?;
        std::fs::remove_file(metadata)?;
    }
    Ok(())
}

fn text<T: Serialize>(value: &T) -> Result<String, Error> {
    Ok(serde_json::to_value(value)?
        .as_str()
        .unwrap_or_default()
        .to_string())
}

fn parse<T: DeserializeOwned>(row: &Row, column: &str) -> rusqlite::Result<T> {
    let value: String = row.get(column)?;
    serde_json::from_value(serde_json::Value::String(value)).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(error))
    })
}

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs() as i64)
}

fn server(row: &Row) -> rusqlite::Result<MinecraftServer> {
    let name: String = row.get("name")?;
    let directory: String = row.get("directory")?;
    let mut status: ServerStatus = parse(row, "status")?;
    let alive = row
        .get::<_, Option<i64>>("heartbeat")?
        .is_some_and(|beat| now() - beat <= STALE_SECONDS);
    if !alive
        && matches!(
            status,
            ServerStatus::Starting | ServerStatus::Running | ServerStatus::Stopping
        )
    {
        status = ServerStatus::Stopped;
    }
    Ok(MinecraftServer {
        id: ServerId(name.clone()),
        name,
        version: row.get("version")?,
        server_type: parse(row, "server_type")?,
        runtime: parse(row, "runtime")?,
        status,
        memory_mb: row.get("memory_mb")?,
        port: row.get("port")?,
        directory: directory.into(),
    })
}

pub(crate) fn insert(db: &Connection, server: &MinecraftServer) -> Result<bool, Error> {
    let added = db.execute(
        "INSERT OR IGNORE INTO servers (name, version, server_type, runtime, status, memory_mb, port, directory)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            server.name,
            server.version,
            text(&server.server_type)?,
            text(&server.runtime)?,
            text(&server.status)?,
            server.memory_mb,
            server.port,
            server.directory.to_string_lossy(),
        ],
    )?;
    Ok(added == 1)
}

pub(crate) fn load(home: &Path, name: &str) -> Result<Option<MinecraftServer>, Error> {
    Ok(open(home)?
        .query_row("SELECT * FROM servers WHERE name = ?1", [name], server)
        .optional()?)
}

pub(crate) fn list(home: &Path) -> Result<Vec<MinecraftServer>, Error> {
    let db = open(home)?;
    let mut query = db.prepare("SELECT * FROM servers ORDER BY name")?;
    let servers = query.query_map([], server)?.collect::<Result<_, _>>()?;
    Ok(servers)
}

pub(crate) fn forget(home: &Path, name: &str) -> Result<(), Error> {
    let mut db = open(home)?;
    let transaction = db.transaction()?;
    transaction.execute("DELETE FROM samples WHERE server = ?1", [name])?;
    transaction.execute("DELETE FROM activity WHERE server = ?1", [name])?;
    transaction.execute("DELETE FROM downloads WHERE server = ?1", [name])?;
    transaction.execute("DELETE FROM servers WHERE name = ?1", [name])?;
    transaction.commit()?;
    Ok(())
}

pub(crate) fn schedule(home: &Path, name: &str) -> Result<Option<Schedule>, Error> {
    let found: Option<(Option<u32>, Option<u32>)> = open(home)?
        .query_row(
            "SELECT backup_every_hours, backup_keep FROM servers WHERE name = ?1",
            [name],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    Ok(match found {
        Some((Some(every_hours), Some(keep))) => Some(Schedule { every_hours, keep }),
        _ => None,
    })
}

pub(crate) fn set_schedule(
    home: &Path,
    name: &str,
    schedule: Option<Schedule>,
) -> Result<(), Error> {
    open(home)?.execute(
        "UPDATE servers SET backup_every_hours = ?1, backup_keep = ?2 WHERE name = ?3",
        params![
            schedule.map(|schedule| schedule.every_hours),
            schedule.map(|schedule| schedule.keep),
            name
        ],
    )?;
    Ok(())
}

pub(crate) fn downloads(home: &Path, server: &str) -> Result<Vec<(String, String, String)>, Error> {
    let db = open(home)?;
    let mut query =
        db.prepare("SELECT file, project, version FROM downloads WHERE server = ?1 ORDER BY file")?;
    let rows = query
        .query_map([server], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<Result<_, _>>()?;
    Ok(rows)
}

pub(crate) fn remember_download(
    home: &Path,
    server: &str,
    file: &str,
    project: &str,
    version: &str,
    icon: Option<&str>,
) -> Result<(), Error> {
    open(home)?.execute(
        "INSERT OR REPLACE INTO downloads (server, file, project, version, icon) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![server, file, project, version, icon],
    )?;
    Ok(())
}

pub(crate) fn icons(home: &Path, server: &str) -> Result<Vec<(String, String)>, Error> {
    let db = open(home)?;
    let mut query =
        db.prepare("SELECT file, icon FROM downloads WHERE server = ?1 AND icon IS NOT NULL")?;
    let rows = query
        .query_map([server], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    Ok(rows)
}

pub(crate) fn forget_download(home: &Path, server: &str, file: &str) -> Result<(), Error> {
    open(home)?.execute(
        "DELETE FROM downloads WHERE server = ?1 AND file = ?2",
        params![server, file],
    )?;
    Ok(())
}

pub(crate) fn set_status(home: &Path, name: &str, status: ServerStatus) -> Result<(), Error> {
    open(home)?.execute(
        "UPDATE servers SET status = ?1 WHERE name = ?2",
        params![text(&status)?, name],
    )?;
    Ok(())
}

pub struct Lease {
    home: std::path::PathBuf,
    name: String,
    owner: String,
    stop: Arc<AtomicBool>,
    beating: Option<JoinHandle<()>>,
}

pub(crate) fn claim(home: &Path, name: &str) -> Result<Lease, Error> {
    let app = std::env::current_exe()
        .ok()
        .and_then(|path| {
            path.file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| "blocky".to_string());
    let owner = format!("{app} (pid {})", std::process::id());
    let db = open(home)?;
    let claimed = db.execute(
        "UPDATE servers SET owner = ?1, heartbeat = ?2
         WHERE name = ?3 AND (owner IS NULL OR owner = ?1 OR heartbeat IS NULL OR heartbeat < ?2 - ?4)",
        params![owner, now(), name, STALE_SECONDS],
    )?;
    if claimed == 0 {
        let holder: Option<String> = db
            .query_row("SELECT owner FROM servers WHERE name = ?1", [name], |row| {
                row.get(0)
            })
            .optional()?
            .flatten();
        return Err(match holder {
            Some(holder) => Error::Busy(name.to_string(), holder),
            None => Error::NotFound(name.to_string()),
        });
    }
    let stop = Arc::new(AtomicBool::new(false));
    let beating = {
        let (home, name, owner, stop) = (
            home.to_path_buf(),
            name.to_string(),
            owner.clone(),
            stop.clone(),
        );
        std::thread::spawn(move || {
            let mut waited = Duration::ZERO;
            while !stop.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(100));
                waited += Duration::from_millis(100);
                if waited >= HEARTBEAT {
                    waited = Duration::ZERO;
                    if let Ok(db) = open(&home) {
                        let _ = db.execute(
                            "UPDATE servers SET heartbeat = ?1 WHERE name = ?2 AND owner = ?3",
                            params![now(), name, owner],
                        );
                    }
                }
            }
        })
    };
    Ok(Lease {
        home: home.to_path_buf(),
        name: name.to_string(),
        owner,
        stop,
        beating: Some(beating),
    })
}

impl Drop for Lease {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(beating) = self.beating.take() {
            let _ = beating.join();
        }
        if let Ok(db) = open(&self.home) {
            let _ = db.execute(
                "UPDATE servers SET owner = NULL, heartbeat = NULL WHERE name = ?1 AND owner = ?2",
                params![self.name, self.owner],
            );
        }
    }
}
