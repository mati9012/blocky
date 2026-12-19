use std::path::PathBuf;

use assert_cmd::Command;
use blocky_core::update::{CURRENT, asset_name};

mod api;

const NEW_BLOCKY_SHA256: &str =
    "sha256:811a7700e233f9b3c77a0096cd7ed8cea82caba553a40de9790c66f2a2432043";

fn release(tag: &str) -> String {
    release_with(tag, NEW_BLOCKY_SHA256)
}

fn release_with(tag: &str, digest: &str) -> String {
    api::fake_api(|base| {
        vec![
            (
                "/repos/mati9012/blocky/releases/latest".into(),
                format!(
                    r#"{{"tag_name":"{tag}","html_url":"https://github.com/mati9012/blocky/releases/tag/{tag}","assets":[{{"name":"{}","browser_download_url":"{base}/download/blocky","digest":"{digest}"}},{{"name":"blocky-plan9-mips","browser_download_url":"{base}/download/other","digest":null}}]}}"#,
                    asset_name("blocky")
                )
                .into_bytes(),
            ),
            ("/download/blocky".into(), b"new blocky".to_vec()),
        ]
    })
}

fn copy_of_blocky(test: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(test);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let copy = folder.join(format!("blocky{}", std::env::consts::EXE_SUFFIX));
    std::fs::hard_link(assert_cmd::cargo::cargo_bin("blocky"), &copy).unwrap();
    copy
}

fn update(blocky: &PathBuf, api: &str, args: &[&str]) -> Command {
    let mut command = Command::new(blocky);
    command
        .arg("--home")
        .arg(blocky.with_file_name("home"))
        .arg("update")
        .args(args)
        .args(["--api", api]);
    command
}

#[test]
fn says_when_blocky_is_up_to_date() {
    let blocky = copy_of_blocky("update-current");
    update(&blocky, &release(&format!("v{CURRENT}")), &[])
        .assert()
        .success()
        .stdout(format!("Blocky {CURRENT} is up to date\n"));
}

#[test]
fn checks_then_replaces_itself_with_the_newest_release() {
    let blocky = copy_of_blocky("update-newer");
    let api = release("v99.0.0");
    update(&blocky, &api, &["--check"])
        .assert()
        .success()
        .stdout(format!(
            "Blocky 99.0.0 is available (you have {CURRENT}): https://github.com/mati9012/blocky/releases/tag/v99.0.0\n"
        ));
    update(&blocky, &api, &[])
        .assert()
        .success()
        .stdout(format!("Updated Blocky from {CURRENT} to 99.0.0\n"));
    assert_eq!(std::fs::read(&blocky).unwrap(), b"new blocky");
    assert!(!blocky.with_extension("new").exists());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&blocky).unwrap().permissions().mode() & 0o777,
            0o755
        );
        assert!(!blocky.with_extension("old").exists());
    }
}

#[test]
fn refuses_a_release_without_a_download_for_this_computer() {
    let blocky = copy_of_blocky("update-missing");
    let api = api::fake_api(|_| {
        vec![(
            "/repos/mati9012/blocky/releases/latest".into(),
            br#"{"tag_name":"v99.0.0","html_url":"https://example.com","assets":[]}"#.to_vec(),
        )]
    });
    update(&blocky, &api, &[])
        .assert()
        .failure()
        .stderr(format!(
            "error: release v99.0.0 has no download for this computer ({})\n",
            asset_name("blocky")
        ));
    assert!(std::fs::read(&blocky).unwrap().len() > 1000);
}

#[test]
fn refuses_a_download_that_does_not_match_its_checksum() {
    let blocky = copy_of_blocky("update-tampered");
    let before = std::fs::read(&blocky).unwrap();
    update(
        &blocky,
        &release_with("v99.0.0", &format!("sha256:{}", "0".repeat(64))),
        &[],
    )
    .assert()
    .failure()
    .stderr(predicates::str::contains(format!(
        "the download of {} does not match the SHA-256 checksum of release v99.0.0",
        asset_name("blocky")
    )));
    assert_eq!(std::fs::read(&blocky).unwrap(), before);
}
