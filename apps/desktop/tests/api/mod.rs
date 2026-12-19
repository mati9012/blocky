#![allow(dead_code)]

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;

pub fn fake_api(routes: impl FnOnce(&str) -> Vec<(String, Vec<u8>)>) -> String {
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

const PAPER_FILTER: &str =
    "loaders=%5B%22paper%22%2C%22spigot%22%2C%22bukkit%22%5D&game_versions=%5B%221.21.4%22%5D";

pub fn modrinth() -> String {
    fake_api(|base| {
        let version = |id: &str, project: &str, number: &str, file: &str, needs: &str| {
            format!(
                r#"[{{"id":"{id}","project_id":"{project}","version_number":"{number}","files":[{{"url":"{base}/files/{file}","filename":"{file}","primary":true}}],"dependencies":[{needs}]}}]"#
            )
            .into_bytes()
        };
        vec![
            (
                "/v2/search".into(),
                br#"{"hits":[{"slug":"essentialsx","title":"EssentialsX","description":"The essential plugin","downloads":1000,"versions":["1.21.4"]},{"slug":"oldplugin","title":"Old Plugin","description":"Old","downloads":5,"versions":["1.8.8"]}]}"#.to_vec(),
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
            ("/files/EssentialsX-2.21.0.jar".into(), b"essentials".to_vec()),
            ("/files/Vault.jar".into(), b"vault".to_vec()),
        ]
    })
}
