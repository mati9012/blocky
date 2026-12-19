mod common;

use std::time::Duration;

use common::{Panel, create_admin, fake_api, home};
use serde_json::{Value, json};

async fn get(client: &reqwest::Client, panel: &Panel, path: &str) -> Value {
    client
        .get(panel.api(path))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap()
}

async fn create(client: &reqwest::Client, panel: &Panel, body: Value) -> (u16, Value) {
    let response = client
        .post(panel.api("/servers"))
        .json(&body)
        .send()
        .await
        .unwrap();
    (response.status().as_u16(), response.json().await.unwrap())
}

fn form(name: &str, version: &str) -> Value {
    json!({
        "name": name,
        "type": "paper",
        "version": version,
        "memory_mb": 4096,
        "eula": true,
        "settings": {"gamemode": "creative", "difficulty": "hard", "pvp": false, "whitelist": true, "online_mode": true, "view_distance": 12, "simulation_distance": 7}
    })
}

async fn settle(client: &reqwest::Client, panel: &Panel, name: &str) -> Value {
    for _ in 0..100 {
        let list = get(client, panel, "/servers").await;
        if let Some(server) = list.as_array().unwrap().iter().find(|s| s["name"] == name)
            && server["status"] != "creating"
        {
            return server.clone();
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("{name} never finished creating");
}

#[tokio::test]
async fn lists_versions_and_reports_java() {
    let home = home("create-versions");
    let panel = Panel::start_with(&home, &fake_api());
    let admin = create_admin(&panel).await;
    assert_eq!(
        get(&admin, &panel, "/versions?type=paper").await,
        json!(["26.1.2", "1.21.4", "1.21"])
    );
    assert_eq!(
        get(&admin, &panel, "/versions?type=vanilla").await,
        json!(["1.21.4"])
    );
    assert_eq!(
        get(&admin, &panel, "/java?minecraft=1.21.4").await,
        json!({"found": 21, "needed": 21})
    );
    assert_eq!(
        get(&admin, &panel, "/java?minecraft=26.1.2").await,
        json!({"found": 21, "needed": 25})
    );
}

#[tokio::test]
async fn creates_a_server_in_the_background() {
    let home = home("create-ok");
    let panel = Panel::start_with(&home, &fake_api());
    let admin = create_admin(&panel).await;
    assert_eq!(
        create(&admin, &panel, form("smp", "1.21.4")).await,
        (202, json!({"status": "creating"}))
    );
    let server = settle(&admin, &panel, "smp").await;
    assert_eq!(server["status"], "stopped");
    assert_eq!(server["memory_mb"], 4096);
    let directory = home.join("servers/smp/server");
    assert_eq!(
        std::fs::read(directory.join("server.jar")).unwrap(),
        b"paper-jar"
    );
    assert_eq!(
        std::fs::read_to_string(directory.join("server.properties")).unwrap(),
        "gamemode=creative\ndifficulty=hard\npvp=false\nwhite-list=true\nonline-mode=true\nview-distance=12\nsimulation-distance=7\nserver-port=25565\n"
    );
    assert_eq!(
        create(&admin, &panel, form("smp", "1.21.4")).await,
        (409, json!({"error": "server smp already exists"}))
    );
}

#[tokio::test]
async fn failed_download_is_shown_on_the_list() {
    let home = home("create-fail");
    let panel = Panel::start_with(&home, &fake_api());
    let admin = create_admin(&panel).await;
    assert_eq!(create(&admin, &panel, form("old", "1.8.8")).await.0, 202);
    let server = settle(&admin, &panel, "old").await;
    assert_eq!(server["status"], "error");
    assert_eq!(server["error"], "Paper 1.8.8 is not available");
    assert!(!home.join("servers/old").exists());
}

#[tokio::test]
async fn explains_what_blocks_creation() {
    let home = home("create-invalid");
    let panel = Panel::start_with(&home, &fake_api());
    let admin = create_admin(&panel).await;
    let cases = [
        (
            "name",
            json!("Bad Name"),
            "server name must use only lowercase letters, digits, - and _",
        ),
        ("version", json!(""), "Choose a Minecraft version"),
        (
            "eula",
            json!(false),
            "Accept the Minecraft EULA to continue",
        ),
        (
            "memory_mb",
            json!(100),
            "Memory must be between 512 MB and 64 GB",
        ),
    ];
    for (field, value, message) in cases {
        let mut body = form("smp", "1.21.4");
        body[field] = value;
        assert_eq!(
            create(&admin, &panel, body).await,
            (400, json!({"error": message}))
        );
    }
    let mut body = form("smp", "1.21.4");
    body["settings"]["view_distance"] = json!(40);
    assert_eq!(
        create(&admin, &panel, body).await,
        (
            400,
            json!({"error": "View and simulation distance must be between 3 and 32"})
        )
    );
    let stranger = reqwest::Client::new();
    assert_eq!(
        create(&stranger, &panel, form("smp", "1.21.4")).await.0,
        401
    );
}

#[tokio::test]
async fn creates_a_fabric_server() {
    let home = home("create-fabric");
    let panel = Panel::start_with(&home, &fake_api());
    let admin = create_admin(&panel).await;
    assert_eq!(
        get(&admin, &panel, "/versions?type=fabric").await,
        json!(["1.21.4"])
    );
    let mut body = form("modded", "1.21.4");
    body["type"] = json!("fabric");
    assert_eq!(create(&admin, &panel, body).await.0, 202);
    let server = settle(&admin, &panel, "modded").await;
    assert_eq!(server["type"], "fabric");
    assert_eq!(
        std::fs::read(home.join("servers/modded/server/server.jar")).unwrap(),
        b"fabric-jar"
    );
}
