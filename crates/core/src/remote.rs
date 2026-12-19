use std::path::Path;

use reqwest::StatusCode;
use reqwest::header::{COOKIE, SET_COOKIE};
use rusqlite::params;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::db::open;
use crate::servers::{Error, USER_AGENT};

const SESSION_COOKIE: &str = "blocky_session";

#[derive(Debug, Clone, PartialEq)]
pub struct Panel {
    pub id: i64,
    pub url: String,
    pub username: String,
    token: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct RemoteServer {
    pub name: String,
    #[serde(default)]
    pub version: String,
    pub status: String,
}

impl Panel {
    pub fn cookie(&self) -> String {
        format!("{SESSION_COOKIE}={}", self.token)
    }

    pub fn console_url(&self, server: &str) -> String {
        let socket = self
            .url
            .replacen("https://", "wss://", 1)
            .replacen("http://", "ws://", 1);
        format!("{socket}/ws/servers/{server}")
    }

    pub fn page(&self, server: &str) -> String {
        format!("{}/#/servers/{server}", self.url)
    }
}

fn client() -> Result<reqwest::Client, Error> {
    Ok(reqwest::Client::builder().user_agent(USER_AGENT).build()?)
}

async fn refusal(panel: &str, response: reqwest::Response) -> Error {
    let status = response.status();
    let body: Value = response.json().await.unwrap_or_default();
    if body["two_factor"] == true {
        return Error::CodeNeeded;
    }
    let message = body["error"]
        .as_str()
        .map_or_else(|| format!("{panel} answered {status}"), str::to_string);
    if status == StatusCode::UNAUTHORIZED {
        Error::SignedOut(panel.to_string(), message)
    } else {
        Error::Refused(message)
    }
}

pub async fn sign_in(
    home: &Path,
    url: &str,
    username: &str,
    password: &str,
    code: &str,
) -> Result<Panel, Error> {
    let url = url.trim().trim_end_matches('/').to_string();
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err(Error::Refused(
            "the panel address must start with http:// or https://".into(),
        ));
    }
    let response = client()?
        .post(format!("{url}/api/v1/login"))
        .json(&json!({ "username": username.trim(), "password": password, "code": code }))
        .send()
        .await?;
    if !response.status().is_success() {
        return Err(match refusal(&url, response).await {
            Error::SignedOut(_, message) => Error::Refused(message),
            other => other,
        });
    }
    let token = response
        .headers()
        .get_all(SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .find_map(|cookie| {
            cookie
                .strip_prefix(&format!("{SESSION_COOKIE}="))?
                .split(';')
                .next()
                .map(str::to_string)
        })
        .ok_or_else(|| Error::Refused(format!("{url} did not start a session")))?;
    let db = open(home)?;
    db.execute(
        "INSERT INTO panels (url, username, token) VALUES (?1, ?2, ?3)
         ON CONFLICT (url) DO UPDATE SET username = excluded.username, token = excluded.token",
        params![url, username.trim(), token],
    )?;
    let id = db.query_row("SELECT id FROM panels WHERE url = ?1", [&url], |row| {
        row.get(0)
    })?;
    Ok(Panel {
        id,
        url,
        username: username.trim().to_string(),
        token,
    })
}

pub fn panels(home: &Path) -> Result<Vec<Panel>, Error> {
    let db = open(home)?;
    let mut query = db.prepare("SELECT id, url, username, token FROM panels ORDER BY url")?;
    let panels = query
        .query_map([], |row| {
            Ok(Panel {
                id: row.get(0)?,
                url: row.get(1)?,
                username: row.get(2)?,
                token: row.get(3)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(panels)
}

pub fn forget(home: &Path, panel: &Panel) -> Result<(), Error> {
    open(home)?.execute("DELETE FROM panels WHERE id = ?1", [panel.id])?;
    Ok(())
}

pub async fn servers(panel: &Panel) -> Result<Vec<RemoteServer>, Error> {
    let response = client()?
        .get(format!("{}/api/v1/servers", panel.url))
        .header(COOKIE, panel.cookie())
        .send()
        .await?;
    if !response.status().is_success() {
        return Err(refusal(&panel.url, response).await);
    }
    Ok(response.json().await?)
}

pub async fn act(panel: &Panel, server: &str, action: &str) -> Result<(), Error> {
    let response = client()?
        .post(format!("{}/api/v1/servers/{server}/{action}", panel.url))
        .header(COOKIE, panel.cookie())
        .send()
        .await?;
    if !response.status().is_success() {
        return Err(refusal(&panel.url, response).await);
    }
    Ok(())
}
