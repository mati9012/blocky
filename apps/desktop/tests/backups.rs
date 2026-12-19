use std::path::{Path, PathBuf};

use blocky_core::servers::Sources;
use blocky_desktop::{Blocky, Look};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, WindowHandle, base::Root, px, size};

fn home(test: &str) -> PathBuf {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("desktop-backups-{test}"));
    let _ = std::fs::remove_dir_all(&home);
    let directory = home.join("servers").join("survival");
    std::fs::create_dir_all(directory.join("server/world")).unwrap();
    std::fs::write(directory.join("server/world/level.dat"), "before").unwrap();
    let metadata = format!(
        r#"{{"id":"survival","name":"survival","version":"1.21.4","server_type":"paper","runtime":"local","status":"stopped","memory_mb":2048,"port":25565,"directory":{directory:?}}}"#
    );
    std::fs::write(directory.join("metadata.json"), metadata).unwrap();
    home
}

fn level(home: &Path) -> String {
    std::fs::read_to_string(home.join("servers/survival/server/world/level.dat")).unwrap()
}

fn open(cx: &mut TestAppContext, home: &Path) -> WindowHandle<Root> {
    cx.update(blocky_desktop::init);
    let offline = Sources {
        paper: "http://127.0.0.1:9".into(),
        mojang: "http://127.0.0.1:9".into(),
    };
    let window = cx.open_window(size(px(1440.), px(960.)), |window, cx| {
        let blocky = cx.new(|cx| {
            let mut blocky = Blocky::new(home, offline, window, cx);
            blocky.look = Look::Nest;
            blocky
        });
        Root::new(blocky, window, cx)
    });
    click(cx, window, "nest-server-0");
    click(cx, window, "nav-backups");
    window
}

fn click(cx: &mut TestAppContext, window: WindowHandle<Root>, id: &'static str) {
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click(id, cx);
    })
    .unwrap();
    cx.run_until_parked();
}

fn label(cx: &mut TestAppContext, window: WindowHandle<Root>, id: &'static str) -> String {
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.find(id).label().unwrap_or_default().to_string()
    })
    .unwrap()
}

fn shown(cx: &mut TestAppContext, window: WindowHandle<Root>, id: &'static str) -> bool {
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.try_find(id).is_some()
    })
    .unwrap()
}

#[gpui_kit::test]
fn creates_restores_and_deletes_backups(cx: &mut TestAppContext) {
    let home = home("cycle");
    let window = open(cx, &home);
    assert!(!shown(cx, window, "backup-0"));
    click(cx, window, "backup-create");
    let first = label(cx, window, "backup-0");
    assert_eq!(
        label(cx, window, "backups-message"),
        format!("Created backup {first}")
    );
    std::fs::write(
        home.join("servers/survival/server/world/level.dat"),
        "after",
    )
    .unwrap();

    click(cx, window, "backup-restore-0");
    cx.simulate_prompt_answer("Cancel");
    cx.run_until_parked();
    assert_eq!(level(&home), "after");
    click(cx, window, "backup-restore-0");
    cx.simulate_prompt_answer("Restore");
    cx.run_until_parked();
    assert_eq!(level(&home), "before");
    let safety = label(cx, window, "backup-0");
    assert_eq!(
        label(cx, window, "backups-message"),
        format!("Restored {first}. The previous state is backup {safety}")
    );
    assert_eq!(label(cx, window, "backup-1"), first);

    click(cx, window, "backup-delete-0");
    cx.simulate_prompt_answer("Delete");
    cx.run_until_parked();
    assert_eq!(
        label(cx, window, "backups-message"),
        format!("Deleted {safety}")
    );
    assert_eq!(label(cx, window, "backup-0"), first);
    assert!(!shown(cx, window, "backup-1"));
}

#[gpui_kit::test]
fn running_server_is_not_backed_up(cx: &mut TestAppContext) {
    let home = home("running");
    let window = open(cx, &home);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    rusqlite::Connection::open(home.join("blocky.db"))
        .unwrap()
        .execute(
            "UPDATE servers SET status = 'running', owner = 'blocky (pid 1)', heartbeat = ?1",
            [now],
        )
        .unwrap();
    click(cx, window, "backup-create");
    assert_eq!(
        label(cx, window, "backups-message"),
        "stop server survival first"
    );
    assert!(!shown(cx, window, "backup-0"));
}

#[gpui_kit::test]
fn sets_automatic_backups(cx: &mut TestAppContext) {
    let home = home("auto");
    let window = open(cx, &home);
    let schedule = |home: &Path| blocky_core::backups::schedule(home, "survival").unwrap();
    assert_eq!(schedule(&home), None);
    assert_eq!(label(cx, window, "auto-keep"), "10");
    click(cx, window, "auto-every-6");
    assert_eq!(
        label(cx, window, "backups-message"),
        "Automatic backups every 6 h, keeping 10"
    );
    click(cx, window, "auto-keep-less");
    assert_eq!(label(cx, window, "auto-keep"), "9");
    let every_six = blocky_core::backups::Schedule {
        every_hours: 6,
        keep: 9,
    };
    assert_eq!(schedule(&home), Some(every_six));
    click(cx, window, "auto-every-off");
    assert_eq!(
        label(cx, window, "backups-message"),
        "Automatic backups off"
    );
    assert_eq!(schedule(&home), None);
    click(cx, window, "auto-keep-more");
    assert_eq!(label(cx, window, "auto-keep"), "10");
    assert_eq!(schedule(&home), None);

    std::fs::create_dir_all(home.join("backups/survival")).unwrap();
    std::fs::write(
        home.join("backups/survival/2020-01-01_00-00-00-auto.zip"),
        "z",
    )
    .unwrap();
    click(cx, window, "nav-overview");
    click(cx, window, "nav-backups");
    assert_eq!(label(cx, window, "backup-auto-0"), "Automatic");
}
