mod common;

use common::{Panel, add_server, create_admin, home};
use serde_json::Value;

#[tokio::test]
async fn deletes_a_stopped_server_and_refuses_a_running_one() {
    let home = home("remove-api");
    add_server(&home, "survival");
    add_server(&home, "creative");
    std::fs::write(
        home.join("servers/survival/server/server.properties"),
        "server-port=25752\n",
    )
    .unwrap();
    std::fs::create_dir_all(home.join("backups/creative")).unwrap();
    let panel = Panel::start(&home);
    assert_eq!(
        reqwest::Client::new()
            .delete(panel.api("/servers/creative"))
            .send()
            .await
            .unwrap()
            .status(),
        401
    );
    let admin = create_admin(&panel).await;
    let started = admin
        .post(panel.api("/servers/survival/start"))
        .send()
        .await
        .unwrap();
    assert!(started.status().is_success());
    let mut refused = None;
    for _ in 0..100 {
        let response = admin
            .delete(panel.api("/servers/survival"))
            .send()
            .await
            .unwrap();
        if response.status() == 409 {
            refused = Some(response.json::<Value>().await.unwrap());
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert_eq!(refused.unwrap()["error"], "stop server survival first");
    let deleted = admin
        .delete(panel.api("/servers/creative"))
        .send()
        .await
        .unwrap();
    assert_eq!(deleted.status(), 200);
    assert_eq!(
        deleted.json::<Value>().await.unwrap()["message"],
        "Deleted server creative"
    );
    assert!(!home.join("servers/creative").exists());
    assert!(!home.join("backups/creative").exists());
    let names: Value = admin
        .get(panel.api("/servers"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(names.as_array().unwrap().len(), 1);
    assert_eq!(names[0]["name"], "survival");
    assert_eq!(
        admin
            .delete(panel.api("/servers/creative"))
            .send()
            .await
            .unwrap()
            .status(),
        404
    );
    admin
        .post(panel.api("/servers/survival/stop"))
        .send()
        .await
        .unwrap();
}
