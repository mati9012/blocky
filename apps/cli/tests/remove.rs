use std::path::{Path, PathBuf};

use assert_cmd::Command;
use predicates::prelude::*;
use predicates::str::contains;

mod common;
use common::Running;

fn home() -> PathBuf {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("remove-server");
    let _ = std::fs::remove_dir_all(&home);
    for name in ["survival", "creative"] {
        let directory = home.join("servers").join(name);
        std::fs::create_dir_all(directory.join("server")).unwrap();
        std::fs::write(
            directory.join("server/server.properties"),
            "server-port=25713\n",
        )
        .unwrap();
        let metadata = format!(
            r#"{{"id":"{name}","name":"{name}","version":"1.21.4","server_type":"paper","runtime":"local","status":"stopped","memory_mb":2048,"port":25565,"directory":{directory:?}}}"#
        );
        std::fs::write(directory.join("metadata.json"), metadata).unwrap();
    }
    home
}

fn blocky(home: &Path, args: &[&str]) -> Command {
    let mut command = Command::cargo_bin("blocky").unwrap();
    command.arg("--home").arg(home).args(args);
    command
}

fn activity(home: &Path, server: &str) -> i64 {
    rusqlite::Connection::open(home.join("blocky.db"))
        .unwrap()
        .query_row(
            "SELECT COUNT(*) FROM activity WHERE server = ?1",
            [server],
            |row| row.get(0),
        )
        .unwrap()
}

#[test]
fn deletes_a_stopped_server_with_its_backups_and_history() {
    let home = home();
    blocky(&home, &["backups", "survival", "create"])
        .assert()
        .success();
    assert!(activity(&home, "survival") > 0);
    let running = Running::start(&home, "survival");
    blocky(&home, &["server", "rm", "survival", "--yes"])
        .assert()
        .failure()
        .stderr("error: stop server survival first\n");
    running.stop();
    blocky(&home, &["server", "rm", "survival"])
        .write_stdin("n\n")
        .assert()
        .success()
        .stdout(contains("Kept survival"));
    assert!(home.join("servers/survival").is_dir());
    blocky(&home, &["server", "rm", "survival"])
        .write_stdin("y\n")
        .assert()
        .success()
        .stdout(contains("Deleted server survival"));
    assert!(!home.join("servers/survival").exists());
    assert!(!home.join("backups/survival").exists());
    assert_eq!(activity(&home, "survival"), 0);
    blocky(&home, &["servers"])
        .assert()
        .success()
        .stdout(contains("creative").and(contains("survival").not()));
    blocky(&home, &["server", "rm", "survival", "--yes"])
        .assert()
        .failure()
        .stderr("error: server survival not found\n");
}
