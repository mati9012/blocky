mod common;

use common::{PASSWORD, Panel, client, create_admin, home};
use serde_json::{Value, json};

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

async fn send(request: reqwest::RequestBuilder) -> (u16, Value) {
    let response = request.send().await.unwrap();
    (response.status().as_u16(), response.json().await.unwrap())
}

#[tokio::test]
async fn sign_in_asks_for_the_authenticator_code_once_turned_on() {
    let home = home("two-factor");
    let panel = Panel::start(&home);
    let admin = create_admin(&panel).await;
    let route = panel.api("/account/two-factor");

    let (status, early) = send(admin.put(&route).json(&json!({"code": "123456"}))).await;
    assert_eq!(
        (status, early),
        (409, json!({"error": "Start two-factor setup first"}))
    );

    let (status, setup) = send(admin.post(&route)).await;
    assert_eq!(status, 200);
    let secret = setup["secret"].as_str().unwrap().to_string();
    assert_eq!(secret.len(), 32);
    assert_eq!(
        setup["uri"],
        format!("otpauth://totp/Blocky:admin?secret={secret}&issuer=Blocky")
    );
    assert!(setup["qr"].as_str().unwrap().contains("<svg"));
    let (status, wrong) = send(admin.put(&route).json(&json!({"code": "000000x"}))).await;
    assert_eq!(status, 400, "{wrong}");
    let code = blocky_server::totp::code(&secret, now()).unwrap();
    let (status, on) = send(admin.put(&route).json(&json!({"code": code}))).await;
    assert_eq!(
        (status, on),
        (200, json!({"message": "Two-factor sign-in is on"}))
    );
    let (_, me) = send(admin.get(panel.api("/status"))).await;
    assert_eq!(me["two_factor"], true);

    let login = |code: &str| {
        client()
            .post(panel.api("/login"))
            .json(&json!({"username": "admin", "password": PASSWORD, "code": code}))
    };
    let (status, asked) = send(login("")).await;
    assert_eq!(
        (status, asked),
        (
            401,
            json!({"error": "Enter the 6-digit code from your authenticator app", "two_factor": true})
        )
    );
    let fresh = blocky_server::totp::code(&secret, now()).unwrap();
    let (status, signed) = send(login(&fresh)).await;
    assert_eq!((status, signed), (200, json!({"user": "admin"})));
    let (status, replayed) = send(login(&fresh)).await;
    assert_eq!((status, replayed), (401, json!({"error": "Wrong code"})));

    let (status, kept) = send(
        admin
            .delete(&route)
            .json(&json!({"password": "nope-nope-1"})),
    )
    .await;
    assert_eq!((status, kept), (403, json!({"error": "Password is wrong"})));
    let (status, off) = send(admin.delete(&route).json(&json!({"password": PASSWORD}))).await;
    assert_eq!(
        (status, off),
        (200, json!({"message": "Two-factor sign-in is off"}))
    );
    assert_eq!(send(login("")).await.0, 200);
}

#[tokio::test]
async fn admins_turn_off_two_factor_for_a_user_who_lost_the_phone() {
    let home = home("two-factor-reset");
    let panel = Panel::start(&home);
    let admin = create_admin(&panel).await;
    let route = panel.api("/account/two-factor");
    let secret = send(admin.post(&route)).await.1["secret"]
        .as_str()
        .unwrap()
        .to_string();
    let code = blocky_server::totp::code(&secret, now()).unwrap();
    send(admin.put(&route).json(&json!({"code": code}))).await;
    let (_, users) = send(admin.get(panel.api("/users"))).await;
    assert_eq!(users[0]["two_factor"], true);
    let id = users[0]["id"].as_i64().unwrap();
    let (status, _) = send(
        admin
            .put(panel.api(&format!("/users/{id}")))
            .json(&json!({"two_factor": false})),
    )
    .await;
    assert_eq!(status, 200);
    let (_, users) = send(admin.get(panel.api("/users"))).await;
    assert_eq!(users[0]["two_factor"], false);
}
