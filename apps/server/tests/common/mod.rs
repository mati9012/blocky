#![allow(dead_code)]

use std::ffi::OsStr;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use serde_json::json;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

pub fn home(test: &str) -> PathBuf {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("server-{test}"));
    let _ = std::fs::remove_dir_all(&home);
    home
}

pub fn fake_java() -> PathBuf {
    assert_cmd::cargo::cargo_bin("blocky-server")
        .parent()
        .unwrap()
        .join("examples")
        .join(format!("fake_java{}", std::env::consts::EXE_SUFFIX))
}

pub fn add_server(home: &Path, name: &str) {
    let directory = home.join("servers").join(name);
    std::fs::create_dir_all(directory.join("server")).unwrap();
    std::fs::write(
        directory.join("metadata.json"),
        format!(
            r#"{{"id":"{name}","name":"{name}","version":"1.21.4","server_type":"paper","runtime":"local","status":"stopped","memory_mb":2048,"port":25565,"directory":{directory:?}}}"#
        ),
    )
    .unwrap();
}

pub struct Panel {
    child: Child,
    pub url: String,
    pub code: Option<String>,
}

impl Panel {
    pub fn start(home: &Path) -> Panel {
        Panel::start_with(home, "http://127.0.0.1:9")
    }

    pub fn start_with(home: &Path, api: &str) -> Panel {
        Panel::launch(home, api, &[])
    }

    pub fn launch(home: &Path, api: &str, extra: &[&OsStr]) -> Panel {
        let mut child = Command::new(assert_cmd::cargo::cargo_bin("blocky-server"))
            .arg("--home")
            .arg(home)
            .args(extra)
            .args(["--api", api])
            .args(["--host", "127.0.0.1", "--port", "0", "--java"])
            .arg(fake_java())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let first = lines.next().unwrap().unwrap();
        let url = first
            .strip_prefix("Blocky server listening on ")
            .unwrap()
            .to_string();
        let code = lines
            .next()
            .and_then(Result::ok)
            .and_then(|line| line.strip_prefix("Setup code: ").map(str::to_string));
        std::thread::spawn(move || lines.for_each(drop));
        Panel { child, url, code }
    }

    pub fn api(&self, path: &str) -> String {
        format!("{}/api/v1{path}", self.url)
    }
}

impl Drop for Panel {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .cookie_store(true)
        .build()
        .unwrap()
}

pub const PASSWORD: &str = "test-password-1";

pub async fn create_admin(panel: &Panel) -> reqwest::Client {
    let client = client();
    let response = client
        .post(panel.api("/setup"))
        .json(&serde_json::json!({
            "code": panel.code.clone().unwrap(),
            "username": "admin",
            "password": PASSWORD,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    client
}

pub fn fake_api() -> String {
    serve_routes(|base| {
        vec![
            (
                "/v3/projects/paper".into(),
                br#"{"versions":{"1.21":["1.21.4","1.21"],"26.1":["26.1.2"]}}"#.to_vec(),
            ),
            (
                "/v3/projects/paper/versions/1.21.4/builds/latest".into(),
                format!(r#"{{"downloads":{{"server:default":{{"url":"{base}/paper.jar"}}}}}}"#)
                    .into_bytes(),
            ),
            ("/paper.jar".into(), b"paper-jar".to_vec()),
            (
                "/v2/versions/game".into(),
                br#"[{"version":"1.21.4","stable":true}]"#.to_vec(),
            ),
            (
                "/v2/versions/loader".into(),
                br#"[{"version":"0.16.10","stable":true}]"#.to_vec(),
            ),
            (
                "/v2/versions/installer".into(),
                br#"[{"version":"1.0.1","stable":true}]"#.to_vec(),
            ),
            (
                "/v2/versions/loader/1.21.4/0.16.10/1.0.1/server/jar".into(),
                b"fabric-jar".to_vec(),
            ),
            (
                "/mc/game/version_manifest_v2.json".into(),
                format!(
                    r#"{{"versions":[{{"id":"1.21.4","type":"release","url":"{base}/1.21.4.json"}}]}}"#
                )
                .into_bytes(),
            ),
        ]
    })
}

pub fn serve_routes(routes: impl FnOnce(&str) -> Vec<(String, Vec<u8>)>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let routes = routes(&base);
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(&stream);
            let mut request = String::new();
            reader.read_line(&mut request).unwrap();
            let path = request
                .split_whitespace()
                .nth(1)
                .unwrap_or_default()
                .to_string();
            let mut header = String::new();
            while reader.read_line(&mut header).unwrap() > 2 {
                header.clear();
            }
            let (status, body) = routes
                .iter()
                .find(|(route, _)| *route == path || path.split('?').next() == Some(route.as_str()))
                .map_or(("404 Not Found", &[][..]), |(_, body)| {
                    ("200 OK", &body[..])
                });
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(head.as_bytes()).unwrap();
            stream.write_all(body).unwrap();
        }
    });
    base
}

pub fn session(
    client_cookie: &str,
    panel: &Panel,
    name: &str,
) -> tokio_tungstenite::tungstenite::http::Request<()> {
    let mut request = format!("{}/ws/servers/{name}", panel.url.replace("http", "ws"))
        .into_client_request()
        .unwrap();
    request
        .headers_mut()
        .insert("cookie", client_cookie.parse().unwrap());
    request
}

pub async fn login_cookie(panel: &Panel) -> String {
    let response = reqwest::Client::new()
        .post(panel.api("/login"))
        .json(&json!({"username": "admin", "password": PASSWORD}))
        .send()
        .await
        .unwrap();
    response.headers()["set-cookie"]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string()
}

pub const PAPER_FILTER: &str =
    "loaders=%5B%22paper%22%2C%22spigot%22%2C%22bukkit%22%5D&game_versions=%5B%221.21.4%22%5D";

pub const PAPER_FACETS: &str =
    r#"[["project_type:plugin"],["categories:paper","categories:spigot","categories:bukkit"]]"#;

pub fn search_path(query: &str, index: &str, offset: u64, facets: &str) -> String {
    let url = reqwest::Url::parse_with_params(
        "http://fake/v2/search",
        &[
            ("query", query),
            ("index", index),
            ("offset", &offset.to_string()),
            ("limit", "20"),
            ("facets", facets),
        ],
    )
    .unwrap();
    format!("{}?{}", url.path(), url.query().unwrap())
}

pub fn modrinth_api() -> String {
    serve_routes(|base| {
        let version = |id: &str, project: &str, number: &str, file: &str, needs: &str| {
            format!(
                r#"[{{"id":"{id}","project_id":"{project}","version_number":"{number}","files":[{{"url":"{base}/files/{file}","filename":"{file}","primary":true}}],"dependencies":[{needs}]}}]"#
            )
            .into_bytes()
        };
        vec![
            (
                search_path("", "downloads", 20, PAPER_FACETS),
                br#"{"total_hits":45,"hits":[{"slug":"pagetwo","title":"Page Two Plugin","description":"Second page","downloads":3,"versions":["1.21.4"]}]}"#.to_vec(),
            ),
            (
                "/v2/search".into(),
                format!(r#"{{"total_hits":45,"hits":[{{"slug":"oldplugin","title":"Old Plugin","description":"Old","downloads":5,"versions":["1.8.8"]}},{{"slug":"essentialsx","title":"EssentialsX","description":"The essential plugin","downloads":1000,"icon_url":"{base}/icons/essentials.png","versions":["1.21.4"]}}]}}"#).into_bytes(),
            ),
            (
                "/v2/project/P_ESS".into(),
                format!(r#"{{"icon_url":"{base}/icons/essentials.png"}}"#).into_bytes(),
            ),
            (
                format!("/v2/project/essentialsx/version?{PAPER_FILTER}"),
                version(
                    "ess2",
                    "P_ESS",
                    "2.21.0",
                    "EssentialsX-2.21.0.jar",
                    r#"{"project_id":"P_VAULT","version_id":null,"dependency_type":"required"}"#,
                ),
            ),
            (
                format!("/v2/project/P_ESS/version?{PAPER_FILTER}"),
                version("ess2", "P_ESS", "2.21.0", "EssentialsX-2.21.0.jar", ""),
            ),
            (
                format!("/v2/project/P_VAULT/version?{PAPER_FILTER}"),
                version("vault1", "P_VAULT", "1.7.3", "Vault.jar", ""),
            ),
            (
                format!("/v2/project/oldplugin/version?{PAPER_FILTER}"),
                b"[]".to_vec(),
            ),
            ("/files/EssentialsX-2.21.0.jar".into(), b"essentials".to_vec()),
            ("/files/Vault.jar".into(), b"vault".to_vec()),
        ]
    })
}
