#![cfg(unix)]

use std::path::PathBuf;
use std::process::Command;

mod api;

const NEW_BLOCKY_SHA256: &str = "811a7700e233f9b3c77a0096cd7ed8cea82caba553a40de9790c66f2a2432043";

fn asset() -> String {
    format!("blocky-{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

fn release(checksum: &str) -> String {
    let asset = asset();
    let sums = format!("{checksum}  {asset}\n").into_bytes();
    api::fake_api(move |_| {
        vec![
            (format!("/{asset}"), b"new blocky".to_vec()),
            ("/SHA256SUMS".into(), sums),
        ]
    })
}

fn install(test: &str, api: &str) -> (std::process::Output, PathBuf) {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(test);
    let _ = std::fs::remove_dir_all(&folder);
    let output = Command::new("sh")
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/../../install.sh"))
        .env("BLOCKY_DOWNLOAD", api)
        .env("BLOCKY_INSTALL_DIR", &folder)
        .output()
        .unwrap();
    (output, folder.join("blocky"))
}

#[test]
fn installer_downloads_checks_and_installs_blocky() {
    let (output, installed) = install("install-script", &release(NEW_BLOCKY_SHA256));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{stdout}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(stdout.contains(&format!("Downloading {}", asset())));
    assert!(stdout.contains(&format!("Installed Blocky to {}", installed.display())));
    assert!(stdout.contains("Start the web panel with: blocky web"));
    assert_eq!(std::fs::read(&installed).unwrap(), b"new blocky");
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(
        std::fs::metadata(&installed).unwrap().permissions().mode() & 0o777,
        0o755
    );
}

#[test]
fn installer_refuses_a_download_with_the_wrong_checksum() {
    let (output, installed) = install("install-script-tampered", &release(&"0".repeat(64)));
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("the download does not match its SHA-256 checksum; nothing was installed")
    );
    assert!(!installed.exists());
}
