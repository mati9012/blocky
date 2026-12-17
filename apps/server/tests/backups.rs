mod common;

use common::{Panel, add_server, create_admin, home};
use serde_json::{Value, json};

async fn call(request: reqwest::RequestBuilder) -> (u16, Value) {
    let response = request.send().await.unwrap();
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}

#[tokio::test]
async fn creates_restores_and_deletes_backups() {
    let home = home("backups-api");
    add_server(&home, "survival");
    let level = home.join("servers/survival/server/level.dat");
    std::fs::write(&level, "before").unwrap();
    let panel = Panel::start(&home);
    let admin = create_admin(&panel).await;
    let url = |path: &str| panel.api(&format!("/servers/survival/backups{path}"));
    assert_eq!(call(admin.get(url(""))).await, (200, json!([])));
    let (status, created) = call(admin.post(url("")).json(&json!({}))).await;
    assert_eq!(status, 200);
    let first = created["name"].as_str().unwrap().to_string();
    assert!(first.ends_with(".zip"), "{first}");
    std::fs::write(&level, "after").unwrap();

    let (status, restored) = call(
        admin
            .post(url(&format!("/{first}/restore")))
            .json(&json!({})),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(std::fs::read_to_string(&level).unwrap(), "before");
    let safety = restored["safety"].as_str().unwrap().to_string();
    let (_, listing) = call(admin.get(url(""))).await;
    let names: Vec<&str> = listing
        .as_array()
        .unwrap()
        .iter()
        .map(|backup| backup["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, [safety.as_str(), first.as_str()]);

    assert_eq!(
        call(admin.delete(url(&format!("/{safety}")))).await,
        (200, json!({"name": safety}))
    );
    assert_eq!(
        call(admin.delete(url("/missing.zip"))).await,
        (
            404,
            json!({"error": "server survival has no backup missing.zip"})
        )
    );
    assert_eq!(
        call(
            admin
                .post(url("/..%2Fmetadata.json/restore"))
                .json(&json!({}))
        )
        .await
        .0,
        404
    );
    assert_eq!(call(reqwest::Client::new().get(url(""))).await.0, 401);
}
