use std::path::{Path, PathBuf};

use assert_cmd::Command;
use predicates::prelude::*;
use predicates::str::{contains, is_match};

mod common;
use common::Running;

fn home(test: &str) -> PathBuf {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("backups-{test}"));
    let _ = std::fs::remove_dir_all(&home);
    let directory = home.join("servers").join("survival");
    let server = directory.join("server");
    std::fs::create_dir_all(server.join("world/region")).unwrap();
    std::fs::write(server.join("world/region/r.0.0.mca"), [1u8, 2, 3]).unwrap();
    std::fs::write(server.join("server.properties"), "motd=Before\n").unwrap();
    let metadata = format!(
        r#"{{"id":"survival","name":"survival","version":"1.21.4","server_type":"paper","runtime":"local","status":"stopped","memory_mb":2048,"port":25565,"directory":{directory:?}}}"#
    );
    std::fs::write(directory.join("metadata.json"), metadata).unwrap();
    home
}

fn server(home: &Path) -> PathBuf {
    home.join("servers/survival/server")
}

fn backups(home: &Path, args: &[&str]) -> Command {
    let mut command = Command::cargo_bin("blocky").unwrap();
    command
        .arg("--home")
        .arg(home)
        .args(["backups", "survival"])
        .args(args);
    command
}

fn created(home: &Path) -> String {
    let output = backups(home, &["create"]).assert().success();
    let text = String::from_utf8(output.get_output().stdout.clone()).unwrap();
    text.strip_prefix("Created backup ")
        .and_then(|rest| rest.split_once(' '))
        .map(|(name, _)| name.to_string())
        .unwrap()
}

#[test]
fn creates_lists_and_deletes_backups() {
    let home = home("create");
    backups(&home, &[])
        .assert()
        .success()
        .stdout("No backups yet\n");
    let first = created(&home);
    assert!(
        is_match(r"^\d{4}-\d{2}-\d{2}_\d{2}-\d{2}-\d{2}\.zip$")
            .unwrap()
            .eval(&first),
        "{first}"
    );
    let second = created(&home);
    let same_second = first.replace(".zip", "-1.zip");
    assert!(second == same_second || second > first, "{first} {second}");
    let listing = backups(&home, &[]).assert().success();
    let lines: Vec<String> = String::from_utf8(listing.get_output().stdout.clone())
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].starts_with(&format!("{second}\t")), "{lines:?}");
    assert!(home.join("backups/survival").join(&second).is_file());
    backups(&home, &["rm", &second])
        .write_stdin("n\n")
        .assert()
        .success()
        .stdout(contains(format!("Kept {second}")));
    backups(&home, &["rm", &second, "--yes"])
        .assert()
        .success()
        .stdout(format!("Deleted backup {second}\n"));
    assert!(!home.join("backups/survival").join(&second).exists());
    backups(
        &home,
        &["rm", "../../servers/survival/metadata.json", "--yes"],
    )
    .assert()
    .failure()
    .stderr("error: server survival has no backup ../../servers/survival/metadata.json\n");
}

#[test]
fn restore_brings_back_files_and_keeps_the_current_state() {
    let home = home("restore");
    let original = created(&home);
    std::fs::write(server(&home).join("server.properties"), "motd=After\n").unwrap();
    std::fs::write(server(&home).join("griefed.txt"), "oops").unwrap();
    backups(&home, &["restore", &original])
        .write_stdin("y\n")
        .assert()
        .success()
        .stdout(
            is_match(format!(
                r"Saved the current state as backup \S+\.zip\nRestored survival from {}\n$",
                regex_escape(&original)
            ))
            .unwrap(),
        );
    assert_eq!(
        std::fs::read_to_string(server(&home).join("server.properties")).unwrap(),
        "motd=Before\n"
    );
    assert_eq!(
        std::fs::read(server(&home).join("world/region/r.0.0.mca")).unwrap(),
        [1, 2, 3]
    );
    assert!(!server(&home).join("griefed.txt").exists());
    assert_eq!(
        std::fs::read_dir(home.join("backups/survival"))
            .unwrap()
            .count(),
        2
    );
    assert!(!home.join("servers/survival/server.previous").exists());
    backups(&home, &["restore", "missing.zip", "--yes"])
        .assert()
        .failure()
        .stderr("error: server survival has no backup missing.zip\n");
}

#[test]
fn running_server_is_not_backed_up_or_restored() {
    let home = home("running");
    let original = created(&home);
    let running = Running::start(&home, "survival");
    backups(&home, &["create"])
        .assert()
        .failure()
        .stderr("error: stop server survival first\n");
    backups(&home, &["restore", &original, "--yes"])
        .assert()
        .failure()
        .stderr("error: stop server survival first\n");
    running.stop();
    backups(&home, &["create"]).assert().success();
    assert!(predicate::path::exists().eval(&home.join("backups/survival").join(&original)));
}

fn regex_escape(text: &str) -> String {
    text.replace('.', r"\.").replace('-', r"\-")
}

#[test]
fn sets_shows_and_turns_off_automatic_backups() {
    let home = home("auto");
    backups(&home, &["auto"])
        .assert()
        .success()
        .stdout("Automatic backups are off\n");
    backups(&home, &["auto", "--every", "6", "--keep", "10"])
        .assert()
        .success()
        .stdout("Automatic backups every 6 h while survival runs, keeping the newest 10\n");
    backups(&home, &["auto"])
        .assert()
        .success()
        .stdout(contains("every 6 h"));
    backups(&home, &["auto", "--every", "2", "--keep", "10"])
        .assert()
        .failure()
        .stderr("error: back up every 1, 3, 6, 12 or 24 hours and keep at least 1 backup\n");
    backups(&home, &["auto", "--every", "6"]).assert().failure();
    backups(&home, &["auto", "--off"])
        .assert()
        .success()
        .stdout("Automatic backups are off\n");
    std::fs::create_dir_all(home.join("backups/survival")).unwrap();
    std::fs::write(
        home.join("backups/survival/2020-01-01_00-00-00-auto.zip"),
        "z",
    )
    .unwrap();
    backups(&home, &[])
        .assert()
        .success()
        .stdout("2020-01-01_00-00-00-auto.zip\t1\tautomatic\n");
}
