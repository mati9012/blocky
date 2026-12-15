use assert_cmd::Command;
use predicates::str::contains;

fn blocky() -> Command {
    Command::cargo_bin("blocky").unwrap()
}

#[test]
fn prints_version() {
    blocky()
        .arg("--version")
        .assert()
        .success()
        .stdout(contains(concat!("blocky ", env!("CARGO_PKG_VERSION"))));
}

#[test]
fn prints_help() {
    blocky()
        .arg("--help")
        .assert()
        .success()
        .stdout(contains("Minecraft servers, made simple."));
}

#[test]
fn rejects_unknown_argument() {
    blocky().arg("--nope").assert().failure().code(2);
}
