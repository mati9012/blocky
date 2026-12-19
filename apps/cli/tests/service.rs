use std::path::PathBuf;

use assert_cmd::Command;
use predicates::str::contains;

fn blocky(home: &PathBuf) -> Command {
    let mut command = Command::cargo_bin("blocky").unwrap();
    command.arg("--home").arg(home);
    command
}

#[cfg(target_os = "linux")]
#[test]
fn installs_checks_and_removes_the_panel_service() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("service");
    let _ = std::fs::remove_dir_all(&root);
    let bin = root.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let fake = assert_cmd::cargo::cargo_bin("blocky")
        .parent()
        .unwrap()
        .join("examples/fake_system");
    for program in ["sudo", "systemctl"] {
        std::fs::copy(&fake, bin.join(program)).unwrap();
    }
    let log = root.join("log");
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let home = root.join("home");
    let run = |args: &[&str]| {
        let mut command = blocky(&home);
        command
            .env("PATH", &path)
            .env("FAKE_SYSTEM_LOG", &log)
            .env("USER", "steve")
            .args(args);
        command
    };

    run(&[
        "service",
        "install",
        "--host",
        "127.0.0.1",
        "--behind-proxy",
        "--port",
        "8123",
        "--java",
        "/opt/java/bin/java",
        "--cert",
        "/etc/blocky/cert.pem",
        "--key",
        "/etc/blocky/key.pem",
    ])
    .assert()
    .success()
    .stdout(contains(
        "Installed blocky.service; the panel runs on port 8123 and starts at boot",
    ));
    let installed = std::fs::read_to_string(&log).unwrap();
    for expected in [
        "sudo tee /etc/systemd/system/blocky.service\n",
        "User=steve\n",
        &format!(
            "ExecStart=\"{}\" --home \"{}\" web --host 127.0.0.1 --port 8123 --java \"/opt/java/bin/java\" --cert \"/etc/blocky/cert.pem\" --key \"/etc/blocky/key.pem\" --behind-proxy\n",
            assert_cmd::cargo::cargo_bin("blocky").display(),
            home.display()
        ),
        "NoNewPrivileges=true\n",
        "WantedBy=multi-user.target\n",
        "sudo systemctl daemon-reload\nsudo systemctl enable --now blocky.service\n",
    ] {
        assert!(
            installed.contains(expected),
            "{expected} missing in {installed}"
        );
    }

    run(&["service", "status"])
        .assert()
        .success()
        .stdout(contains("systemctl status blocky.service --no-pager"));

    std::fs::remove_file(&log).unwrap();
    run(&["service", "uninstall"])
        .assert()
        .success()
        .stdout(contains("Removed blocky.service"));
    assert_eq!(
        std::fs::read_to_string(&log).unwrap(),
        "sudo systemctl disable --now blocky.service\nsudo rm -f /etc/systemd/system/blocky.service\nsudo systemctl daemon-reload\n"
    );
}

#[cfg(not(target_os = "linux"))]
#[test]
fn refuses_the_panel_service_outside_linux() {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("service");
    for action in ["install", "status", "uninstall"] {
        blocky(&home)
            .args(["service", action])
            .assert()
            .failure()
            .stderr(contains(
                "error: the system service needs Linux with systemd",
            ));
    }
}

#[cfg(target_os = "linux")]
#[test]
fn refuses_to_install_the_service_as_root() {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("service-root");
    blocky(&home)
        .env("USER", "root")
        .args(["service", "install"])
        .assert()
        .failure()
        .stderr(contains(
            "refusing to run the panel and Minecraft servers as root",
        ));
}
