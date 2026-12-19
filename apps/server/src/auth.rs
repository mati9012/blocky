use std::collections::HashMap;
use std::net::IpAddr;
use std::path::Path;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use argon2::Argon2;
use argon2::password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash};
use blocky_core::db::{now, open};
use blocky_core::servers::Error;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const COOKIE: &str = "blocky_session";
pub const SESSION_DAYS: i64 = 30;
const ATTEMPTS: usize = 5;
const WINDOW: Duration = Duration::from_secs(60);
const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";

pub fn random_bytes<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).expect("system random source");
    bytes
}

pub fn setup_code() -> String {
    let letters: String = random_bytes::<8>()
        .iter()
        .map(|byte| CODE_ALPHABET[*byte as usize % CODE_ALPHABET.len()] as char)
        .collect();
    format!("{}-{}", &letters[..4], &letters[4..])
}

pub fn same_code(typed: &str, code: &str) -> bool {
    let normal = |text: &str| -> String {
        text.chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .map(|c| c.to_ascii_uppercase())
            .collect()
    };
    normal(typed) == normal(code)
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn token_hash(token: &str) -> String {
    hex(&Sha256::digest(token.as_bytes()))
}

pub fn has_users(home: &Path) -> Result<bool, Error> {
    Ok(open(home)?.query_row("SELECT EXISTS(SELECT 1 FROM users)", [], |row| row.get(0))?)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Viewer,
    Operator,
    Admin,
}

impl Role {
    fn as_str(self) -> &'static str {
        match self {
            Role::Viewer => "viewer",
            Role::Operator => "operator",
            Role::Admin => "admin",
        }
    }

    fn parse(text: &str) -> Role {
        match text {
            "admin" => Role::Admin,
            "operator" => Role::Operator,
            _ => Role::Viewer,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Account {
    pub id: i64,
    pub name: String,
    pub role: Role,
    pub two_factor: bool,
}

fn account(row: &rusqlite::Row) -> rusqlite::Result<Account> {
    Ok(Account {
        id: row.get(0)?,
        name: row.get(1)?,
        role: Role::parse(&row.get::<_, String>(2)?),
        two_factor: row.get(3)?,
    })
}

fn hashed(password: &str) -> Result<String, Error> {
    Ok(Argon2::default()
        .hash_password(password.as_bytes())
        .map_err(|error| Error::Io(std::io::Error::other(error.to_string())))?
        .to_string())
}

pub fn create_user(home: &Path, username: &str, password: &str, role: Role) -> Result<i64, Error> {
    let hash = hashed(password)?;
    let db = open(home)?;
    db.execute(
        "INSERT INTO users (username, password_hash, created_at, role) VALUES (?1, ?2, ?3, ?4)",
        params![username, hash, now(), role.as_str()],
    )?;
    Ok(db.last_insert_rowid())
}

pub fn users(home: &Path) -> Result<Vec<Account>, Error> {
    let db = open(home)?;
    let mut query = db.prepare(
        "SELECT id, username, role, totp_secret IS NOT NULL FROM users ORDER BY username",
    )?;
    let accounts = query.query_map([], account)?.collect::<Result<_, _>>()?;
    Ok(accounts)
}

pub fn user(home: &Path, id: i64) -> Result<Option<Account>, Error> {
    Ok(open(home)?
        .query_row(
            "SELECT id, username, role, totp_secret IS NOT NULL FROM users WHERE id = ?1",
            [id],
            account,
        )
        .optional()?)
}

pub fn taken(home: &Path, username: &str) -> Result<bool, Error> {
    Ok(open(home)?.query_row(
        "SELECT EXISTS(SELECT 1 FROM users WHERE username = ?1)",
        [username],
        |row| row.get(0),
    )?)
}

pub fn admins(home: &Path) -> Result<i64, Error> {
    Ok(open(home)?.query_row(
        "SELECT COUNT(*) FROM users WHERE role = 'admin'",
        [],
        |row| row.get(0),
    )?)
}

pub fn set_role(home: &Path, id: i64, role: Role) -> Result<(), Error> {
    open(home)?.execute(
        "UPDATE users SET role = ?1 WHERE id = ?2",
        params![role.as_str(), id],
    )?;
    Ok(())
}

pub fn set_password(home: &Path, id: i64, password: &str, keep: Option<&str>) -> Result<(), Error> {
    let hash = hashed(password)?;
    let db = open(home)?;
    db.execute(
        "UPDATE users SET password_hash = ?1 WHERE id = ?2",
        params![hash, id],
    )?;
    db.execute(
        "DELETE FROM sessions WHERE user_id = ?1 AND token_hash IS NOT ?2",
        params![id, keep.map(token_hash)],
    )?;
    Ok(())
}

pub fn totp_secret(home: &Path, id: i64) -> Result<Option<String>, Error> {
    Ok(
        open(home)?.query_row("SELECT totp_secret FROM users WHERE id = ?1", [id], |row| {
            row.get(0)
        })?,
    )
}

pub fn set_totp_secret(home: &Path, id: i64, secret: Option<&str>) -> Result<(), Error> {
    open(home)?.execute(
        "UPDATE users SET totp_secret = ?1 WHERE id = ?2",
        params![secret, id],
    )?;
    Ok(())
}

pub fn remove_user(home: &Path, id: i64) -> Result<(), Error> {
    let db = open(home)?;
    db.execute("DELETE FROM sessions WHERE user_id = ?1", [id])?;
    db.execute("DELETE FROM users WHERE id = ?1", [id])?;
    Ok(())
}

static NOBODY: LazyLock<String> =
    LazyLock::new(|| hashed("no user has this password").expect("argon2 hashes a fixed password"));

pub fn verify(home: &Path, username: &str, password: &str) -> Result<Option<i64>, Error> {
    let found: Option<(i64, String)> = open(home)?
        .query_row(
            "SELECT id, password_hash FROM users WHERE username = ?1",
            [username],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let (id, hash) = found.map_or((None, NOBODY.clone()), |(id, hash)| (Some(id), hash));
    let parsed = PasswordHash::new(&hash).ok();
    let matches = parsed.is_some_and(|parsed| {
        Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok()
    });
    Ok(id.filter(|_| matches))
}

pub fn start_session(home: &Path, user: i64) -> Result<String, Error> {
    let token = hex(&random_bytes::<32>());
    open(home)?.execute(
        "INSERT INTO sessions (token_hash, user_id, expires_at) VALUES (?1, ?2, ?3)",
        params![token_hash(&token), user, now() + SESSION_DAYS * 86400],
    )?;
    Ok(token)
}

pub fn session_user(home: &Path, token: &str) -> Result<Option<Account>, Error> {
    Ok(open(home)?
        .query_row(
            "SELECT users.id, users.username, users.role, users.totp_secret IS NOT NULL FROM sessions JOIN users ON users.id = sessions.user_id
             WHERE sessions.token_hash = ?1 AND sessions.expires_at > ?2",
            params![token_hash(token), now()],
            account,
        )
        .optional()?)
}

pub fn end_session(home: &Path, token: &str) -> Result<(), Error> {
    open(home)?.execute(
        "DELETE FROM sessions WHERE token_hash = ?1",
        [token_hash(token)],
    )?;
    Ok(())
}

#[derive(Default)]
pub struct Limiter {
    attempts: Mutex<HashMap<IpAddr, Vec<Instant>>>,
}

impl Limiter {
    pub fn allow(&self, ip: IpAddr) -> bool {
        let mut attempts = self.attempts.lock().expect("limiter lock");
        attempts.retain(|_, recent| {
            recent.retain(|at| at.elapsed() < WINDOW);
            !recent.is_empty()
        });
        let recent = attempts.entry(ip).or_default();
        if recent.len() >= ATTEMPTS {
            return false;
        }
        recent.push(Instant::now());
        true
    }
}
