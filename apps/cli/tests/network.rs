use std::path::{Path, PathBuf};

use assert_cmd::Command;
use predicates::str::contains;

mod api;
mod common;
use common::Running;

fn home() -> PathBuf {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("network");
    let _ = std::fs::remove_dir_all(&home);
    for (name, port) in [("survival", 25781), ("creative", 25782)] {
        let directory = home.join("servers").join(name);
        std::fs::create_dir_all(directory.join("server")).unwrap();
        std::fs::write(
            directory.join("server/server.properties"),
            format!("motd=Hi\nserver-port={port}\n"),
        )
        .unwrap();
        let metadata = format!(
            r#"{{"id":"{name}","name":"{name}","version":"1.21.4","server_type":"paper","runtime":"local","status":"stopped","memory_mb":2048,"port":25565,"directory":{directory:?}}}"#
        );
        std::fs::write(directory.join("metadata.json"), metadata).unwrap();
    }
    home
}

fn network(home: &Path, args: &[&str]) -> Command {
    let mut command = Command::cargo_bin("blocky").unwrap();
    command
        .arg("--home")
        .arg(home)
        .args(["network", "survival"])
        .args(args);
    command
}

#[test]
fn shows_addresses_and_changes_the_port() {
    let home = home();
    network(&home, &[])
        .assert()
        .success()
        .stdout(contains("Local: 127.0.0.1:25781\nLAN: "));
    let api = api::fake_api(|_| vec![("/".into(), b"203.0.113.7\n".to_vec())]);
    network(&home, &["--public", "--api", &api])
        .assert()
        .success()
        .stdout(contains("Public: 203.0.113.7:25781\n"));

    network(&home, &["--port", "25782"])
        .assert()
        .failure()
        .stderr("error: port 25782 is used by server creative\n");
    let taken = std::net::TcpListener::bind("0.0.0.0:0").unwrap();
    let busy = taken.local_addr().unwrap().port().to_string();
    network(&home, &["--port", &busy])
        .assert()
        .failure()
        .stderr(format!(
            "error: port {busy} is already in use on this computer\n"
        ));
    network(&home, &["--port", "0"])
        .assert()
        .failure()
        .stderr("error: server-port=0 is invalid: expected a number from 1 to 65535\n");
    network(&home, &["--port", "25783"])
        .assert()
        .success()
        .stdout(contains("Port changed to 25783\nLocal: 127.0.0.1:25783\n"));
    assert_eq!(
        std::fs::read_to_string(home.join("servers/survival/server/server.properties")).unwrap(),
        "motd=Hi\nserver-port=25783\n"
    );

    let running = Running::start(&home, "survival");
    network(&home, &["--port", "25784"])
        .assert()
        .failure()
        .stderr("error: stop server survival first\n");
    running.stop();
}
