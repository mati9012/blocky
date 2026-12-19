use std::path::{Path, PathBuf};

use assert_cmd::Command;
use predicates::str::contains;

mod api;
mod common;
use common::Running;

const FORGE_LIBRARY: &str = "libraries/net/minecraftforge/forge/1.21.4-54.1.0";
const NEOFORGE_LIBRARY: &str = "libraries/net/neoforged/neoforge/21.4.150";

fn api() -> String {
    api::fake_api(|base| {
        vec![
            (
                "/v2/purpur".into(),
                br#"{"versions":["1.20.4","1.21.4","1.21.11"]}"#.to_vec(),
            ),
            ("/v2/purpur/1.21.4/latest/download".into(), b"purpur-jar".to_vec()),
            (
                "/v2/versions/game".into(),
                br#"[{"version":"1.21.5-rc1","stable":false},{"version":"1.21.4","stable":true}]"#.to_vec(),
            ),
            (
                "/v2/versions/loader".into(),
                br#"[{"version":"0.17.0-beta","stable":false},{"version":"0.16.10","stable":true}]"#.to_vec(),
            ),
            (
                "/v2/versions/installer".into(),
                br#"[{"version":"1.0.1","stable":true}]"#.to_vec(),
            ),
            (
                "/v2/versions/loader/1.21.4/0.16.10/1.0.1/server/jar".into(),
                b"fabric-jar".to_vec(),
            ),
            (
                "/net/minecraftforge/forge/promotions_slim.json".into(),
                br#"{"promos":{"1.16.5-latest":"36.2.39","1.21.4-latest":"54.1.3","1.21.4-recommended":"54.1.0","26.1.2-latest":"64.1.8"}}"#.to_vec(),
            ),
            (
                "/net/minecraftforge/forge/1.21.4-54.1.0/forge-1.21.4-54.1.0-installer.jar".into(),
                FORGE_LIBRARY.as_bytes().to_vec(),
            ),
            (
                "/api/maven/versions/releases/net/neoforged/neoforge".into(),
                br#"{"versions":["20.4.237","21.4.149","21.4.150","21.4.151-beta","26.3.0.119"]}"#.to_vec(),
            ),
            (
                "/releases/net/neoforged/neoforge/21.4.150/neoforge-21.4.150-installer.jar".into(),
                NEOFORGE_LIBRARY.as_bytes().to_vec(),
            ),
            (
                "/releases/net/neoforged/neoforge/20.4.237/neoforge-20.4.237-installer.jar".into(),
                Vec::new(),
            ),
        ]
        .into_iter()
        .map(|(path, body): (String, Vec<u8>)| (path.replace("{base}", base), body))
        .collect()
    })
}

fn home() -> PathBuf {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("loaders");
    let _ = std::fs::remove_dir_all(&home);
    home
}

fn blocky(home: &Path, api: &str) -> Command {
    let mut command = Command::cargo_bin("blocky").unwrap();
    command.arg("--home").arg(home).args(["--api", api]);
    command
}

fn create(home: &Path, api: &str, name: &str, kind: &str, version: &str) -> Command {
    let mut command = blocky(home, api);
    command
        .args(["server", "create", "--name", name, "--minecraft", version])
        .args(["--type", kind, "--memory", "2G", "--accept-eula", "--java"])
        .arg(common::fake_java());
    command
}

#[test]
fn lists_versions_for_every_loader() {
    let home = home();
    let api = api();
    for (kind, versions) in [
        ("purpur", "1.21.11\n1.21.4\n1.20.4\n"),
        ("fabric", "1.21.4\n"),
        ("forge", "26.1.2\n1.21.4\n"),
        ("neoforge", "26.3\n1.21.4\n1.20.4\n"),
    ] {
        blocky(&home, &api)
            .args(["versions", "--type", kind])
            .assert()
            .success()
            .stdout(versions);
    }
}

#[test]
fn creates_and_starts_servers_of_every_loader() {
    let home = home();
    let api = api();
    let server = |name: &str| home.join("servers").join(name).join("server");
    create(&home, &api, "purpur", "purpur", "1.21.4")
        .assert()
        .success()
        .stdout(contains("Created purpur (Purpur 1.21.4, 2048 MB)"));
    assert_eq!(
        std::fs::read(server("purpur").join("server.jar")).unwrap(),
        b"purpur-jar"
    );
    create(&home, &api, "fabric", "fabric", "1.21.4")
        .assert()
        .success();
    assert_eq!(
        std::fs::read(server("fabric").join("server.jar")).unwrap(),
        b"fabric-jar"
    );
    create(&home, &api, "forge", "forge", "1.21.4")
        .assert()
        .success()
        .stdout(contains("Created forge (Forge 1.21.4, 2048 MB)"));
    assert!(
        server("forge")
            .join(FORGE_LIBRARY)
            .join("unix_args.txt")
            .is_file()
    );
    assert!(!server("forge").join("installer.jar").exists());
    assert!(!server("forge").join("server.jar").exists());
    create(&home, &api, "neoforge", "neoforge", "1.21.4")
        .assert()
        .success();
    assert!(
        server("neoforge")
            .join(NEOFORGE_LIBRARY)
            .join("win_args.txt")
            .is_file()
    );

    create(&home, &api, "broken", "neoforge", "1.20.4")
        .assert()
        .failure()
        .stderr("error: installing the mod loader for Minecraft 1.20.4 failed\n");
    assert!(!home.join("servers/broken").exists());
    create(&home, &api, "ancient", "forge", "1.16.5")
        .assert()
        .failure()
        .stderr("error: Forge 1.16.5 is not available\n");

    let args = if cfg!(windows) {
        "win_args.txt"
    } else {
        "unix_args.txt"
    };
    let file = Path::new("libraries/net/minecraftforge/forge")
        .join("1.21.4-54.1.0")
        .join(args);
    let running = Running::start(&home, "forge");
    let expected = format!("args: -Xmx2048M @{} nogui", file.display());
    assert!(
        running.started.contains(&expected),
        "{expected} missing in {:?}",
        running.started
    );
    running.stop();
}
