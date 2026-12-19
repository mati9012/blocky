use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use predicates::prelude::*;

fn get(address: &str, path: &str) -> String {
    let mut stream = TcpStream::connect(address).unwrap();
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    response
}

#[test]
fn web_runs_the_panel_with_a_setup_code() {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("web-panel");
    let _ = std::fs::remove_dir_all(&home);
    let mut child = Command::new(assert_cmd::cargo::cargo_bin("blocky"))
        .arg("--home")
        .arg(&home)
        .args(["web", "--host", "127.0.0.1", "--port", "0"])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let listening = lines.next().unwrap().unwrap();
    let address = listening
        .strip_prefix("Blocky server listening on http://")
        .unwrap()
        .to_string();
    let code = lines.next().unwrap().unwrap();
    assert!(
        predicate::str::is_match("^Setup code: [A-Z0-9]{4}-[A-Z0-9]{4}$")
            .unwrap()
            .eval(&code),
        "{code}"
    );
    let status = get(&address, "/api/v1/status");
    for field in [r#""setup":true"#, r#""user":null"#, r#""role":null"#] {
        assert!(status.contains(field), "{status}");
    }
    assert!(get(&address, "/").contains("<title>Blocky</title>"));
    child.kill().unwrap();
    child.wait().unwrap();
}

#[test]
fn web_explains_a_busy_port() {
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = taken.local_addr().unwrap().port().to_string();
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("web-busy");
    let _ = std::fs::remove_dir_all(&home);
    assert_cmd::Command::cargo_bin("blocky")
        .unwrap()
        .arg("--home")
        .arg(&home)
        .args(["web", "--host", "127.0.0.1", "--port", &port])
        .assert()
        .failure()
        .stderr(predicate::str::starts_with("error: "));
}
