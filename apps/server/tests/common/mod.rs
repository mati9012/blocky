#![allow(dead_code)]

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

pub fn home(test: &str) -> PathBuf {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("server-{test}"));
    let _ = std::fs::remove_dir_all(&home);
    home
}

pub struct Panel {
    child: Child,
    pub url: String,
    pub code: Option<String>,
}

impl Panel {
    pub fn start(home: &Path) -> Panel {
        let mut child = Command::new(assert_cmd::cargo::cargo_bin("blocky-server"))
            .arg("--home")
            .arg(home)
            .args(["--host", "127.0.0.1", "--port", "0"])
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
