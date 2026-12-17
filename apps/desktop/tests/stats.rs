use std::path::{Path, PathBuf};
use std::time::Duration;

use blocky_core::servers::Sources;
use blocky_desktop::{Blocky, Look};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, Entity, TestAppContext, WindowHandle, base::Root, px, size};

fn home(test: &str, names: &[&str], port: u16) -> PathBuf {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("desktop-stats-{test}"));
    let _ = std::fs::remove_dir_all(&home);
    for name in names {
        let directory = home.join("servers").join(name);
        std::fs::create_dir_all(directory.join("server")).unwrap();
        let metadata = format!(
            r#"{{"id":"{name}","name":"{name}","version":"1.21.4","server_type":"paper","runtime":"local","status":"stopped","memory_mb":2048,"port":25565,"directory":{directory:?}}}"#
        );
        std::fs::write(directory.join("metadata.json"), metadata).unwrap();
        std::fs::write(
            directory.join("server/server.properties"),
            format!("server-port={port}\nmax-players=6\n"),
        )
        .unwrap();
    }
    home
}

fn fake_java() -> PathBuf {
    assert_cmd::cargo::cargo_bin("blocky-desktop")
        .parent()
        .unwrap()
        .join("examples")
        .join(format!("fake_java{}", std::env::consts::EXE_SUFFIX))
}

fn open(cx: &mut TestAppContext, home: &Path) -> (WindowHandle<Root>, Entity<Blocky>) {
    cx.update(blocky_desktop::init);
    let offline = Sources {
        paper: "http://127.0.0.1:9".into(),
        mojang: "http://127.0.0.1:9".into(),
    };
    let mut view = None;
    let window = cx.open_window(size(px(1440.), px(960.)), |window, cx| {
        let blocky = cx.new(|cx| {
            let mut blocky = Blocky::new(home, offline, window, cx);
            blocky.look = Look::Nest;
            blocky.supervisor.java = fake_java();
            blocky
        });
        view = Some(blocky.clone());
        Root::new(blocky, window, cx)
    });
    (window, view.expect("window built the view"))
}

fn click(cx: &mut TestAppContext, window: WindowHandle<Root>, id: &'static str) {
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click(id, cx);
    })
    .unwrap();
}

fn send(cx: &mut TestAppContext, window: WindowHandle<Root>, command: &str) {
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("nav-console", cx);
        window.render_frame(cx);
        window.click("console-input", cx);
        window.input(command, cx);
        window.click("console-send", cx);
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

fn wait_until(cx: &mut TestAppContext, mut done: impl FnMut(&mut TestAppContext) -> bool) {
    for _ in 0..1000 {
        cx.executor().advance_clock(Duration::from_millis(100));
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("condition not reached");
}

fn shown(cx: &mut TestAppContext, window: WindowHandle<Root>, id: &'static str) -> bool {
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.try_find(id).is_some()
    })
    .unwrap()
}

#[gpui_kit::test]
fn shows_live_stats_resources_and_manages_players(cx: &mut TestAppContext) {
    let home = home("players", &["survival"], 25_741);
    std::fs::write(
        home.join("servers/survival/server/whitelist.json"),
        r#"[{"uuid":"00000000-0000-0000-0000-000000000001","name":"Notch"}]"#,
    )
    .unwrap();
    let (window, view) = open(cx, &home);
    assert!(label(cx, window, "free-memory").contains("GB free of"));
    assert!(label(cx, window, "free-disk").contains("GB free of"));
    assert_eq!(label(cx, window, "summary-players-value"), "0");
    click(cx, window, "nest-server-0");
    assert_eq!(label(cx, window, "stat-cpu-value"), "Offline");
    click(cx, window, "nav-players");
    assert_eq!(
        label(cx, window, "players-empty"),
        "Start the server to see who is online"
    );
    assert_eq!(label(cx, window, "whitelisted-0"), "Notch");
    click(cx, window, "whitelisted-0-remove");
    assert_eq!(
        label(cx, window, "players-message"),
        "Start survival to manage players"
    );

    click(cx, window, "nav-overview");
    click(cx, window, "hero-power");
    wait_until(cx, |cx| {
        label(cx, window, "stat-memory-value").ends_with(" MB")
    });
    send(cx, window, "join Alex");
    click(cx, window, "nav-players");
    wait_until(cx, |cx| shown(cx, window, "player-0"));
    assert_eq!(label(cx, window, "player-0"), "Alex");
    assert_eq!(label(cx, window, "players-heading"), "Online 1 / 6");
    click(cx, window, "player-0-kick");
    assert_eq!(label(cx, window, "players-message"), "Sent: kick Alex");
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("whitelist-input", cx);
        window.input("Steve", cx);
        window.click("whitelist-add", cx);
    })
    .unwrap();
    assert_eq!(
        label(cx, window, "players-message"),
        "Sent: whitelist add Steve"
    );
    let logged = |cx: &mut TestAppContext, text: &str| {
        cx.read(|cx| {
            view.read(cx)
                .supervisor
                .log("survival")
                .any(|line| line.contains(text))
        })
    };
    wait_until(cx, |cx| logged(cx, "command: whitelist add Steve"));
    assert!(logged(cx, "command: kick Alex"));

    click(cx, window, "nav-overview");
    assert_eq!(label(cx, window, "stat-players-value"), "1 / 6");
    click(cx, window, "range-24");
    assert_eq!(cx.read(|cx| view.read(cx).metrics.hours), 24);
    wait_until(cx, |cx| {
        !cx.read(|cx| view.read(cx).metrics.history.is_empty())
    });
    click(cx, window, "nav-back");
    wait_until(cx, |cx| label(cx, window, "summary-players-value") == "1");
    click(cx, window, "nest-server-0");
    click(cx, window, "hero-power");
    wait_until(cx, |cx| label(cx, window, "stat-cpu-value") == "Offline");
}
