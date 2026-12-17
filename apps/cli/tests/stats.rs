use std::path::PathBuf;

use assert_cmd::Command;
use predicates::Predicate;
use predicates::str::is_match;

mod common;
use common::Running;

fn home(test: &str, port: u16) -> PathBuf {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("stats-{test}"));
    let _ = std::fs::remove_dir_all(&home);
    let directory = home.join("servers").join("survival");
    std::fs::create_dir_all(directory.join("server")).unwrap();
    std::fs::write(
        directory.join("server/server.properties"),
        format!("server-port={port}\nmax-players=8\n"),
    )
    .unwrap();
    let metadata = format!(
        r#"{{"id":"survival","name":"survival","version":"1.21.4","server_type":"paper","runtime":"local","status":"stopped","memory_mb":2048,"port":25565,"directory":{directory:?}}}"#
    );
    std::fs::write(directory.join("metadata.json"), metadata).unwrap();
    home
}

fn blocky(home: &PathBuf, args: &[&str]) -> Command {
    let mut command = Command::cargo_bin("blocky").unwrap();
    command.arg("--home").arg(home).args(args);
    command
}

#[cfg(unix)]
#[test]
fn lists_players_online_from_the_server_ping() {
    let home = home("players", 25_711);
    blocky(&home, &["players", "survival"])
        .assert()
        .failure()
        .stderr("error: survival is not answering on port 25711\n");
    let mut running = Running::start(&home, "survival");
    blocky(&home, &["players", "survival"])
        .assert()
        .success()
        .stdout("0 of 8 players online\n");
    running.send("join Alex");
    running.wait_for("Alex joined the game");
    running.send("join Steve");
    running.wait_for("Steve joined the game");
    blocky(&home, &["players", "survival"])
        .assert()
        .success()
        .stdout("2 of 8 players online\nAlex\nSteve\n");
    running.send("leave Alex");
    running.wait_for("Alex left the game");
    blocky(&home, &["players", "survival"])
        .assert()
        .success()
        .stdout("1 of 8 players online\nSteve\n");
    running.stop();
}

#[cfg(unix)]
#[test]
fn records_a_sample_while_the_server_runs() {
    let home = home("samples", 25_712);
    blocky(&home, &["stats", "survival"])
        .assert()
        .success()
        .stdout(is_match(r"^No samples yet; they are taken every minute while the server runs\nFree memory: \d+ of [1-9]\d* MB\nFree disk: \d+ of [1-9]\d* MB\n$").unwrap());
    let running = Running::start(&home, "survival");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let output = loop {
        let output = blocky(&home, &["stats", "survival", "--hours", "1"])
            .output()
            .unwrap();
        let text = String::from_utf8(output.stdout).unwrap();
        if text.starts_with("Sampled") || std::time::Instant::now() > deadline {
            break text;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    };
    running.stop();
    let pattern = is_match(
        r"^Sampled \d+s ago\nCPU: \d+\.\d%\nMemory: \d+ MB\nPlayers: (\d+|not answering)\nFree memory: \d+ of \d+ MB\nFree disk: \d+ of \d+ MB\ntime\tcpu\tmemory_mb\tplayers\n\d+\t\d+\.\d\t\d+\t(\d+|-)\n$",
    )
    .unwrap();
    assert!(pattern.eval(output.as_str()), "{output}");
    blocky(&home, &["stats", "missing"])
        .assert()
        .failure()
        .stderr("error: server missing not found\n");
}
