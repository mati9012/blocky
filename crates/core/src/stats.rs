use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::time::Duration;

use rusqlite::params;
use serde::{Deserialize, Serialize};
use sysinfo::{Disks, Pid, ProcessRefreshKind, ProcessesToUpdate, System};

use crate::servers::{Error, load};

pub const REFRESH: Duration = Duration::from_secs(2);
pub const RECORD: Duration = Duration::from_secs(60);
const KEEP_SECONDS: i64 = 7 * 24 * 60 * 60;
const PING_TIMEOUT: Duration = Duration::from_millis(500);
const MEGABYTE: u64 = 1024 * 1024;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Players {
    pub online: u32,
    pub max: u32,
    pub names: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Usage {
    pub cpu: f32,
    pub memory_mb: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Sample {
    pub at: i64,
    pub cpu: f32,
    pub memory_mb: u64,
    pub players: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Resources {
    pub free_memory_mb: u64,
    pub total_memory_mb: u64,
    pub free_disk_mb: u64,
    pub total_disk_mb: u64,
}

pub struct Meter {
    system: Option<System>,
    cores: f32,
}

impl Default for Meter {
    fn default() -> Self {
        Self {
            system: System::new().ok(),
            cores: std::thread::available_parallelism().map_or(1, |cores| cores.get()) as f32,
        }
    }
}

impl Meter {
    pub fn usage(&mut self, pid: u32) -> Usage {
        let Some(system) = self.system.as_mut() else {
            return Usage::default();
        };
        let pid = Pid::from_u32(pid);
        system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[pid]),
            true,
            ProcessRefreshKind::nothing().with_cpu().with_memory(),
        );
        system
            .process(pid)
            .map_or_else(Usage::default, |process| Usage {
                cpu: process.cpu_usage() / self.cores,
                memory_mb: process.memory() / MEGABYTE,
            })
    }
}

pub fn resources(home: &Path) -> Resources {
    let (free_memory, total_memory) = System::new().map_or((0, 0), |mut system| {
        system.refresh_memory();
        (system.available_memory(), system.total_memory())
    });
    let home = std::path::absolute(home).unwrap_or_else(|_| home.to_path_buf());
    let disks = Disks::new_with_refreshed_list().ok();
    let disk = disks
        .iter()
        .flat_map(|disks| disks.iter())
        .filter(|disk| home.starts_with(disk.mount_point()))
        .max_by_key(|disk| disk.mount_point().as_os_str().len());
    Resources {
        free_memory_mb: free_memory / MEGABYTE,
        total_memory_mb: total_memory / MEGABYTE,
        free_disk_mb: disk.map_or(0, |disk| disk.available_space() / MEGABYTE),
        total_disk_mb: disk.map_or(0, |disk| disk.total_space() / MEGABYTE),
    }
}

pub fn port(home: &Path, server: &str) -> Result<u16, Error> {
    let saved = load(home, server)?.port;
    Ok(crate::properties::read(home, server)
        .unwrap_or_default()
        .into_iter()
        .find(|(key, _)| key == "server-port")
        .and_then(|(_, value)| value.parse().ok())
        .unwrap_or(saved))
}

pub fn ping(port: u16) -> Option<Players> {
    let mut stream =
        TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], port)), PING_TIMEOUT).ok()?;
    stream.set_read_timeout(Some(PING_TIMEOUT)).ok()?;
    stream.set_write_timeout(Some(PING_TIMEOUT)).ok()?;
    let mut handshake = vec![0];
    varint(&mut handshake, 767);
    varint(&mut handshake, 9);
    handshake.extend(b"127.0.0.1");
    handshake.extend(port.to_be_bytes());
    varint(&mut handshake, 1);
    let mut request = Vec::new();
    for packet in [handshake, vec![0]] {
        varint(&mut request, packet.len() as u32);
        request.extend(packet);
    }
    stream.write_all(&request).ok()?;
    read_varint(&mut stream)?;
    if read_varint(&mut stream)? != 0 {
        return None;
    }
    let mut json = vec![0; read_varint(&mut stream)? as usize];
    stream.read_exact(&mut json).ok()?;
    let status: Status = serde_json::from_slice(&json).ok()?;
    Some(Players {
        online: status.players.online,
        max: status.players.max,
        names: status
            .players
            .sample
            .into_iter()
            .map(|player| player.name)
            .collect(),
    })
}

#[derive(Deserialize)]
struct Status {
    players: StatusPlayers,
}

#[derive(Deserialize)]
struct StatusPlayers {
    online: u32,
    max: u32,
    #[serde(default)]
    sample: Vec<StatusPlayer>,
}

#[derive(Deserialize)]
struct StatusPlayer {
    name: String,
}

fn varint(out: &mut Vec<u8>, mut value: u32) {
    loop {
        let byte = (value & 0x7f) as u8;
        value >>= 7;
        if value == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

fn read_varint(stream: &mut impl Read) -> Option<u32> {
    let mut value = 0u32;
    for shift in (0..35).step_by(7) {
        let mut byte = [0];
        stream.read_exact(&mut byte).ok()?;
        value |= u32::from(byte[0] & 0x7f) << shift;
        if byte[0] & 0x80 == 0 {
            return Some(value);
        }
    }
    None
}

pub fn record(home: &Path, server: &str, usage: Usage, players: Option<u32>) -> Result<(), Error> {
    let db = crate::db::open(home)?;
    let now = crate::db::now();
    db.execute(
        "INSERT INTO samples (server, at, cpu, memory_mb, players) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![server, now, usage.cpu, usage.memory_mb as i64, players],
    )?;
    db.execute("DELETE FROM samples WHERE at < ?1", [now - KEEP_SECONDS])?;
    Ok(())
}

pub fn history(home: &Path, server: &str, seconds: i64, points: i64) -> Result<Vec<Sample>, Error> {
    load(home, server)?;
    let db = crate::db::open(home)?;
    let since = crate::db::now() - seconds;
    let width = (seconds / points).max(1);
    let mut query = db.prepare(
        "SELECT MAX(at), AVG(cpu), AVG(memory_mb), CAST(ROUND(AVG(players)) AS INTEGER)
         FROM samples WHERE server = ?1 AND at >= ?2
         GROUP BY (at - ?2) / ?3 ORDER BY 1",
    )?;
    let rows = query.query_map(params![server, since, width], |row| {
        Ok(Sample {
            at: row.get(0)?,
            cpu: row.get::<_, f64>(1)? as f32,
            memory_mb: row.get::<_, f64>(2)?.round() as u64,
            players: row.get(3)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn latest(home: &Path, server: &str) -> Result<Option<Sample>, Error> {
    load(home, server)?;
    let db = crate::db::open(home)?;
    let mut query = db.prepare(
        "SELECT at, cpu, memory_mb, players FROM samples WHERE server = ?1 ORDER BY at DESC, rowid DESC LIMIT 1",
    )?;
    let mut rows = query.query_map([server], |row| {
        Ok(Sample {
            at: row.get(0)?,
            cpu: row.get(1)?,
            memory_mb: row.get::<_, i64>(2)? as u64,
            players: row.get(3)?,
        })
    })?;
    Ok(rows.next().transpose()?)
}

#[cfg(test)]
mod tests {
    #[test]
    fn varint_round_trips() {
        for value in [0, 1, 127, 128, 255, 25565, 2_097_151, u32::MAX] {
            let mut bytes = Vec::new();
            super::varint(&mut bytes, value);
            assert_eq!(super::read_varint(&mut bytes.as_slice()), Some(value));
        }
    }
}
