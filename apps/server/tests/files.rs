mod common;

use std::io::Read;
use std::path::PathBuf;

use common::{Panel, add_server, create_admin, home};
use serde_json::{Value, json};

fn prepare(test: &str) -> PathBuf {
    let home = home(test);
    add_server(&home, "survival");
    let root = home.join("servers/survival/server");
    std::fs::create_dir_all(root.join("plugins/Essentials")).unwrap();
    std::fs::write(root.join("plugins/Essentials/config.yml"), "motd: hi\n").unwrap();
    std::fs::write(root.join("server.jar"), [0u8, 159, 146, 150]).unwrap();
    home
}

fn root(home: &std::path::Path) -> PathBuf {
    home.join("servers/survival/server")
}

async fn call(request: reqwest::RequestBuilder) -> (u16, Value) {
    let response = request.send().await.unwrap();
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}

#[tokio::test]
async fn browses_reads_and_writes_files() {
    let home = prepare("files-browse");
    let panel = Panel::start(&home);
    let admin = create_admin(&panel).await;
    let url = |path: &str| panel.api(&format!("/servers/survival/files{path}"));
    let (status, listing) = call(admin.get(url(""))).await;
    assert_eq!(status, 200);
    let names: Vec<&str> = listing
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].as_str().unwrap())
        .collect();
    assert!(names.starts_with(&["plugins"]), "{names:?}");
    assert!(names.contains(&"server.jar"));
    assert_eq!(
        call(admin.get(url("?path=plugins/Essentials"))).await,
        (
            200,
            json!([{"name": "config.yml", "folder": false, "size": 9}])
        )
    );
    let text = admin
        .get(url("/text?path=plugins/Essentials/config.yml"))
        .send()
        .await
        .unwrap();
    assert_eq!(text.text().await.unwrap(), "motd: hi\n");
    assert_eq!(
        call(admin.get(url("/text?path=server.jar"))).await,
        (
            422,
            json!({"error": "server.jar is binary or larger than 1 MB, download it instead"})
        )
    );
    assert_eq!(
        call(
            admin
                .put(url("/text?path=plugins/Essentials/config.yml"))
                .body("motd: hello\n")
        )
        .await,
        (200, json!({"message": "Saved"}))
    );
    assert_eq!(
        std::fs::read_to_string(root(&home).join("plugins/Essentials/config.yml")).unwrap(),
        "motd: hello\n"
    );
    assert_eq!(call(admin.get(url("?path=../.."))).await.0, 400);
    assert_eq!(
        call(admin.get(url("?path=missing"))).await,
        (404, json!({"error": "missing not found"}))
    );
    assert_eq!(call(reqwest::Client::new().get(url(""))).await.0, 401);
}

#[tokio::test]
async fn manages_folders_and_asks_before_overwriting() {
    let home = prepare("files-manage");
    let panel = Panel::start(&home);
    let admin = create_admin(&panel).await;
    let url = |path: &str| panel.api(&format!("/servers/survival/files{path}"));
    assert_eq!(
        call(admin.post(url("/folder")).json(&json!({"path": "backups"})))
            .await
            .0,
        200
    );
    assert!(root(&home).join("backups").is_dir());
    assert_eq!(
        call(admin.post(url("/transfer")).json(
            &json!({"from": "plugins/Essentials/config.yml", "folder": "backups", "mode": "copy"})
        ))
        .await,
        (200, json!({"path": "backups/config.yml"}))
    );
    assert_eq!(
        call(admin.post(url("/transfer")).json(
            &json!({"from": "plugins/Essentials/config.yml", "folder": "backups", "mode": "move"})
        ))
        .await,
        (409, json!({"error": "backups/config.yml already exists"}))
    );
    assert_eq!(
        call(admin.post(url("/transfer")).json(&json!({"from": "plugins/Essentials/config.yml", "folder": "backups", "mode": "move", "overwrite": true}))).await,
        (200, json!({"path": "backups/config.yml"}))
    );
    assert!(!root(&home).join("plugins/Essentials/config.yml").exists());
    assert_eq!(
        call(
            admin
                .post(url("/rename"))
                .json(&json!({"from": "backups/config.yml", "to": "old.yml"}))
        )
        .await,
        (200, json!({"path": "backups/old.yml"}))
    );
    assert_eq!(
        call(
            admin
                .post(url("/transfer"))
                .json(&json!({"from": "plugins", "folder": "plugins/Essentials", "mode": "move"}))
        )
        .await,
        (
            400,
            json!({"error": "cannot put plugins at plugins/Essentials/plugins, inside itself"})
        )
    );
    assert_eq!(
        call(admin.delete(url("?path=backups"))).await,
        (200, json!({"path": "backups"}))
    );
    assert!(!root(&home).join("backups").exists());
    assert_eq!(call(admin.delete(url("?path="))).await.0, 400);
    assert!(root(&home).exists());
}

#[tokio::test]
async fn uploads_and_downloads_files_and_folders() {
    let home = prepare("files-transfer");
    let panel = Panel::start(&home);
    let admin = create_admin(&panel).await;
    let url = |path: &str| panel.api(&format!("/servers/survival/files{path}"));
    assert_eq!(
        call(
            admin
                .post(url("/upload?folder=plugins&file=Vault.jar"))
                .body(vec![1u8, 2, 3])
        )
        .await,
        (200, json!({"path": "plugins/Vault.jar"}))
    );
    assert_eq!(
        std::fs::read(root(&home).join("plugins/Vault.jar")).unwrap(),
        [1, 2, 3]
    );
    assert_eq!(
        call(
            admin
                .post(url("/upload?folder=plugins&file=Vault.jar"))
                .body(vec![4u8])
        )
        .await,
        (409, json!({"error": "plugins/Vault.jar already exists"}))
    );
    assert_eq!(
        call(
            admin
                .post(url("/upload?folder=plugins&file=Vault.jar&overwrite=true"))
                .body(vec![4u8])
        )
        .await
        .0,
        200
    );
    assert_eq!(
        std::fs::read(root(&home).join("plugins/Vault.jar")).unwrap(),
        [4]
    );
    assert_eq!(
        call(
            admin
                .post(url("/upload?folder=&file=..%2Fescape"))
                .body("x")
        )
        .await
        .0,
        400
    );
    assert!(!home.join("servers/survival/escape").exists());
    assert_eq!(std::fs::read_dir(home.join("uploads")).unwrap().count(), 0);

    let file = admin
        .get(url("/download?path=server.jar"))
        .send()
        .await
        .unwrap();
    assert_eq!(
        file.headers()["content-disposition"],
        "attachment; filename=\"server.jar\""
    );
    assert_eq!(file.bytes().await.unwrap().as_ref(), [0u8, 159, 146, 150]);

    let folder = admin
        .get(url("/download?path=plugins"))
        .send()
        .await
        .unwrap();
    assert_eq!(
        folder.headers()["content-disposition"],
        "attachment; filename=\"plugins.zip\""
    );
    let bytes = folder.bytes().await.unwrap();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut names: Vec<String> = archive
        .file_names()
        .map(|name| name.unwrap().to_string())
        .collect();
    names.sort();
    assert_eq!(names, ["Essentials/", "Essentials/config.yml", "Vault.jar"]);
    let mut config = String::new();
    archive
        .by_name("Essentials/config.yml")
        .unwrap()
        .read_to_string(&mut config)
        .unwrap();
    assert_eq!(config, "motd: hi\n");
}
