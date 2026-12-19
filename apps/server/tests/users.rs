mod common;

use common::{PASSWORD, Panel, add_server, client, create_admin, home};
use reqwest::{Client, Method};
use serde_json::{Value, json};

async fn call(client: &Client, method: Method, url: String, body: Option<Value>) -> (u16, Value) {
    let mut request = client.request(method, url);
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request.send().await.unwrap();
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}

async fn login(panel: &Panel, username: &str, password: &str) -> Client {
    let client = client();
    let (status, _) = call(
        &client,
        Method::POST,
        panel.api("/login"),
        Some(json!({"username": username, "password": password})),
    )
    .await;
    assert_eq!(status, 200, "{username} signs in");
    client
}

fn id_of(users: &Value, name: &str) -> i64 {
    users
        .as_array()
        .unwrap()
        .iter()
        .find(|user| user["name"] == name)
        .unwrap()["id"]
        .as_i64()
        .unwrap()
}

#[tokio::test]
async fn admin_manages_users_and_roles_limit_what_they_can_do() {
    let home = home("users-api");
    add_server(&home, "survival");
    let panel = Panel::start(&home);
    let admin = create_admin(&panel).await;
    let api = |path: &str| panel.api(path);
    assert_eq!(
        call(&admin, Method::GET, api("/status"), None).await.1["role"],
        "admin"
    );
    for (name, role) in [("olek", "operator"), ("vera", "viewer")] {
        let (status, body) = call(
            &admin,
            Method::POST,
            api("/users"),
            Some(json!({"username": name, "password": PASSWORD, "role": role})),
        )
        .await;
        assert_eq!(
            (status, body["message"].clone()),
            (200, json!(format!("Added {name}")))
        );
    }
    assert_eq!(
        call(
            &admin,
            Method::POST,
            api("/users"),
            Some(json!({"username": "vera", "password": PASSWORD, "role": "viewer"}))
        )
        .await,
        (409, json!({"error": "Username vera is taken"}))
    );
    assert_eq!(
        call(
            &admin,
            Method::POST,
            api("/users"),
            Some(json!({"username": "short", "password": "x", "role": "viewer"}))
        )
        .await
        .0,
        400
    );
    let (_, users) = call(&admin, Method::GET, api("/users"), None).await;
    assert_eq!(
        users
            .as_array()
            .unwrap()
            .iter()
            .map(|user| (
                user["name"].as_str().unwrap(),
                user["role"].as_str().unwrap()
            ))
            .collect::<Vec<_>>(),
        vec![("admin", "admin"), ("olek", "operator"), ("vera", "viewer")]
    );
    let (admin_id, olek_id, vera_id) = (
        id_of(&users, "admin"),
        id_of(&users, "olek"),
        id_of(&users, "vera"),
    );

    let vera = login(&panel, "vera", PASSWORD).await;
    let refused = (403, json!({"error": "Your role does not allow this"}));
    assert_eq!(
        call(&vera, Method::GET, api("/status"), None).await.1["role"],
        "viewer"
    );
    assert_eq!(call(&vera, Method::GET, api("/servers"), None).await.0, 200);
    assert_eq!(
        call(&vera, Method::GET, api("/servers/survival/stats"), None)
            .await
            .0,
        200
    );
    assert_eq!(
        call(&vera, Method::GET, api("/servers/survival/logs"), None)
            .await
            .0,
        200
    );
    assert_eq!(
        call(&vera, Method::POST, api("/servers/survival/start"), None).await,
        refused
    );
    assert_eq!(
        call(
            &vera,
            Method::GET,
            api("/servers/survival/files?path="),
            None
        )
        .await,
        refused
    );
    assert_eq!(
        call(
            &vera,
            Method::GET,
            api("/servers/survival/properties"),
            None
        )
        .await,
        refused
    );
    assert_eq!(call(&vera, Method::GET, api("/users"), None).await, refused);

    let olek = login(&panel, "olek", PASSWORD).await;
    assert_eq!(
        call(
            &olek,
            Method::GET,
            api("/servers/survival/files?path="),
            None
        )
        .await
        .0,
        200
    );
    assert_eq!(
        call(
            &olek,
            Method::GET,
            api("/servers/survival/properties"),
            None
        )
        .await
        .0,
        200
    );
    assert_eq!(
        call(&olek, Method::DELETE, api("/servers/survival"), None).await,
        refused
    );
    assert_eq!(
        call(&olek, Method::POST, api("/servers"), Some(json!({})))
            .await
            .0,
        403
    );
    assert_eq!(call(&olek, Method::GET, api("/users"), None).await, refused);

    let user = |id: i64| api(&format!("/users/{id}"));
    assert_eq!(
        call(
            &admin,
            Method::PUT,
            user(vera_id),
            Some(json!({"role": "operator"}))
        )
        .await
        .0,
        200
    );
    assert_eq!(
        call(
            &vera,
            Method::GET,
            api("/servers/survival/properties"),
            None
        )
        .await
        .0,
        200
    );
    let keep_admin = (409, json!({"error": "Keep at least one admin"}));
    assert_eq!(
        call(
            &admin,
            Method::PUT,
            user(admin_id),
            Some(json!({"role": "viewer"}))
        )
        .await,
        keep_admin
    );
    assert_eq!(
        call(&admin, Method::DELETE, user(admin_id), None).await,
        keep_admin
    );

    assert_eq!(
        call(
            &admin,
            Method::PUT,
            user(olek_id),
            Some(json!({"password": "brand-new-pass"}))
        )
        .await
        .0,
        200
    );
    assert_eq!(call(&olek, Method::GET, api("/servers"), None).await.0, 401);
    let olek = login(&panel, "olek", "brand-new-pass").await;

    let own = api("/account/password");
    assert_eq!(
        call(
            &vera,
            Method::PUT,
            own.clone(),
            Some(json!({"current": "wrong-password", "password": "vera-new-pass"}))
        )
        .await,
        (403, json!({"error": "Current password is wrong"}))
    );
    assert_eq!(
        call(
            &vera,
            Method::PUT,
            own,
            Some(json!({"current": PASSWORD, "password": "vera-new-pass"}))
        )
        .await,
        (200, json!({"message": "Password changed"}))
    );
    assert_eq!(call(&vera, Method::GET, api("/servers"), None).await.0, 200);
    login(&panel, "vera", "vera-new-pass").await;

    assert_eq!(
        call(&admin, Method::DELETE, user(olek_id), None).await,
        (200, json!({"message": "Deleted olek"}))
    );
    assert_eq!(call(&olek, Method::GET, api("/servers"), None).await.0, 401);
    assert_eq!(
        call(&admin, Method::DELETE, user(olek_id), None).await.0,
        404
    );
}
