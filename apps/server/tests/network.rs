mod common;

use common::{Panel, add_server, create_admin, home, serve_routes};
use serde_json::{Value, json};

async fn call(request: reqwest::RequestBuilder) -> (u16, Value) {
    let response = request.send().await.unwrap();
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}

#[tokio::test]
async fn shows_addresses_and_changes_the_port() {
    let home = home("network-api");
    add_server(&home, "survival");
    add_server(&home, "creative");
    for (name, port) in [("survival", 25791), ("creative", 25792)] {
        std::fs::write(
            home.join(format!("servers/{name}/server/server.properties")),
            format!("server-port={port}\n"),
        )
        .unwrap();
    }
    let api = serve_routes(|_| vec![("/".into(), b"203.0.113.7".to_vec())]);
    let panel = Panel::start_with(&home, &api);
    let admin = create_admin(&panel).await;
    let url = |path: &str| panel.api(&format!("/servers/survival/network{path}"));
    let (status, addresses) = call(admin.get(url(""))).await;
    assert_eq!(status, 200);
    assert_eq!(addresses["port"], 25791);
    assert_eq!(addresses["local"], "127.0.0.1:25791");
    assert_eq!(
        call(admin.get(url("/public"))).await,
        (200, json!({"address": "203.0.113.7:25791"}))
    );
    assert_eq!(
        call(admin.put(url("")).json(&json!({"port": 25792}))).await,
        (
            409,
            json!({"error": "port 25792 is used by server creative"})
        )
    );
    assert_eq!(
        call(admin.put(url("")).json(&json!({"port": 25793}))).await,
        (200, json!({"message": "Port changed to 25793"}))
    );
    assert_eq!(call(admin.get(url(""))).await.1["local"], "127.0.0.1:25793");
    assert_eq!(call(reqwest::Client::new().get(url(""))).await.0, 401);
}
