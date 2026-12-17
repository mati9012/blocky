use std::path::{Path, PathBuf};

use assert_cmd::Command;
use predicates::str::contains;

mod common;
use common::Running;

fn home(test: &str, kind: &str) -> PathBuf {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("plugins-{test}"));
    let _ = std::fs::remove_dir_all(&home);
    let directory = home.join("servers").join("survival");
    let plugins = directory.join("server/plugins");
    std::fs::create_dir_all(plugins.join("Essentials")).unwrap();
    std::fs::write(plugins.join("Essentials.jar"), [1u8; 10]).unwrap();
    std::fs::write(plugins.join("worldedit.jar.disabled"), [2u8; 4]).unwrap();
    std::fs::write(plugins.join("notes.txt"), "not a plugin").unwrap();
    let metadata = format!(
        r#"{{"id":"survival","name":"survival","version":"1.21.4","server_type":"{kind}","runtime":"local","status":"stopped","memory_mb":2048,"port":25565,"directory":{directory:?}}}"#
    );
    std::fs::write(directory.join("metadata.json"), metadata).unwrap();
    home
}

fn plugins_folder(home: &Path) -> PathBuf {
    home.join("servers/survival/server/plugins")
}

fn plugins(home: &Path, args: &[&str]) -> Command {
    let mut command = Command::cargo_bin("blocky").unwrap();
    command
        .arg("--home")
        .arg(home)
        .args(["plugins", "survival"])
        .args(args);
    command
}

#[test]
fn lists_enables_disables_adds_and_deletes_plugins() {
    let home = home("manage", "paper");
    let folder = plugins_folder(&home);
    plugins(&home, &[])
        .assert()
        .success()
        .stdout("Essentials.jar\tenabled\t10\nworldedit.jar\tdisabled\t4\n");
    plugins(&home, &["disable", "Essentials.jar"])
        .assert()
        .success()
        .stdout("Disabled Essentials.jar\n");
    assert!(folder.join("Essentials.jar.disabled").is_file());
    plugins(&home, &["enable", "worldedit.jar"])
        .assert()
        .success()
        .stdout("Enabled worldedit.jar\n");
    assert!(folder.join("worldedit.jar").is_file());
    plugins(&home, &["enable", "missing.jar"])
        .assert()
        .failure()
        .stderr("error: server survival has no plugin missing.jar\n");
    plugins(&home, &["disable", "../../metadata.json"])
        .assert()
        .failure()
        .stderr("error: ../../metadata.json is not a plugin .jar file\n");

    let local = home.join("LuckPerms.jar");
    std::fs::write(&local, [3u8; 7]).unwrap();
    plugins(&home, &["add", local.to_str().unwrap()])
        .assert()
        .success()
        .stdout("Added LuckPerms.jar\n");
    plugins(&home, &["add", local.to_str().unwrap()])
        .assert()
        .failure()
        .stderr("error: LuckPerms.jar already exists; pass --force to replace it\n");
    let replaced = home.join("Essentials.jar");
    std::fs::write(&replaced, [4u8; 3]).unwrap();
    plugins(&home, &["add", replaced.to_str().unwrap(), "--force"])
        .assert()
        .success();
    assert!(!folder.join("Essentials.jar.disabled").exists());
    plugins(&home, &[]).assert().success().stdout(
        "Essentials.jar\tenabled\t3\nLuckPerms.jar\tenabled\t7\nworldedit.jar\tenabled\t4\n",
    );

    plugins(&home, &["rm", "LuckPerms.jar"])
        .write_stdin("n\n")
        .assert()
        .success()
        .stdout(contains("Kept LuckPerms.jar"));
    plugins(&home, &["rm", "LuckPerms.jar", "--yes"])
        .assert()
        .success()
        .stdout("Deleted LuckPerms.jar\n");
    assert!(!folder.join("LuckPerms.jar").exists());
}

#[test]
fn vanilla_servers_have_no_plugins() {
    let home = home("vanilla", "vanilla");
    plugins(&home, &[])
        .assert()
        .failure()
        .stderr("error: server survival does not support plugins; use Paper or Purpur\n");
}

#[cfg(unix)]
#[test]
fn changes_on_a_running_server_ask_for_a_restart() {
    let home = home("running", "paper");
    let running = Running::start(&home, "survival");
    plugins(&home, &["disable", "Essentials.jar"])
        .assert()
        .success()
        .stdout("Disabled Essentials.jar. Restart survival to apply the changes\n");
    running.stop();
}
