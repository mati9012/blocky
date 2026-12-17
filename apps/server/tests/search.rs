mod common;

use common::{Panel, add_server, create_admin, home};
use serde_json::{Value, json};

#[tokio::test]
async fn finds_servers_plugins_and_files_but_not_world_data() {
    let home = home("search-api");
    add_server(&home, "survival");
    add_server(&home, "lobby");
    let survival = home.join("servers/survival/server");
    std::fs::create_dir_all(survival.join("plugins")).unwrap();
    std::fs::write(survival.join("plugins/LobbyTools.jar"), "jar").unwrap();
    std::fs::create_dir_all(survival.join("lobby-maps")).unwrap();
    std::fs::write(survival.join("lobby-maps/lobby.txt"), "notes").unwrap();
    std::fs::create_dir_all(survival.join("world/lobby-region")).unwrap();
    std::fs::write(survival.join("world/level.dat"), "level").unwrap();
    let panel = Panel::start(&home);
    assert_eq!(
        reqwest::get(panel.api("/search?q=lobby"))
            .await
            .unwrap()
            .status(),
        401
    );
    let admin = create_admin(&panel).await;
    let found = |query: &str| {
        let request = admin.get(panel.api(&format!("/search?q={query}")));
        async { request.send().await.unwrap().json::<Value>().await.unwrap() }
    };
    assert_eq!(
        found("LOBBY").await,
        json!([
            {"kind": "server", "server": "lobby", "path": ""},
            {"kind": "plugin", "server": "survival", "path": "LobbyTools.jar"},
            {"kind": "folder", "server": "survival", "path": "lobby-maps"},
            {"kind": "file", "server": "survival", "path": "lobby-maps/lobby.txt"}
        ])
    );
    assert_eq!(
        found("world").await,
        json!([{"kind": "folder", "server": "survival", "path": "world"}])
    );
    assert_eq!(found("%20").await, json!([]));
}
