use std::path::{Path, PathBuf};

use assert_cmd::Command;
use predicates::str::contains;

mod api;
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
        .stderr("error: missing.jar is not installed on server survival\n");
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
        .stderr("error: server survival is Vanilla and runs no plugins or mods\n");
}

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

const PAPER_FILTER: &str =
    "loaders=%5B%22paper%22%2C%22spigot%22%2C%22bukkit%22%5D&game_versions=%5B%221.21.4%22%5D";

fn modrinth() -> String {
    api::fake_api(|base| {
        let version = |id: &str, project: &str, number: &str, file: &str, needs: &str| {
            format!(
                r#"[{{"id":"{id}","project_id":"{project}","version_number":"{number}","files":[{{"url":"{base}/files/{file}","filename":"{file}","primary":true}}],"dependencies":[{needs}]}}]"#
            )
            .into_bytes()
        };
        vec![
            (
                "/v2/search".into(),
                br#"{"total_hits":2,"hits":[{"slug":"oldplugin","title":"Old Plugin","description":"Old","downloads":5,"versions":["1.8.8"]},{"slug":"essentialsx","title":"EssentialsX","description":"Essentials","downloads":1000,"versions":["1.21.3","1.21.4"]}]}"#.to_vec(),
            ),
            (
                format!("/v2/project/essentialsx/version?{PAPER_FILTER}"),
                version(
                    "ess2",
                    "P_ESS",
                    "2.21.0",
                    "EssentialsX-2.21.0.jar",
                    r#"{"project_id":"P_VAULT","version_id":null,"dependency_type":"required"},{"project_id":"P_OPTIONAL","version_id":null,"dependency_type":"optional"}"#,
                ),
            ),
            (
                format!("/v2/project/P_ESS/version?{PAPER_FILTER}"),
                version("ess2", "P_ESS", "2.21.0", "EssentialsX-2.21.0.jar", ""),
            ),
            (
                format!("/v2/project/P_VAULT/version?{PAPER_FILTER}"),
                version("vault1", "P_VAULT", "1.7.3", "Vault.jar", ""),
            ),
            (
                format!("/v2/project/oldplugin/version?{PAPER_FILTER}"),
                b"[]".to_vec(),
            ),
            ("/files/EssentialsX-2.21.0.jar".into(), b"essentials".to_vec()),
            ("/files/Vault.jar".into(), b"vault".to_vec()),
        ]
    })
}

#[test]
fn searches_installs_and_updates_plugins_from_modrinth() {
    let home = home("modrinth", "paper");
    let api = modrinth();
    let run = |args: &[&str]| {
        let mut command = plugins(&home, args);
        command.args(["--api", &api]);
        command
    };
    run(&["search", "essentials"]).assert().success().stdout(
        "essentialsx\tEssentialsX\t1000 downloads\tcompatible\noldplugin\tOld Plugin\t5 downloads\tincompatible\n",
    );
    run(&["install", "oldplugin"])
        .assert()
        .failure()
        .stderr("error: oldplugin has no version for Paper 1.21.4\n");
    run(&["install", "essentialsx"])
        .assert()
        .success()
        .stdout("Installed EssentialsX-2.21.0.jar, Vault.jar\n");
    assert_eq!(
        std::fs::read(plugins_folder(&home).join("EssentialsX-2.21.0.jar")).unwrap(),
        b"essentials"
    );
    assert_eq!(
        std::fs::read(plugins_folder(&home).join("Vault.jar")).unwrap(),
        b"vault"
    );
    run(&["updates"])
        .assert()
        .success()
        .stdout("Everything from Modrinth is up to date\n");

    rusqlite::Connection::open(home.join("blocky.db"))
        .unwrap()
        .execute(
            "UPDATE downloads SET version = 'ess1' WHERE project = 'P_ESS'",
            [],
        )
        .unwrap();
    std::fs::write(plugins_folder(&home).join("EssentialsX-2.21.0.jar"), "old").unwrap();
    run(&["updates"])
        .assert()
        .success()
        .stdout("EssentialsX-2.21.0.jar\t2.21.0\n");
    run(&["update", "EssentialsX-2.21.0.jar"])
        .assert()
        .success()
        .stdout("Updated EssentialsX-2.21.0.jar to 2.21.0 as EssentialsX-2.21.0.jar\n");
    assert_eq!(
        std::fs::read(plugins_folder(&home).join("EssentialsX-2.21.0.jar")).unwrap(),
        b"essentials"
    );
    assert_eq!(
        std::fs::read_dir(home.join("backups/survival"))
            .unwrap()
            .count(),
        1
    );
    run(&["updates"])
        .assert()
        .success()
        .stdout("Everything from Modrinth is up to date\n");
    run(&["update", "Essentials.jar"])
        .assert()
        .failure()
        .stderr("error: Essentials.jar is not installed on server survival\n");
    plugins(&home, &["rm", "Vault.jar", "--yes"])
        .assert()
        .success();
    run(&["install", "essentialsx"])
        .assert()
        .success()
        .stdout("Installed EssentialsX-2.21.0.jar, Vault.jar\n");
}

const FABRIC_FILTER: &str = "loaders=%5B%22fabric%22%5D&game_versions=%5B%221.21.4%22%5D";

#[test]
fn installs_mods_with_their_dependencies_on_a_fabric_server() {
    let home = home("mods", "fabric");
    let api = api::fake_api(|base| {
        let version = |id: &str, project: &str, file: &str, needs: &str| {
            format!(
                r#"[{{"id":"{id}","project_id":"{project}","version_number":"1.0","files":[{{"url":"{base}/files/{file}","filename":"{file}","primary":true}}],"dependencies":[{needs}]}}]"#
            )
            .into_bytes()
        };
        vec![
            (
                "/v2/search".into(),
                br#"{"total_hits":2,"hits":[{"slug":"sodium","title":"Sodium","description":"Fast rendering","downloads":9000,"versions":["1.21.4"]}]}"#.to_vec(),
            ),
            (
                format!("/v2/project/sodium/version?{FABRIC_FILTER}"),
                version(
                    "s1",
                    "P_SODIUM",
                    "sodium-fabric.jar",
                    r#"{"project_id":"P_FABRIC_API","version_id":null,"dependency_type":"required"}"#,
                ),
            ),
            (
                format!("/v2/project/P_FABRIC_API/version?{FABRIC_FILTER}"),
                version("f1", "P_FABRIC_API", "fabric-api.jar", ""),
            ),
            ("/files/sodium-fabric.jar".into(), b"sodium".to_vec()),
            ("/files/fabric-api.jar".into(), b"fabric-api".to_vec()),
        ]
    });
    let mods = |args: &[&str]| {
        let mut command = Command::cargo_bin("blocky").unwrap();
        command
            .arg("--home")
            .arg(&home)
            .args(["mods", "survival"])
            .args(args)
            .args(["--api", &api]);
        command
    };
    mods(&[])
        .assert()
        .success()
        .stdout("Nothing installed yet\n");
    mods(&["search", "sodium"])
        .assert()
        .success()
        .stdout("sodium\tSodium\t9000 downloads\tcompatible\n");
    mods(&["install", "sodium"])
        .assert()
        .success()
        .stdout("Installed sodium-fabric.jar, fabric-api.jar\n");
    let folder = home.join("servers/survival/server/mods");
    assert_eq!(
        std::fs::read(folder.join("fabric-api.jar")).unwrap(),
        b"fabric-api"
    );
    mods(&["disable", "sodium-fabric.jar"])
        .assert()
        .success()
        .stdout("Disabled sodium-fabric.jar\n");
    mods(&[])
        .assert()
        .success()
        .stdout("fabric-api.jar\tenabled\t10\nsodium-fabric.jar\tdisabled\t6\n");
    assert!(
        !home
            .join("servers/survival/server/plugins/sodium-fabric.jar")
            .exists()
    );
}
