mod common;

use blocky_core::remote;
use blocky_core::servers::Error;
use common::{PASSWORD, Panel, add_server, create_admin, home};
use serde_json::json;

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

#[tokio::test]
async fn desktop_client_signs_in_lists_and_starts_servers_on_a_real_panel() {
    let home = home("remote-panel");
    add_server(&home, "survival");
    let panel = Panel::start(&home);
    let admin = create_admin(&panel).await;
    let desktop = home.join("desktop");

    let wrong = remote::sign_in(&desktop, &panel.url, "admin", "wrong-password", "").await;
    assert_eq!(wrong.unwrap_err().to_string(), "Wrong username or password");
    let bad = remote::sign_in(&desktop, "panel.local:8080", "admin", PASSWORD, "").await;
    assert_eq!(
        bad.unwrap_err().to_string(),
        "the panel address must start with http:// or https://"
    );

    let route = panel.api("/account/two-factor");
    let secret = admin
        .post(&route)
        .send()
        .await
        .unwrap()
        .json::<serde_json::Value>()
        .await
        .unwrap()["secret"]
        .as_str()
        .unwrap()
        .to_string();
    let code = blocky_server::totp::code(&secret, now()).unwrap();
    admin
        .put(&route)
        .json(&json!({"code": code}))
        .send()
        .await
        .unwrap();
    let asked = remote::sign_in(&desktop, &format!("{}/", panel.url), "admin", PASSWORD, "").await;
    assert!(matches!(asked, Err(Error::CodeNeeded)), "{asked:?}");
    let code = blocky_server::totp::code(&secret, now()).unwrap();
    let connected = remote::sign_in(
        &desktop,
        &format!("{}/", panel.url),
        " admin ",
        PASSWORD,
        &code,
    )
    .await
    .unwrap();
    assert_eq!(connected.url, panel.url);
    assert_eq!(connected.username, "admin");
    assert_eq!(remote::panels(&desktop).unwrap(), vec![connected.clone()]);
    assert_eq!(
        connected.console_url("survival"),
        format!(
            "{}/ws/servers/survival",
            panel.url.replacen("http://", "ws://", 1)
        )
    );

    let servers = remote::servers(&connected).await.unwrap();
    assert_eq!(servers.len(), 1);
    assert_eq!(
        (
            servers[0].name.as_str(),
            servers[0].version.as_str(),
            servers[0].status.as_str()
        ),
        ("survival", "1.21.4", "stopped")
    );
    remote::act(&connected, "survival", "start").await.unwrap();
    let status = remote::servers(&connected).await.unwrap()[0].status.clone();
    assert!(
        ["starting", "running"].contains(&status.as_str()),
        "{status}"
    );
    let missing = remote::act(&connected, "creative", "start")
        .await
        .unwrap_err();
    assert_eq!(missing.to_string(), "server creative not found");
    remote::act(&connected, "survival", "kill").await.unwrap();

    remote::forget(&desktop, &connected).unwrap();
    assert!(remote::panels(&desktop).unwrap().is_empty());
}

#[tokio::test]
async fn desktop_client_reports_an_ended_session() {
    let home = home("remote-signed-out");
    let panel = Panel::start(&home);
    create_admin(&panel).await;
    let desktop = home.join("desktop");
    let connected = remote::sign_in(&desktop, &panel.url, "admin", PASSWORD, "")
        .await
        .unwrap();
    let logout = reqwest::Client::new()
        .post(panel.api("/logout"))
        .header("Cookie", connected.cookie())
        .send()
        .await
        .unwrap();
    assert_eq!(logout.status(), 200);
    let ended = remote::servers(&connected).await.unwrap_err();
    assert_eq!(
        ended.to_string(),
        format!("signed out of {}: Sign in first", panel.url)
    );
}
