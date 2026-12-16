use std::io::Write;
use std::path::{Path, PathBuf};

use blocky_core::servers::Sources;
use blocky_desktop::{Blocky, Look};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, WindowHandle, base::Root, px, size};

fn home(test: &str) -> PathBuf {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("activity-{test}"));
    let _ = std::fs::remove_dir_all(&home);
    for name in ["creative", "survival"] {
        let directory = home.join("servers").join(name);
        std::fs::create_dir_all(directory.join("server")).unwrap();
        let metadata = format!(
            r#"{{"id":"{name}","name":"{name}","version":"1.21.4","server_type":"paper","runtime":"local","status":"stopped","memory_mb":2048,"port":25565,"directory":{directory:?}}}"#
        );
        std::fs::write(directory.join("metadata.json"), metadata).unwrap();
    }
    let logs = home.join("servers/survival/server/logs");
    std::fs::create_dir_all(&logs).unwrap();
    std::fs::write(
        logs.join("latest.log"),
        "[12:00:00] Starting\n[12:00:01] Done (1.0s)!\n",
    )
    .unwrap();
    let mut archive = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    archive.write_all(b"[09:00:00] Yesterday\n").unwrap();
    std::fs::write(logs.join("2026-12-15-1.log.gz"), archive.finish().unwrap()).unwrap();
    home
}

fn open(cx: &mut TestAppContext, home: &Path) -> WindowHandle<Root> {
    cx.update(blocky_desktop::init);
    let offline = Sources {
        paper: "http://127.0.0.1:9".into(),
        mojang: "http://127.0.0.1:9".into(),
    };
    cx.open_window(size(px(1440.), px(960.)), |window, cx| {
        let blocky = cx.new(|cx| {
            let mut blocky = Blocky::new(home, offline, window, cx);
            blocky.look = Look::Nest;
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
}

fn label(cx: &mut TestAppContext, window: WindowHandle<Root>, id: &'static str) -> String {
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.find(id).label().unwrap_or_default().to_string()
    })
    .unwrap()
}

#[gpui_kit::test]
fn activity_shows_selected_server_logs_newest_first(cx: &mut TestAppContext) {
    let home = home("logs");
    let window = open(cx, &home);
    click(cx, window, "nest-server-1");
    click(cx, window, "nav-activity");
    assert_eq!(label(cx, window, "log-file-0"), "latest.log");
    assert_eq!(label(cx, window, "log-file-1"), "2026-12-15-1.log.gz");
    assert_eq!(label(cx, window, "log-line-0"), "[12:00:00] Starting");
    assert_eq!(label(cx, window, "log-line-1"), "[12:00:01] Done (1.0s)!");
    click(cx, window, "log-file-1");
    assert_eq!(label(cx, window, "log-line-0"), "[09:00:00] Yesterday");
}

#[gpui_kit::test]
fn activity_explains_missing_logs(cx: &mut TestAppContext) {
    let home = home("empty");
    let window = open(cx, &home);
    click(cx, window, "nest-server-0");
    click(cx, window, "nav-activity");
    assert_eq!(
        label(cx, window, "log-empty"),
        "No logs yet. Start the server to create latest.log"
    );
}
