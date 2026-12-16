mod common;

use std::io::Write;

use common::{Panel, add_server, create_admin, home};
use serde_json::json;

pub fn write_logs(home: &std::path::Path) {
    let logs = home.join("servers/survival/server/logs");
    std::fs::create_dir_all(&logs).unwrap();
    std::fs::write(
        logs.join("latest.log"),
        "[12:00:00] Starting\n[12:00:01] Done (1.0s)!\n",
    )
    .unwrap();
    let mut archive = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    archive.write_all(b"[09:00:00] Yesterday\n").unwrap();
    std::fs::write(logs.join("2026-12-15-1.log.gz"), archive.finish().unwrap()).unwrap();
}

#[tokio::test]
async fn lists_and_reads_minecraft_logs() {
    let home = home("logs-api");
    add_server(&home, "survival");
    add_server(&home, "creative");
    write_logs(&home);
    let panel = Panel::start(&home);
    let admin = create_admin(&panel).await;
    let get = |path: &str| admin.get(panel.api(path)).send();
    assert_eq!(
        get("/servers/survival/logs")
            .await
            .unwrap()
            .json::<serde_json::Value>()
            .await
            .unwrap(),
        json!(["latest.log", "2026-12-15-1.log.gz"])
    );
    assert_eq!(
        get("/servers/survival/logs/latest.log")
            .await
            .unwrap()
            .text()
            .await
            .unwrap(),
        "[12:00:00] Starting\n[12:00:01] Done (1.0s)!\n"
    );
    assert_eq!(
        get("/servers/survival/logs/2026-12-15-1.log.gz")
            .await
            .unwrap()
            .text()
            .await
            .unwrap(),
        "[09:00:00] Yesterday\n"
    );
    assert_eq!(
        get("/servers/survival/logs/..%2F..%2Fmetadata.json")
            .await
            .unwrap()
            .status(),
        404
    );
    assert_eq!(
        get("/servers/creative/logs")
            .await
            .unwrap()
            .json::<serde_json::Value>()
            .await
            .unwrap(),
        json!([])
    );
    assert_eq!(
        reqwest::Client::new()
            .get(panel.api("/servers/survival/logs/latest.log"))
            .send()
            .await
            .unwrap()
            .status(),
        401
    );
}
