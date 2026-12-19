mod common;

use common::{PASSWORD, Panel, client, create_admin, home};
use serde_json::{Value, json};

async fn status(client: &reqwest::Client, panel: &Panel) -> Value {
    client
        .get(panel.api("/status"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap()
}

async fn post(client: &reqwest::Client, panel: &Panel, path: &str, body: Value) -> (u16, Value) {
    let response = client
        .post(panel.api(path))
        .json(&body)
        .send()
        .await
        .unwrap();
    let code = response.status().as_u16();
    (code, response.json().await.unwrap_or(Value::Null))
}

#[tokio::test]
async fn setup_needs_the_console_code_and_runs_once() {
    let home = home("setup");
    let panel = Panel::start(&home);
    let code = panel.code.clone().expect("setup code printed");
    assert_eq!(code.len(), 9);
    let browser = client();
    assert_eq!(
        status(&browser, &panel).await,
        json!({"setup": true, "user": null, "role": null, "two_factor": false})
    );
    let (status_code, body) = post(
        &browser,
        &panel,
        "/setup",
        json!({"code": "AAAA-AAAA", "username": "admin", "password": PASSWORD}),
    )
    .await;
    assert_eq!(
        (status_code, body["error"].as_str()),
        (403, Some("Wrong setup code"))
    );
    let (status_code, body) = post(
        &browser,
        &panel,
        "/setup",
        json!({"code": code, "username": "admin", "password": "short"}),
    )
    .await;
    assert_eq!(
        (status_code, body["error"].as_str()),
        (400, Some("Password must have at least 8 characters"))
    );
    let typed = code.to_lowercase().replace('-', " ");
    let (status_code, body) = post(
        &browser,
        &panel,
        "/setup",
        json!({"code": typed, "username": "admin", "password": PASSWORD}),
    )
    .await;
    assert_eq!((status_code, body), (200, json!({"user": "admin"})));
    assert_eq!(
        status(&browser, &panel).await,
        json!({"setup": false, "user": "admin", "role": "admin", "two_factor": false})
    );
    let (status_code, _) = post(
        &client(),
        &panel,
        "/setup",
        json!({"code": code, "username": "evil", "password": PASSWORD}),
    )
    .await;
    assert_eq!(status_code, 409);
    drop(panel);
    let restarted = Panel::start(&home);
    assert_eq!(restarted.code, None);
    assert_eq!(
        status(&client(), &restarted).await,
        json!({"setup": false, "user": null, "role": null, "two_factor": false})
    );
}

#[tokio::test]
async fn login_and_logout_manage_the_session_cookie() {
    let home = home("login");
    let panel = Panel::start(&home);
    create_admin(&panel).await;
    let browser = client();
    let (status_code, body) = post(
        &browser,
        &panel,
        "/login",
        json!({"username": "admin", "password": "wrong-password"}),
    )
    .await;
    assert_eq!(
        (status_code, body["error"].as_str()),
        (401, Some("Wrong username or password"))
    );
    let response = browser
        .post(panel.api("/login"))
        .json(&json!({"username": "admin", "password": PASSWORD}))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let cookie = response.headers()["set-cookie"]
        .to_str()
        .unwrap()
        .to_string();
    assert!(cookie.contains("HttpOnly"));
    assert!(cookie.contains("SameSite=Strict"));
    let session = cookie.split(';').next().unwrap().to_string();
    assert_eq!(status(&browser, &panel).await["user"], "admin");
    post(&browser, &panel, "/logout", json!({})).await;
    assert_eq!(status(&browser, &panel).await["user"], Value::Null);
    let replayed: Value = reqwest::Client::new()
        .get(panel.api("/status"))
        .header("cookie", session)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(replayed["user"], Value::Null);
}

#[tokio::test]
async fn login_is_limited_to_five_attempts_a_minute() {
    let home = home("limit");
    let panel = Panel::start(&home);
    create_admin(&panel).await;
    let browser = client();
    for _ in 0..4 {
        let (status_code, _) = post(
            &browser,
            &panel,
            "/login",
            json!({"username": "admin", "password": "wrong-password"}),
        )
        .await;
        assert_eq!(status_code, 401);
    }
    let (status_code, body) = post(
        &browser,
        &panel,
        "/login",
        json!({"username": "admin", "password": PASSWORD}),
    )
    .await;
    assert_eq!(
        (status_code, body["error"].as_str()),
        (429, Some("Too many attempts, try again in a minute"))
    );
}

#[tokio::test]
async fn cross_site_posts_are_refused() {
    let home = home("origin");
    let panel = Panel::start(&home);
    create_admin(&panel).await;
    let attempt = |origin: String| {
        client()
            .post(panel.api("/login"))
            .header("origin", origin)
            .json(&json!({"username": "admin", "password": "wrong-password"}))
            .send()
    };
    let response = attempt("http://evil.example".into()).await.unwrap();
    assert_eq!(response.status(), 403);
    assert_eq!(
        response.json::<Value>().await.unwrap()["error"],
        "Cross-site request refused"
    );
    assert_eq!(attempt(panel.url.clone()).await.unwrap().status(), 401);
}

#[tokio::test]
async fn passwords_and_sessions_are_stored_hashed() {
    let home = home("hashed");
    let panel = Panel::start(&home);
    let response = client()
        .post(panel.api("/setup"))
        .json(&json!({"code": panel.code.clone().unwrap(), "username": "admin", "password": PASSWORD}))
        .send()
        .await
        .unwrap();
    let cookie = response.headers()["set-cookie"]
        .to_str()
        .unwrap()
        .to_string();
    let token = cookie.split(';').next().unwrap().split_once('=').unwrap().1;
    let db = rusqlite::Connection::open(home.join("blocky.db")).unwrap();
    let hash: String = db
        .query_row("SELECT password_hash FROM users", [], |row| row.get(0))
        .unwrap();
    assert!(hash.starts_with("$argon2id$"));
    assert!(!hash.contains(PASSWORD));
    let stored: String = db
        .query_row("SELECT token_hash FROM sessions", [], |row| row.get(0))
        .unwrap();
    assert_eq!(stored.len(), 64);
    assert_ne!(stored, token);
}

#[tokio::test]
async fn serves_the_images_of_the_panel_without_signing_in() {
    let home = home("images");
    let panel = Panel::start(&home);
    let browser = client();
    for name in ["hero", "survival", "modded", "creative"] {
        let response = browser
            .get(format!("{}/images/{name}.jpg", panel.url))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 200);
        assert_eq!(response.headers()["content-type"], "image/jpeg");
    }
    let missing = browser
        .get(format!("{}/images/other.jpg", panel.url))
        .send()
        .await
        .unwrap();
    assert_eq!(missing.status(), 404);
}
