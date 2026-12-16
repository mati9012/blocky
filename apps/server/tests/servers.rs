mod common;

use std::time::Duration;

use common::{Panel, add_server, client, create_admin, home};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::{Message, client::IntoClientRequest};

async fn get(client: &reqwest::Client, panel: &Panel, path: &str) -> (u16, Value) {
    let response = client.get(panel.api(path)).send().await.unwrap();
    (response.status().as_u16(), response.json().await.unwrap())
}

async fn act(client: &reqwest::Client, panel: &Panel, path: &str) -> (u16, Value) {
    let response = client.post(panel.api(path)).send().await.unwrap();
    (response.status().as_u16(), response.json().await.unwrap())
}

async fn wait_status(client: &reqwest::Client, panel: &Panel, name: &str, status: &str) {
    for _ in 0..100 {
        if get(client, panel, &format!("/servers/{name}")).await.1["status"] == status {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("{name} never became {status}");
}

fn session(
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

async fn login_cookie(panel: &Panel) -> String {
    let response = reqwest::Client::new()
        .post(panel.api("/login"))
        .json(&json!({"username": "admin", "password": common::PASSWORD}))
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

#[tokio::test]
async fn servers_need_a_session() {
    let home = home("servers-auth");
    add_server(&home, "survival");
    let panel = Panel::start(&home);
    create_admin(&panel).await;
    let stranger = client();
    assert_eq!(
        get(&stranger, &panel, "/servers").await,
        (401, json!({"error": "Sign in first"}))
    );
    assert_eq!(
        act(&stranger, &panel, "/servers/survival/start").await.0,
        401
    );
    let refused = tokio_tungstenite::connect_async(format!(
        "{}/ws/servers/survival",
        panel.url.replace("http", "ws")
    ))
    .await;
    assert!(refused.is_err());
}

#[tokio::test]
async fn lists_starts_restarts_and_stops_servers() {
    let home = home("servers-power");
    add_server(&home, "survival");
    add_server(&home, "creative");
    let panel = Panel::start(&home);
    let admin = create_admin(&panel).await;
    let (code, list) = get(&admin, &panel, "/servers").await;
    assert_eq!(code, 200);
    assert_eq!(list[0]["name"], "creative");
    assert_eq!(
        list[1],
        json!({"name": "survival", "version": "1.21.4", "type": "paper", "status": "stopped", "memory_mb": 2048, "port": 25565})
    );
    assert_eq!(act(&admin, &panel, "/servers/survival/start").await.0, 200);
    wait_status(&admin, &panel, "survival", "running").await;
    assert_eq!(
        act(&admin, &panel, "/servers/survival/restart").await.0,
        200
    );
    wait_status(&admin, &panel, "survival", "running").await;
    assert_eq!(act(&admin, &panel, "/servers/survival/stop").await.0, 200);
    wait_status(&admin, &panel, "survival", "stopped").await;
    assert_eq!(
        act(&admin, &panel, "/servers/nope/start").await,
        (404, json!({"error": "server nope not found"}))
    );
    assert_eq!(
        act(&admin, &panel, "/servers/survival/explode").await.0,
        404
    );
}

#[tokio::test]
async fn refuses_a_server_running_in_another_app() {
    let home = home("servers-busy");
    add_server(&home, "survival");
    let panel = Panel::start(&home);
    let admin = create_admin(&panel).await;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    rusqlite::Connection::open(home.join("blocky.db"))
        .unwrap()
        .execute(
            "UPDATE servers SET owner = 'blocky-desktop (pid 1)', heartbeat = ?1",
            [now],
        )
        .unwrap();
    assert_eq!(
        act(&admin, &panel, "/servers/survival/start").await,
        (
            409,
            json!({"error": "server survival is already running in blocky-desktop (pid 1)"})
        )
    );
}

async fn next_log(
    socket: &mut (impl StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin),
    text: &str,
) -> Vec<Value> {
    let mut seen = Vec::new();
    while let Ok(Some(Ok(message))) =
        tokio::time::timeout(Duration::from_secs(5), socket.next()).await
    {
        let value: Value = serde_json::from_str(message.to_text().unwrap()).unwrap();
        let found = value["log"]
            .as_str()
            .is_some_and(|line| line.contains(text));
        seen.push(value);
        if found {
            return seen;
        }
    }
    panic!("{text} never arrived, got {seen:?}");
}

#[tokio::test]
async fn console_streams_logs_and_sends_commands() {
    let home = home("servers-console");
    add_server(&home, "survival");
    let panel = Panel::start(&home);
    let admin = create_admin(&panel).await;
    let cookie = login_cookie(&panel).await;
    act(&admin, &panel, "/servers/survival/start").await;
    wait_status(&admin, &panel, "survival", "running").await;
    let (mut socket, _) = tokio_tungstenite::connect_async(session(&cookie, &panel, "survival"))
        .await
        .unwrap();
    let history = next_log(&mut socket, "Done (").await;
    assert_eq!(history[0], json!({"status": "running"}));
    assert!(history.contains(&json!({"log": "args: -Xmx2048M -jar server.jar nogui"})));
    socket
        .send(Message::Text(
            json!({"command": "say hi"}).to_string().into(),
        ))
        .await
        .unwrap();
    let echoed = next_log(&mut socket, "command: say hi").await;
    assert!(echoed.contains(&json!({"log": "> say hi"})));
    act(&admin, &panel, "/servers/survival/stop").await;
    let stopping = next_log(&mut socket, "Stopping the server").await;
    assert!(stopping.contains(&json!({"status": "stopping"})));
    let mut request = session(&cookie, &panel, "survival");
    request
        .headers_mut()
        .insert("origin", "http://evil.example".parse().unwrap());
    assert!(tokio_tungstenite::connect_async(request).await.is_err());
}
