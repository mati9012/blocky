use std::path::{Path, PathBuf};

use blocky_core::activity::{Kind, record};
use blocky_core::servers::Sources;
use blocky_desktop::{Blocky, Look};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, WindowHandle, base::Root, px, size};

fn home(test: &str) -> PathBuf {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("desktop-activity-{test}"));
    let _ = std::fs::remove_dir_all(&home);
    for name in ["survival", "creative"] {
        let directory = home.join("servers").join(name);
        std::fs::create_dir_all(directory.join("server")).unwrap();
        let metadata = format!(
            r#"{{"id":"{name}","name":"{name}","version":"1.21.4","server_type":"paper","runtime":"local","status":"stopped","memory_mb":2048,"port":25565,"directory":{directory:?}}}"#
        );
        std::fs::write(directory.join("metadata.json"), metadata).unwrap();
    }
    home
}

fn open(cx: &mut TestAppContext, home: &Path, look: Look) -> WindowHandle<Root> {
    cx.update(blocky_desktop::init);
    let offline = Sources {
        paper: "http://127.0.0.1:9".into(),
        mojang: "http://127.0.0.1:9".into(),
    };
    cx.open_window(size(px(1440.), px(960.)), |window, cx| {
        let blocky = cx.new(|cx| {
            let mut blocky = Blocky::new(home, offline, window, cx);
            blocky.look = look;
            blocky
        });
        Root::new(blocky, window, cx)
    })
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
fn lists_activity_and_counts_unread_crashes(cx: &mut TestAppContext) {
    let home = home("feed");
    record(&home, "creative", Kind::Settings, "Saved settings: motd");
    record(&home, "survival", Kind::Started, "Started");
    record(&home, "survival", Kind::Crashed, "Crashed with exit code 3");
    let window = open(cx, &home, Look::Nest);
    assert_eq!(label(cx, window, "bell-count"), "1");
    assert!(!shown(cx, window, "bell-menu"));
    click(cx, window, "bell");
    assert_eq!(
        label(cx, window, "notification-0"),
        "survival Crashed with exit code 3"
    );
    assert!(!shown(cx, window, "notification-1"));
    assert!(!shown(cx, window, "bell-count"));
    click(cx, window, "bell-all");
    assert!(!shown(cx, window, "bell-menu"));
    assert!(shown(cx, window, "activity-page"));
    assert_eq!(
        label(cx, window, "event-0"),
        "survival Crashed with exit code 3"
    );
    assert_eq!(label(cx, window, "event-1"), "survival Started");
    assert_eq!(
        label(cx, window, "event-2"),
        "creative Saved settings: motd"
    );
    click(cx, window, "activity-filter-0");
    assert_eq!(
        label(cx, window, "event-0"),
        "creative Saved settings: motd"
    );
    assert!(!shown(cx, window, "event-1"));
    click(cx, window, "activity-filter-all");
    assert!(shown(cx, window, "event-2"));
}

#[gpui_kit::test]
fn remembers_read_notifications_and_shows_the_bell_in_bento(cx: &mut TestAppContext) {
    let home = home("seen");
    record(&home, "survival", Kind::Crashed, "Crashed with exit code 3");
    let window = open(cx, &home, Look::Bento);
    assert!(shown(cx, window, "nav-activity"));
    assert_eq!(label(cx, window, "bell-count"), "1");
    click(cx, window, "bell");
    assert!(!shown(cx, window, "bell-count"));
    let again = open(cx, &home, Look::Nest);
    assert!(!shown(cx, again, "bell-count"));
    record(&home, "survival", Kind::Failed, "Backup failed: disk full");
    click(cx, again, "nav-activity");
    cx.update_window(again.into(), |_, window, cx| {
        window.render_frame(cx);
    })
    .unwrap();
    click(cx, again, "bell");
    click(cx, again, "bell");
    assert!(!shown(cx, again, "bell-count"));
    assert_eq!(
        label(cx, again, "event-0"),
        "survival Backup failed: disk full"
    );
}
