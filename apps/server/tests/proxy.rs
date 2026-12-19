mod common;

use std::ffi::OsStr;

use common::{PASSWORD, Panel, create_admin, home};
use serde_json::json;

async fn wrong_login(panel: &Panel, forwarded_for: &str) -> u16 {
    reqwest::Client::new()
        .post(panel.api("/login"))
        .header("x-forwarded-for", forwarded_for)
        .json(&json!({"username": "admin", "password": "wrong-password"}))
        .send()
        .await
        .unwrap()
        .status()
        .as_u16()
}

async fn cookie(panel: &Panel) -> String {
    let response = reqwest::Client::new()
        .post(panel.api("/login"))
        .header("x-forwarded-proto", "https")
        .json(&json!({"username": "admin", "password": PASSWORD}))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    response.headers()["set-cookie"]
        .to_str()
        .unwrap()
        .to_string()
}

async fn status_from(panel: &Panel, origin: &str, forwarded_host: &str) -> u16 {
    reqwest::Client::new()
        .post(panel.api("/logout"))
        .header("origin", origin)
        .header("x-forwarded-host", forwarded_host)
        .send()
        .await
        .unwrap()
        .status()
        .as_u16()
}

#[tokio::test]
async fn behind_a_proxy_the_panel_trusts_forwarded_headers_from_this_computer() {
    let home = home("proxy-trusted");
    let panel = Panel::launch(&home, "http://127.0.0.1:9", &[OsStr::new("--behind-proxy")]);
    create_admin(&panel).await;
    for attempt in 0..5 {
        assert_eq!(wrong_login(&panel, &format!("10.0.0.{attempt}")).await, 401);
    }
    assert_eq!(wrong_login(&panel, "10.0.0.9").await, 401);
    for _ in 0..4 {
        assert_eq!(wrong_login(&panel, "203.0.113.7, 10.0.0.1").await, 401);
    }
    assert_eq!(wrong_login(&panel, "203.0.113.7, 10.0.0.1").await, 429);
    assert!(cookie(&panel).await.ends_with("; Secure"));
    assert_eq!(
        status_from(&panel, "https://panel.example.com", "panel.example.com").await,
        200
    );
    assert_eq!(
        status_from(&panel, "https://evil.example", "panel.example.com").await,
        403
    );
}

#[tokio::test]
async fn without_the_flag_forwarded_headers_are_ignored() {
    let home = home("proxy-untrusted");
    let panel = Panel::start(&home);
    create_admin(&panel).await;
    assert!(!cookie(&panel).await.contains("Secure"));
    assert_eq!(
        status_from(&panel, "https://panel.example.com", "panel.example.com").await,
        403
    );
    for attempt in 0..3 {
        assert_eq!(wrong_login(&panel, &format!("10.0.0.{attempt}")).await, 401);
    }
    assert_eq!(wrong_login(&panel, "10.0.0.8").await, 429);
}

#[tokio::test]
async fn every_response_carries_security_headers() {
    let home = home("proxy-headers");
    let panel = Panel::start(&home);
    for path in ["/", "/api/v1/status"] {
        let response = reqwest::get(format!("{}{path}", panel.url)).await.unwrap();
        let headers = response.headers();
        assert_eq!(headers["x-frame-options"], "DENY");
        assert_eq!(headers["x-content-type-options"], "nosniff");
        assert_eq!(headers["referrer-policy"], "same-origin");
    }
}
