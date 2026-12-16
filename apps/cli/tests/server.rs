use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::thread;

use assert_cmd::Command;
use predicates::str::contains;

mod common;
use common::Running;

const PAPER_JAR: &[u8] = b"paper-jar";
const VANILLA_JAR: &[u8] = b"vanilla-jar";

fn fake_api(routes: impl FnOnce(&str) -> Vec<(String, Vec<u8>)>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let routes = routes(&base);
    thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(&stream);
            let mut request = String::new();
            reader.read_line(&mut request).unwrap();
            let path = request
                .split_whitespace()
                .nth(1)
                .unwrap_or_default()
                .to_string();
            let mut header = String::new();
            while reader.read_line(&mut header).unwrap() > 2 {
                header.clear();
            }
            let (status, body) = routes
                .iter()
                .find(|(route, _)| *route == path)
                .map_or(("404 Not Found", &[][..]), |(_, body)| {
                    ("200 OK", &body[..])
                });
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(head.as_bytes()).unwrap();
            stream.write_all(body).unwrap();
        }
    });
    base
}

fn api() -> String {
    fake_api(|base| {
        vec![
            (
                "/v3/projects/paper/versions/1.21.4/builds/latest".into(),
                format!(r#"{{"id":232,"downloads":{{"server:default":{{"url":"{base}/paper.jar"}}}}}}"#).into_bytes(),
            ),
            ("/paper.jar".into(), PAPER_JAR.to_vec()),
            (
                "/mc/game/version_manifest_v2.json".into(),
                format!(r#"{{"versions":[{{"id":"26.1-pre1","type":"snapshot","url":"{base}/none.json"}},{{"id":"1.21.4","type":"release","url":"{base}/1.21.4.json"}},{{"id":"a1.0","type":"old_alpha","url":"{base}/a1.0.json"}}]}}"#)
                    .into_bytes(),
            ),
            (
                "/1.21.4.json".into(),
                format!(r#"{{"downloads":{{"server":{{"url":"{base}/vanilla.jar"}}}}}}"#).into_bytes(),
            ),
            ("/a1.0.json".into(), br#"{"downloads":{}}"#.to_vec()),
            (
                "/v3/projects/paper".into(),
                br#"{"versions":{"1.9":["1.9.4"],"1.21":["1.21.11","1.21.11-rc1","1.21.4","1.21"],"26.1":["26.1.2","26.1-pre1"]}}"#.to_vec(),
            ),
            ("/vanilla.jar".into(), VANILLA_JAR.to_vec()),
        ]
    })
}

fn home(test: &str) -> PathBuf {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(test);
    let _ = std::fs::remove_dir_all(&home);
    home
}

fn blocky(home: &Path, api: &str) -> Command {
    let mut command = Command::cargo_bin("blocky").unwrap();
    command
        .arg("--home")
        .arg(home)
        .args(["--paper-api", api, "--mojang-api", api]);
    command
}

fn create(home: &Path, api: &str, name: &str, kind: &str, version: &str, memory: &str) -> Command {
    let mut command = blocky(home, api);
    command.args([
        "server",
        "create",
        "--name",
        name,
        "--minecraft",
        version,
        "--type",
        kind,
        "--memory",
        memory,
        "--accept-eula",
    ]);
    command
}

#[test]
fn creates_paper_server_with_downloaded_jar() {
    let home = home("paper");
    let api = api();
    create(&home, &api, "survival", "paper", "1.21.4", "4G")
        .assert()
        .success()
        .stdout(contains("Created survival (Paper 1.21.4, 4096 MB)"));
    let server = home.join("servers/survival");
    assert_eq!(
        std::fs::read(server.join("server/server.jar")).unwrap(),
        PAPER_JAR
    );
    assert!(server.join("backups").is_dir());
    assert!(server.join("logs").is_dir());
    assert!(!server.join("metadata.json").exists());
    assert!(home.join("blocky.db").exists());
    blocky(&home, &api)
        .arg("servers")
        .assert()
        .stdout("survival\tPaper\t1.21.4\tStopped\t4096 MB\n");
    assert_eq!(
        std::fs::read_to_string(server.join("server/eula.txt")).unwrap(),
        "eula=true\n"
    );
    assert_eq!(
        std::fs::read_to_string(server.join("server/server.properties")).unwrap(),
        "gamemode=survival\ndifficulty=normal\npvp=true\nwhite-list=false\nonline-mode=true\nview-distance=10\nsimulation-distance=8\nserver-port=25565\n"
    );
}

#[test]
fn lists_stable_versions_newest_first() {
    let home = home("versions");
    let api = api();
    blocky(&home, &api)
        .args(["versions", "--type", "paper"])
        .assert()
        .success()
        .stdout("26.1.2\n1.21.11\n1.21.4\n1.21\n1.9.4\n");
    blocky(&home, &api)
        .args(["versions", "--type", "vanilla"])
        .assert()
        .success()
        .stdout("1.21.4\n");
}

#[test]
fn create_requires_accepting_the_eula() {
    let home = home("eula");
    let api = api();
    blocky(&home, &api)
        .args([
            "server",
            "create",
            "--name",
            "survival",
            "--minecraft",
            "1.21.4",
        ])
        .args(["--type", "paper", "--memory", "4G"])
        .assert()
        .failure()
        .code(2)
        .stderr(contains("--accept-eula"));
    assert!(!home.join("servers").exists());
}

#[test]
fn creates_vanilla_server_from_mojang_manifest() {
    let home = home("vanilla");
    let api = api();
    create(&home, &api, "classic", "vanilla", "1.21.4", "512M")
        .assert()
        .success()
        .stdout(contains("Created classic (Vanilla 1.21.4, 512 MB)"));
    assert_eq!(
        std::fs::read(home.join("servers/classic/server/server.jar")).unwrap(),
        VANILLA_JAR
    );
}

#[test]
fn lists_created_servers() {
    let home = home("list");
    let api = api();
    blocky(&home, &api)
        .arg("servers")
        .assert()
        .success()
        .stdout(contains("No servers yet"));
    create(&home, &api, "survival", "paper", "1.21.4", "4G")
        .assert()
        .success();
    create(&home, &api, "classic", "vanilla", "1.21.4", "1G")
        .assert()
        .success();
    blocky(&home, &api)
        .arg("servers")
        .assert()
        .success()
        .stdout("classic\tVanilla\t1.21.4\tStopped\t1024 MB\nsurvival\tPaper\t1.21.4\tStopped\t4096 MB\n");
}

#[test]
fn rejects_unknown_versions_without_leaving_files() {
    let home = home("unknown");
    let api = api();
    create(&home, &api, "future", "paper", "9.9.9", "2G")
        .assert()
        .failure()
        .stderr(contains("Paper 9.9.9 is not available"));
    create(&home, &api, "future", "vanilla", "9.9.9", "2G")
        .assert()
        .failure()
        .stderr(contains("Vanilla 9.9.9 is not available"));
    create(&home, &api, "alpha", "vanilla", "a1.0", "2G")
        .assert()
        .failure()
        .stderr(contains("Vanilla a1.0 is not available"));
    assert!(!home.join("servers").exists());
}

#[test]
fn rejects_duplicate_and_unsafe_names() {
    let home = home("names");
    let api = api();
    create(&home, &api, "survival", "paper", "1.21.4", "4G")
        .assert()
        .success();
    create(&home, &api, "survival", "vanilla", "1.21.4", "4G")
        .assert()
        .failure()
        .stderr(contains("server survival already exists"));
    create(&home, &api, "../escape", "paper", "1.21.4", "4G")
        .assert()
        .failure()
        .stderr(contains("server name must use only"));
    assert!(!home.join("escape").exists());
}

#[test]
fn rejects_invalid_memory() {
    let home = home("memory");
    let api = api();
    for memory in ["lots", "0G", "9999999G"] {
        create(&home, &api, "survival", "paper", "1.21.4", memory)
            .assert()
            .failure()
            .code(2)
            .stderr(contains("expected an amount like 4G or 512M"));
    }
}

fn fake_java() -> PathBuf {
    common::fake_java()
}

fn start(home: &Path, api: &str, name: &str) -> Command {
    let mut command = blocky(home, api);
    command.args(["start", name, "--java"]).arg(fake_java());
    command
}

fn status(home: &Path, name: &str) -> String {
    let output = blocky(home, "http://127.0.0.1:9")
        .arg("servers")
        .output()
        .unwrap();
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .find(|columns| columns[0] == name)
        .map(|columns| columns[3].to_lowercase())
        .unwrap()
}

#[test]
fn starts_server_with_attached_console_until_stop() {
    let home = home("start");
    let api = api();
    create(&home, &api, "survival", "paper", "1.21.4", "4G")
        .assert()
        .success();
    start(&home, &api, "survival")
        .write_stdin("say hi\nstop\n")
        .assert()
        .success()
        .stdout(contains("args: -Xmx4096M -jar server.jar nogui"))
        .stdout(contains("eula: eula=true"))
        .stdout(contains("command: say hi"))
        .stdout(contains("Stopping the server"))
        .stdout(contains("Stopped survival"));
    assert_eq!(status(&home, "survival"), "stopped");
}

#[test]
fn marks_crashed_server() {
    let home = home("crash");
    let api = api();
    create(&home, &api, "survival", "paper", "1.21.4", "4G")
        .assert()
        .success();
    start(&home, &api, "survival")
        .write_stdin("crash\n")
        .assert()
        .failure()
        .stderr(contains("server survival crashed"));
    assert_eq!(status(&home, "survival"), "crashed");
    blocky(&home, &api)
        .arg("servers")
        .assert()
        .stdout(contains("survival\tPaper\t1.21.4\tCrashed"));
}

#[test]
fn refuses_too_old_java() {
    let home = home("old-java");
    let api = api();
    create(&home, &api, "survival", "paper", "1.21.4", "4G")
        .assert()
        .success();
    start(&home, &api, "survival")
        .env("FAKE_JAVA_VERSION", "1.8.0_381")
        .assert()
        .failure()
        .stderr(contains("Minecraft 1.21.4 needs Java 21, found Java 8"));
    assert_eq!(status(&home, "survival"), "stopped");
}

#[test]
fn reports_missing_server_and_java() {
    let home = home("missing");
    let api = api();
    start(&home, &api, "nope")
        .assert()
        .failure()
        .stderr(contains("server nope not found"));
    create(&home, &api, "survival", "paper", "1.21.4", "4G")
        .assert()
        .success();
    blocky(&home, &api)
        .args(["start", "survival", "--java", "/no/such/java"])
        .assert()
        .failure()
        .stderr(contains("Java not found at /no/such/java"));
}

fn properties(home: &Path, api: &str, args: &[&str]) -> Command {
    let mut command = blocky(home, api);
    command.arg("properties").args(args);
    command
}

#[test]
fn shows_and_changes_server_properties() {
    let home = home("properties");
    let api = api();
    create(&home, &api, "survival", "paper", "1.21.4", "4G")
        .assert()
        .success();
    let file = home.join("servers/survival/server/server.properties");
    let original = std::fs::read_to_string(&file).unwrap();
    std::fs::write(
        &file,
        format!("#Minecraft server properties\n{original}motd=Hello\n"),
    )
    .unwrap();
    properties(&home, &api, &["survival"])
        .assert()
        .success()
        .stdout(contains("gamemode=survival\n"))
        .stdout(contains("motd=Hello\n"));
    properties(
        &home,
        &api,
        &[
            "survival",
            "set",
            "pvp",
            "false",
            "motd",
            "A cozy place",
            "max-players",
            "30",
        ],
    )
    .assert()
    .success()
    .stdout("Saved 3 properties for survival\n");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.starts_with("#Minecraft server properties\ngamemode=survival\n"));
    assert!(text.contains("\npvp=false\n"));
    assert!(text.contains("\nmotd=A cozy place\n"));
    assert!(text.ends_with("max-players=30\n"));
}

#[test]
fn rejects_invalid_properties_without_changing_the_file() {
    let home = home("bad-properties");
    let api = api();
    create(&home, &api, "survival", "paper", "1.21.4", "4G")
        .assert()
        .success();
    let file = home.join("servers/survival/server/server.properties");
    let before = std::fs::read_to_string(&file).unwrap();
    for (pairs, message) in [
        (
            &["pvp", "maybe"][..],
            "pvp=maybe is invalid: expected true or false",
        ),
        (
            &["gamemode", "god"][..],
            "expected survival, creative, adventure or spectator",
        ),
        (
            &["view-distance", "64"][..],
            "expected a number from 3 to 32",
        ),
        (
            &["server-port", "0"][..],
            "expected a number from 1 to 65535",
        ),
        (&["Bad Key", "1"][..], "expected a key of lowercase letters"),
        (
            &["pvp", "true", "motd"][..],
            "expected a value after the key",
        ),
    ] {
        let mut args = vec!["survival", "set"];
        args.extend_from_slice(pairs);
        properties(&home, &api, &args)
            .assert()
            .failure()
            .stderr(contains(message));
    }
    assert_eq!(std::fs::read_to_string(&file).unwrap(), before);
    properties(&home, &api, &["nope"])
        .assert()
        .failure()
        .stderr(contains("server nope not found"));
}

#[test]
fn reminds_to_restart_a_running_server() {
    let home = home("restart-notice");
    let api = api();
    create(&home, &api, "survival", "paper", "1.21.4", "4G")
        .assert()
        .success();
    let running = Running::start(&home, "survival");
    properties(&home, &api, &["survival", "set", "pvp", "false"])
        .assert()
        .success()
        .stdout(contains("Restart survival to apply the changes"));
    running.stop();
}

#[test]
fn refuses_to_start_a_server_running_elsewhere() {
    let home = home("busy");
    let api = api();
    create(&home, &api, "survival", "paper", "1.21.4", "4G")
        .assert()
        .success();
    let running = Running::start(&home, "survival");
    assert_eq!(status(&home, "survival"), "running");
    start(&home, &api, "survival")
        .assert()
        .failure()
        .stderr(contains(format!(
            "server survival is already running in blocky (pid {})",
            running.child.id()
        )));
    running.stop();
    assert_eq!(status(&home, "survival"), "stopped");
    start(&home, &api, "survival")
        .write_stdin("stop\n")
        .assert()
        .success();
}

#[test]
fn takes_over_a_server_whose_owner_died() {
    let home = home("stale");
    let api = api();
    create(&home, &api, "survival", "paper", "1.21.4", "4G")
        .assert()
        .success();
    let mut running = Running::start(&home, "survival");
    running.child.kill().unwrap();
    running.child.wait().unwrap();
    let db = rusqlite::Connection::open(home.join("blocky.db")).unwrap();
    db.execute("UPDATE servers SET heartbeat = heartbeat - 60", [])
        .unwrap();
    assert_eq!(status(&home, "survival"), "stopped");
    start(&home, &api, "survival")
        .write_stdin("stop\n")
        .assert()
        .success()
        .stdout(contains("Stopped survival"));
}

#[test]
fn imports_old_metadata_files_into_the_database() {
    let home = home("import");
    let directory = home.join("servers/legacy");
    std::fs::create_dir_all(directory.join("server")).unwrap();
    std::fs::write(
        directory.join("metadata.json"),
        format!(
            r#"{{"id":"legacy","name":"legacy","version":"1.20.1","server_type":"vanilla","runtime":"local","status":"running","memory_mb":1024,"port":25565,"directory":{directory:?}}}"#
        ),
    )
    .unwrap();
    blocky(&home, "http://127.0.0.1:9")
        .arg("servers")
        .assert()
        .success()
        .stdout("legacy\tVanilla\t1.20.1\tStopped\t1024 MB\n");
    assert!(!directory.join("metadata.json").exists());
}

#[test]
fn restart_typed_in_console_restarts_server() {
    let home = home("restart");
    let api = api();
    create(&home, &api, "survival", "paper", "1.21.4", "4G")
        .assert()
        .success();
    let mut child = std::process::Command::new(assert_cmd::cargo::cargo_bin("blocky"))
        .arg("--home")
        .arg(&home)
        .args(["--paper-api", &api, "--mojang-api", &api])
        .args(["start", "survival", "--java"])
        .arg(fake_java())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut wait_for = |text: &str| {
        let mut seen = Vec::new();
        for line in output.by_ref() {
            let line = line.unwrap();
            seen.push(line.clone());
            if line.contains(text) {
                return seen;
            }
        }
        panic!("{text} never printed, got {seen:?}");
    };
    wait_for("Done (");
    writeln!(stdin, "restart").unwrap();
    let restarting = wait_for("Restarting survival");
    assert!(restarting.iter().any(|line| line == "Stopping the server"));
    assert!(
        !restarting
            .iter()
            .any(|line| line.contains("command: restart"))
    );
    wait_for("Done (");
    writeln!(stdin, "stop").unwrap();
    wait_for("Stopped survival");
    assert!(child.wait().unwrap().success());
    assert_eq!(status(&home, "survival"), "stopped");
}

fn gzip(text: &str) -> Vec<u8> {
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(text.as_bytes()).unwrap();
    encoder.finish().unwrap()
}

#[test]
fn lists_and_prints_minecraft_logs() {
    let home = home("logs");
    let api = api();
    for name in ["survival", "creative"] {
        create(&home, &api, name, "paper", "1.21.4", "4G")
            .assert()
            .success();
    }
    let logs = home.join("servers/survival/server/logs");
    std::fs::create_dir_all(&logs).unwrap();
    std::fs::write(logs.join("latest.log"), "[12:00:00] Done (1.2s)!\n").unwrap();
    std::fs::write(logs.join("2026-12-14-1.log.gz"), gzip("old day\n")).unwrap();
    std::fs::write(logs.join("2026-12-15-2.log.gz"), gzip("second run\n")).unwrap();
    std::fs::write(logs.join("2026-12-15-10.log.gz"), gzip("tenth run\n")).unwrap();
    std::fs::write(logs.join("notes.txt"), "not a log").unwrap();
    let logs = |args: &[&str]| {
        let mut command = blocky(&home, &api);
        command.arg("logs").args(args);
        command
    };
    logs(&["survival", "--list"])
        .assert()
        .success()
        .stdout("latest.log\n2026-12-15-10.log.gz\n2026-12-15-2.log.gz\n2026-12-14-1.log.gz\n");
    logs(&["survival"])
        .assert()
        .success()
        .stdout("[12:00:00] Done (1.2s)!\n");
    logs(&["survival", "2026-12-15-2.log.gz"])
        .assert()
        .success()
        .stdout("second run\n");
    logs(&["survival", "../../metadata.json"])
        .assert()
        .failure()
        .stderr(contains(
            "server survival has no log file ../../metadata.json",
        ));
    logs(&["creative", "--list"]).assert().success().stdout("");
    logs(&["creative"])
        .assert()
        .failure()
        .stderr(contains("server creative has no log file latest.log"));
    logs(&["nope"])
        .assert()
        .failure()
        .stderr(contains("server nope not found"));
}
