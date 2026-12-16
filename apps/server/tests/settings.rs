mod common;

use common::{Panel, add_server, create_admin, home};
use serde_json::{Value, json};

const ORIGINAL: &str =
    "#Minecraft server properties\ngamemode=survival\npvp=true\nmotd=Hello\nspawn-protection=16\n";

fn prepare(test: &str) -> std::path::PathBuf {
    let home = home(test);
    add_server(&home, "survival");
    std::fs::write(
        home.join("servers/survival/server/server.properties"),
        ORIGINAL,
    )
    .unwrap();
    home
}

async fn save(client: &reqwest::Client, panel: &Panel, changes: Value) -> (u16, Value) {
    let response = client
        .put(panel.api("/servers/survival/properties"))
        .json(&json!({ "changes": changes }))
        .send()
        .await
        .unwrap();
    (response.status().as_u16(), response.json().await.unwrap())
}

#[tokio::test]
async fn reads_and_saves_server_properties() {
    let home = prepare("settings-save");
    let panel = Panel::start(&home);
    let admin = create_admin(&panel).await;
    let pairs: Value = admin
        .get(panel.api("/servers/survival/properties"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        pairs,
        json!([
            ["gamemode", "survival"],
            ["pvp", "true"],
            ["motd", "Hello"],
            ["spawn-protection", "16"]
        ])
    );
    assert_eq!(
        save(
            &admin,
            &panel,
            json!([["pvp", "false"], ["motd", "Welcome"], ["max-players", "30"]])
        )
        .await,
        (200, json!({"message": "Saved"}))
    );
    assert_eq!(
        std::fs::read_to_string(home.join("servers/survival/server/server.properties")).unwrap(),
        "#Minecraft server properties\ngamemode=survival\npvp=false\nmotd=Welcome\nspawn-protection=16\nmax-players=30\n"
    );
}

#[tokio::test]
async fn rejects_invalid_values_and_reminds_to_restart() {
    let home = prepare("settings-invalid");
    let panel = Panel::start(&home);
    let admin = create_admin(&panel).await;
    assert_eq!(
        save(&admin, &panel, json!([["pvp", "maybe"]])).await,
        (
            400,
            json!({"error": "pvp=maybe is invalid: expected true or false"})
        )
    );
    assert_eq!(
        std::fs::read_to_string(home.join("servers/survival/server/server.properties")).unwrap(),
        ORIGINAL
    );
    admin
        .post(panel.api("/servers/survival/start"))
        .send()
        .await
        .unwrap();
    assert_eq!(
        save(&admin, &panel, json!([["pvp", "false"]])).await,
        (
            200,
            json!({"message": "Saved. Restart survival to apply the changes"})
        )
    );
    assert_eq!(
        reqwest::Client::new()
            .get(panel.api("/servers/survival/properties"))
            .send()
            .await
            .unwrap()
            .status(),
        401
    );
    assert_eq!(
        admin
            .get(panel.api("/servers/nope/properties"))
            .send()
            .await
            .unwrap()
            .status(),
        404
    );
}
