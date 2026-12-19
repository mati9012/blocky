mod common;

use std::path::Path;

use assert_cmd::Command;
use common::{PASSWORD, Panel, home};
use serde_json::json;

fn tls(file: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/tls")
        .join(file)
}

fn trusting_client() -> reqwest::Client {
    let ca = reqwest::Certificate::from_pem(&std::fs::read(tls("ca.pem")).unwrap()).unwrap();
    reqwest::Client::builder()
        .add_root_certificate(ca)
        .cookie_store(true)
        .build()
        .unwrap()
}

#[tokio::test]
async fn serves_the_panel_over_https_with_secure_cookies() {
    let home = home("https");
    let (cert, key) = (tls("cert.pem"), tls("key.pem"));
    let panel = Panel::launch(
        &home,
        "http://127.0.0.1:9",
        &[
            "--cert".as_ref(),
            cert.as_os_str(),
            "--key".as_ref(),
            key.as_os_str(),
        ],
    );
    assert!(panel.url.starts_with("https://127.0.0.1:"), "{}", panel.url);
    let client = trusting_client();
    let page = client.get(&panel.url).send().await.unwrap();
    assert_eq!(page.status(), 200);
    let setup = client
        .post(panel.api("/setup"))
        .json(&json!({"code": panel.code.clone().unwrap(), "username": "admin", "password": PASSWORD}))
        .send()
        .await
        .unwrap();
    assert_eq!(setup.status(), 200);
    let cookie = setup.headers()["set-cookie"].to_str().unwrap().to_string();
    assert!(cookie.ends_with("; Secure"), "{cookie}");
    let servers = client.get(panel.api("/servers")).send().await.unwrap();
    assert_eq!(servers.status(), 200);
    let plain = panel.url.replace("https://", "http://");
    assert!(common::client().get(&plain).send().await.is_err());
}

#[test]
fn refuses_to_start_without_a_readable_certificate() {
    let home = home("https-missing");
    let failed = |args: &[&std::ffi::OsStr]| {
        let output = Command::cargo_bin("blocky-server")
            .unwrap()
            .arg("--home")
            .arg(&home)
            .args(["--port", "0"])
            .args(args)
            .output()
            .unwrap();
        assert!(!output.status.success());
        String::from_utf8(output.stderr).unwrap()
    };
    let key = tls("key.pem");
    let missing = failed(&[
        "--cert".as_ref(),
        "missing.pem".as_ref(),
        "--key".as_ref(),
        key.as_os_str(),
    ]);
    assert!(
        missing.starts_with("error: cannot load the HTTPS certificate missing.pem with key "),
        "{missing}"
    );
    let cert = tls("cert.pem");
    let alone = failed(&["--cert".as_ref(), cert.as_os_str()]);
    assert!(alone.contains("--key"), "{alone}");
}
