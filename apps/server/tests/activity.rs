mod common;

use std::time::Duration;

use common::{Panel, add_server, create_admin, home, login_cookie, session};
use futures_util::SinkExt;
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message;

async fn messages(admin: &reqwest::Client, url: &str) -> Vec<String> {
    let entries: Value = admin.get(url).send().await.unwrap().json().await.unwrap();
    entries
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            format!(
                "{} {}",
                entry["server"].as_str().unwrap(),
                entry["message"].as_str().unwrap()
            )
        })
        .collect()
}

async fn wait_for(admin: &reqwest::Client, url: &str, expected: &str) -> Vec<String> {
    let mut last = Vec::new();
    for _ in 0..200 {
        last = messages(admin, url).await;
        if last.iter().any(|message| message == expected) {
            return last;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("never saw {expected}, last {last:?}");
}

#[tokio::test]
async fn records_server_events_and_lists_the_important_ones() {
    let home = home("activity-api");
    add_server(&home, "survival");
    add_server(&home, "creative");
    std::fs::write(
        home.join("servers/survival/server/server.properties"),
        "server-port=25751\n",
    )
    .unwrap();
    let panel = Panel::start(&home);
    let admin = create_admin(&panel).await;
    assert_eq!(
        admin
            .get(panel.api("/activity"))
            .send()
            .await
            .unwrap()
            .json::<Value>()
            .await
            .unwrap(),
        json!([])
    );
    assert_eq!(
        reqwest::get(panel.api("/activity")).await.unwrap().status(),
        401
    );
    admin
        .put(panel.api("/servers/creative/properties"))
        .json(&json!({"changes": [["motd", "Hi"]]}))
        .send()
        .await
        .unwrap();
    admin
        .post(panel.api("/servers/survival/start"))
        .send()
        .await
        .unwrap();
    let all = panel.api("/activity");
    wait_for(&admin, &all, "survival Started").await;
    let cookie = login_cookie(&panel).await;
    let (mut socket, _) = tokio_tungstenite::connect_async(session(&cookie, &panel, "survival"))
        .await
        .unwrap();
    for command in ["join Alex", "leave Alex", "crash"] {
        socket
            .send(Message::Text(
                json!({ "command": command }).to_string().into(),
            ))
            .await
            .unwrap();
    }
    let crashed = wait_for(&admin, &all, "survival Crashed with exit code 3").await;
    assert_eq!(
        crashed,
        [
            "survival Crashed with exit code 3",
            "survival Alex left",
            "survival Alex joined",
            "survival Started",
            "creative Saved settings: motd",
        ]
    );
    assert_eq!(
        messages(&admin, &panel.api("/activity?server=creative")).await,
        ["creative Saved settings: motd"]
    );
    let important: Value = admin
        .get(panel.api("/activity?important=true"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(important.as_array().unwrap().len(), 1);
    assert_eq!(important[0]["kind"], "crashed");
    assert_eq!(important[0]["important"], true);
    assert!(important[0]["at"].as_i64().unwrap() > 0);
}
