use std::time::Duration;

use assert_cmd::Command;

#[test]
fn desktop_app_opens_a_window_and_quits() {
    Command::cargo_bin("blocky-desktop")
        .unwrap()
        .arg("--smoke-test")
        .timeout(Duration::from_secs(60))
        .assert()
        .success();
}
