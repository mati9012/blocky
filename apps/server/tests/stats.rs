mod common;

use std::time::Duration;

use common::{Panel, add_server, create_admin, home, login_cookie, session};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message;

async fn call(request: reqwest::RequestBuilder) -> (u16, Value) {
    let response = request.send().await.unwrap();
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}

async fn wait_for<F: Fn(&Value) -> bool>(admin: &reqwest::Client, url: &str, done: F) -> Value {
    let mut last = Value::Null;
    for _ in 0..200 {
        last = call(admin.get(url)).await.1;
        if done(&last) {
            return last;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("never got there, last {last}");
}

#[tokio::test]
async fn reports_live_stats_players_and_sends_player_commands() {
    let home = home("stats-api");
    add_server(&home, "survival");
    std::fs::write(
        home.join("servers/survival/server/server.properties"),
        "server-port=25721\nmax-players=5\n",
    )
    .unwrap();
    std::fs::write(
        home.join("servers/survival/server/whitelist.json"),
        r#"[{"uuid":"00000000-0000-0000-0000-000000000001","name":"Notch"}]"#,
    )
    .unwrap();
    let panel = Panel::start(&home);
    let admin = create_admin(&panel).await;
    let cookie = login_cookie(&panel).await;

    let (status, resources) = call(admin.get(panel.api("/resources"))).await;
    assert_eq!(status, 200);
    assert!(
        resources["total_memory_mb"].as_u64().unwrap() > 0,
        "{resources}"
    );
    assert_eq!(
        call(admin.get(panel.api("/servers/survival/stats"))).await,
        (200, json!({"live": null, "history": []}))
    );
    assert_eq!(
        call(admin.get(panel.api("/servers/survival/players"))).await,
        (
            200,
            json!({"running": false, "players": null, "whitelist": ["Notch"]})
        )
    );
    assert_eq!(
        call(admin.post(panel.api("/servers/survival/players/Alex/kick"))).await,
        (409, json!({"error": "Start survival to manage players"}))
    );

    admin
        .post(panel.api("/servers/survival/start"))
        .send()
        .await
        .unwrap();
    let (mut socket, _) = tokio_tungstenite::connect_async(session(&cookie, &panel, "survival"))
        .await
        .unwrap();
    socket
        .send(Message::Text(
            json!({"command": "join Alex"}).to_string().into(),
        ))
        .await
        .unwrap();
    let players = wait_for(&admin, &panel.api("/servers/survival/players"), |body| {
        body["players"]["names"] == json!(["Alex"])
    })
    .await;
    assert_eq!(
        players,
        json!({"running": true, "players": {"online": 1, "max": 5, "names": ["Alex"]}, "whitelist": ["Notch"]})
    );
    let stats = wait_for(
        &admin,
        &panel.api("/servers/survival/stats?hours=24"),
        |body| {
            body["history"]
                .as_array()
                .is_some_and(|history| !history.is_empty())
        },
    )
    .await;
    assert!(stats["live"]["memory_mb"].as_u64().is_some(), "{stats}");
    assert!(stats["live"]["uptime"].as_u64().is_some(), "{stats}");

    assert_eq!(
        call(admin.post(panel.api("/servers/survival/players/Alex/kick"))).await,
        (200, json!({"message": "Sent: kick Alex"}))
    );
    assert_eq!(
        call(admin.post(panel.api("/servers/survival/players/Steve/whitelist-add"))).await,
        (200, json!({"message": "Sent: whitelist add Steve"}))
    );
    assert_eq!(
        call(admin.post(panel.api("/servers/survival/players/a%20b/op"))).await,
        (400, json!({"error": "a b is not a Minecraft player name"}))
    );
    assert_eq!(
        call(admin.post(panel.api("/servers/survival/players/Alex/explode"))).await,
        (404, json!({"error": "Unknown action"}))
    );
    let mut seen = Vec::new();
    while let Some(Ok(message)) = socket.next().await {
        let line = message.to_text().unwrap_or_default().to_string();
        seen.push(line.clone());
        if line.contains("command: whitelist add Steve") {
            break;
        }
    }
    assert!(
        seen.iter().any(|line| line.contains("command: kick Alex")),
        "{seen:?}"
    );
    admin
        .post(panel.api("/servers/survival/stop"))
        .send()
        .await
        .unwrap();
}
