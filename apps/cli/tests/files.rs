use std::path::{Path, PathBuf};

use assert_cmd::Command;
use predicates::str::contains;

mod common;
use common::Running;

fn home(test: &str, status: &str) -> PathBuf {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("files-{test}"));
    let _ = std::fs::remove_dir_all(&home);
    let directory = home.join("servers").join("survival");
    let server = directory.join("server");
    std::fs::create_dir_all(server.join("plugins/Essentials")).unwrap();
    std::fs::create_dir_all(server.join("world")).unwrap();
    std::fs::write(server.join("plugins/Essentials/config.yml"), "motd: hi\n").unwrap();
    std::fs::write(server.join("plugins/Essentials.jar"), [0u8, 159, 146, 150]).unwrap();
    std::fs::write(server.join("eula.txt"), "eula=true\n").unwrap();
    std::fs::write(server.join("ops.json"), "[]").unwrap();
    let metadata = format!(
        r#"{{"id":"survival","name":"survival","version":"1.21.4","server_type":"paper","runtime":"local","status":"{status}","memory_mb":2048,"port":25565,"directory":{directory:?}}}"#
    );
    std::fs::write(directory.join("metadata.json"), metadata).unwrap();
    home
}

fn server(home: &Path) -> PathBuf {
    home.join("servers/survival/server")
}

fn files(home: &Path, args: &[&str]) -> Command {
    let mut command = Command::cargo_bin("blocky").unwrap();
    command
        .arg("--home")
        .arg(home)
        .args(["files", "survival"])
        .args(args);
    command
}

#[test]
fn lists_folders_first_and_reads_text_files() {
    let home = home("list", "stopped");
    files(&home, &[])
        .assert()
        .success()
        .stdout("plugins/\nworld/\neula.txt\t10\nops.json\t2\n");
    files(&home, &["plugins"])
        .assert()
        .success()
        .stdout("Essentials/\nEssentials.jar\t4\n");
    files(&home, &["cat", "plugins/Essentials/config.yml"])
        .assert()
        .success()
        .stdout("motd: hi\n");
    files(&home, &["cat", "plugins/Essentials.jar"])
        .assert()
        .failure()
        .stderr(contains(
            "plugins/Essentials.jar is binary or larger than 1 MB, download it instead",
        ));
    std::fs::write(server(&home).join("big.txt"), "a".repeat(1024 * 1024 + 1)).unwrap();
    files(&home, &["cat", "big.txt"])
        .assert()
        .failure()
        .stderr(contains("big.txt is binary or larger than 1 MB"));
    files(&home, &["eula.txt"])
        .assert()
        .failure()
        .stderr(contains("eula.txt is not a folder"));
    files(&home, &["nope"])
        .assert()
        .failure()
        .stderr(contains("nope not found"));
}

#[test]
fn writes_text_from_stdin_and_reminds_to_restart() {
    let home = home("write", "stopped");
    std::fs::write(server(&home).join("server.jar"), "").unwrap();
    let running = Running::start(&home, "survival");
    files(&home, &["write", "plugins/Essentials/config.yml"])
        .write_stdin("motd: welcome\n")
        .assert()
        .success()
        .stdout("Saved plugins/Essentials/config.yml\nRestart survival to apply the changes\n");
    running.stop();
    assert_eq!(
        std::fs::read_to_string(server(&home).join("plugins/Essentials/config.yml")).unwrap(),
        "motd: welcome\n"
    );
}

#[test]
fn creates_renames_moves_and_copies_with_overwrite_guard() {
    let home = home("change", "stopped");
    let root = server(&home);
    files(&home, &["mkdir", "plugins/old"])
        .assert()
        .success()
        .stdout("Created folder plugins/old\n");
    assert!(root.join("plugins/old").is_dir());
    files(&home, &["mkdir", "plugins/old"])
        .assert()
        .failure()
        .stderr(contains("plugins/old already exists"));
    files(&home, &["rename", "ops.json", "eula.txt"])
        .assert()
        .failure()
        .stderr(contains(
            "eula.txt already exists; pass --force to replace it",
        ));
    files(&home, &["rename", "ops.json", "operators.json"])
        .assert()
        .success()
        .stdout("Renamed ops.json to operators.json\n");
    files(&home, &["rename", "operators.json", "../x"])
        .assert()
        .failure()
        .stderr(contains("../x is outside the server folder"));
    files(&home, &["mv", "plugins/Essentials.jar", "plugins/old"])
        .assert()
        .success()
        .stdout("Moved plugins/Essentials.jar to plugins/old/Essentials.jar\n");
    assert!(!root.join("plugins/Essentials.jar").exists());
    files(&home, &["cp", "plugins/Essentials", "world"])
        .assert()
        .success()
        .stdout("Copied plugins/Essentials to world/Essentials\n");
    assert_eq!(
        std::fs::read_to_string(root.join("world/Essentials/config.yml")).unwrap(),
        "motd: hi\n"
    );
    std::fs::write(root.join("plugins/Essentials/config.yml"), "motd: new\n").unwrap();
    files(&home, &["cp", "plugins/Essentials", "world"])
        .assert()
        .failure()
        .stderr(contains("world/Essentials already exists"));
    files(&home, &["cp", "plugins/Essentials", "world", "--force"])
        .assert()
        .success();
    assert_eq!(
        std::fs::read_to_string(root.join("world/Essentials/config.yml")).unwrap(),
        "motd: new\n"
    );
    files(&home, &["mv", "plugins", "plugins/old"])
        .assert()
        .failure()
        .stderr(contains(
            "cannot put plugins at plugins/old/plugins, inside itself",
        ));
    files(&home, &["mv", "eula.txt", "operators.json"])
        .assert()
        .failure()
        .stderr(contains("operators.json is not a folder"));
}

#[test]
fn delete_asks_for_confirmation() {
    let home = home("delete", "stopped");
    let root = server(&home);
    files(&home, &["rm", "world"])
        .write_stdin("n\n")
        .assert()
        .success()
        .stdout("Delete world? [y/N] Kept world\n");
    assert!(root.join("world").exists());
    files(&home, &["rm", "plugins"])
        .write_stdin("y\n")
        .assert()
        .success()
        .stdout("Delete plugins? [y/N] Deleted plugins\n");
    assert!(!root.join("plugins").exists());
    files(&home, &["rm", "eula.txt", "--yes"])
        .assert()
        .success()
        .stdout("Deleted eula.txt\n");
    files(&home, &["rm", ".", "--yes"])
        .assert()
        .failure()
        .stderr(contains(". is outside the server folder"));
    assert!(root.exists());
}

#[test]
fn uploads_and_downloads_with_overwrite_guard() {
    let home = home("transfer", "stopped");
    let root = server(&home);
    let local = home.join("local");
    std::fs::create_dir_all(&local).unwrap();
    std::fs::write(local.join("LuckPerms.jar"), "jar").unwrap();
    files(&home, &["upload"])
        .arg(local.join("LuckPerms.jar"))
        .arg("plugins")
        .assert()
        .success()
        .stdout(contains("to plugins/LuckPerms.jar"));
    assert_eq!(
        std::fs::read_to_string(root.join("plugins/LuckPerms.jar")).unwrap(),
        "jar"
    );
    files(&home, &["upload"])
        .arg(local.join("LuckPerms.jar"))
        .arg("plugins")
        .assert()
        .failure()
        .stderr(contains("plugins/LuckPerms.jar already exists"));
    files(&home, &["upload"])
        .arg(local.join("LuckPerms.jar"))
        .assert()
        .success()
        .stdout(contains("to LuckPerms.jar"));
    files(&home, &["download", "plugins/Essentials"])
        .arg(local.join("backup"))
        .assert()
        .success()
        .stdout(contains("Downloaded plugins/Essentials to"));
    assert_eq!(
        std::fs::read_to_string(local.join("backup/config.yml")).unwrap(),
        "motd: hi\n"
    );
    files(&home, &["download", "eula.txt"])
        .arg(local.join("LuckPerms.jar"))
        .assert()
        .failure()
        .stderr(contains("already exists; pass --force"));
    files(&home, &["download", "eula.txt", "--force"])
        .arg(local.join("LuckPerms.jar"))
        .assert()
        .success();
    assert_eq!(
        std::fs::read_to_string(local.join("LuckPerms.jar")).unwrap(),
        "eula=true\n"
    );
}

#[test]
fn refuses_paths_outside_the_server_folder() {
    let home = home("outside", "stopped");
    for path in [
        "../metadata.json",
        "plugins/../../metadata.json",
        "/etc/hosts",
    ] {
        files(&home, &["cat", path])
            .assert()
            .failure()
            .stderr(contains(format!("{path} is outside the server folder")));
    }
    files(&home, &["write", "../metadata.json"])
        .write_stdin("{}")
        .assert()
        .failure();
    assert!(!home.join("servers/survival/metadata.json").exists());
}

#[cfg(unix)]
#[test]
fn hides_and_blocks_symlinks() {
    use predicates::prelude::*;
    let home = home("symlink", "stopped");
    let root = server(&home);
    std::os::unix::fs::symlink(&home, root.join("escape")).unwrap();
    files(&home, &[])
        .assert()
        .success()
        .stdout(predicates::str::contains("escape").not());
    files(&home, &["escape"])
        .assert()
        .failure()
        .stderr(contains("escape is outside the server folder"));
    files(&home, &["cat", "escape/servers/survival/metadata.json"])
        .assert()
        .failure()
        .stderr(contains("is outside the server folder"));
    files(&home, &["rm", "escape", "--yes"]).assert().failure();
    assert!(home.join("servers").exists());
}
