use std::path::{Path, PathBuf};
use std::time::Duration;

use blocky_core::ServerStatus;
use blocky_core::servers::Sources;
use blocky_desktop::{Blocky, Look};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext, Entity, ScrollDelta, ScrollWheelEvent, TestAppContext, VisualTestContext,
    WindowHandle, base::Root, point, px, size,
};

fn home(test: &str, names: &[&str]) -> PathBuf {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("power-{test}"));
    let _ = std::fs::remove_dir_all(&home);
    for name in names {
        let directory = home.join("servers").join(name);
        std::fs::create_dir_all(directory.join("server")).unwrap();
        let metadata = format!(
            r#"{{"id":"{name}","name":"{name}","version":"1.21.4","server_type":"paper","runtime":"local","status":"stopped","memory_mb":2048,"port":25565,"directory":{directory:?}}}"#
        );
        std::fs::write(directory.join("metadata.json"), metadata).unwrap();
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
    let offline = Sources::at("http://127.0.0.1:9");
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

fn status(cx: &mut TestAppContext, view: &Entity<Blocky>) -> ServerStatus {
    cx.read(|cx| view.read(cx).servers[0].status)
}

fn log_has(cx: &mut TestAppContext, view: &Entity<Blocky>, text: &str) -> bool {
    cx.read(|cx| {
        let blocky = view.read(cx);
        blocky.servers.iter().any(|server| {
            blocky
                .supervisor
                .log(&server.name)
                .any(|line| line.contains(text))
        })
    })
}

fn wait_until(cx: &mut TestAppContext, mut done: impl FnMut(&mut TestAppContext) -> bool) {
    for _ in 0..300 {
        cx.executor().advance_clock(Duration::from_millis(100));
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("condition not reached");
}

fn disk_status(home: &Path, name: &str) -> String {
    blocky_core::servers::list(home)
        .unwrap()
        .into_iter()
        .find(|server| server.name == name)
        .map(|server| format!("{:?}", server.status).to_lowercase())
        .unwrap()
}

#[gpui_kit::test]
fn starts_server_runs_console_commands_and_stops(cx: &mut TestAppContext) {
    let home = home("lifecycle", &["survival"]);
    let (window, view) = open(cx, &home);
    assert_eq!(label(cx, window, "start-0"), "Start");
    click(cx, window, "start-0");
    wait_until(cx, |cx| status(cx, &view) == ServerStatus::Running);
    assert!(log_has(cx, &view, "args: -Xmx2048M -jar server.jar nogui"));
    assert_eq!(label(cx, window, "start-0"), "Stop");
    assert_eq!(label(cx, window, "status-0"), "Online");
    assert_eq!(disk_status(&home, "survival"), "running");
    click(cx, window, "nest-server-0");
    assert_eq!(label(cx, window, "hero-power"), "Stop");
    send(cx, window, "say hi");
    wait_until(cx, |cx| log_has(cx, &view, "command: say hi"));
    assert!(log_has(cx, &view, "> say hi"));
    click(cx, window, "nav-overview");
    click(cx, window, "hero-power");
    wait_until(cx, |cx| status(cx, &view) == ServerStatus::Stopped);
    assert!(log_has(cx, &view, "Stopping the server"));
    click(cx, window, "nav-back");
    assert_eq!(label(cx, window, "start-0"), "Start");
    assert_eq!(disk_status(&home, "survival"), "stopped");
}

#[gpui_kit::test]
fn frozen_server_can_be_killed(cx: &mut TestAppContext) {
    let home = home("kill", &["survival"]);
    let (window, view) = open(cx, &home);
    click(cx, window, "start-0");
    wait_until(cx, |cx| status(cx, &view) == ServerStatus::Running);
    click(cx, window, "nest-server-0");
    send(cx, window, "freeze");
    click(cx, window, "nav-back");
    click(cx, window, "start-0");
    wait_until(cx, |cx| log_has(cx, &view, "Stopping the server"));
    assert_eq!(status(cx, &view), ServerStatus::Stopping);
    assert_eq!(label(cx, window, "start-0"), "Kill");
    click(cx, window, "start-0");
    wait_until(cx, |cx| status(cx, &view) == ServerStatus::Stopped);
    assert_eq!(label(cx, window, "start-0"), "Start");
}

#[gpui_kit::test]
fn crash_is_shown_as_crashed(cx: &mut TestAppContext) {
    let home = home("crash", &["survival"]);
    let (window, view) = open(cx, &home);
    click(cx, window, "start-0");
    wait_until(cx, |cx| status(cx, &view) == ServerStatus::Running);
    click(cx, window, "nest-server-0");
    send(cx, window, "crash");
    wait_until(cx, |cx| status(cx, &view) == ServerStatus::Crashed);
    click(cx, window, "nav-back");
    assert_eq!(label(cx, window, "status-0"), "Crashed");
    assert_eq!(disk_status(&home, "survival"), "crashed");
}

#[gpui_kit::test]
fn missing_java_is_reported_in_console(cx: &mut TestAppContext) {
    let home = home("no-java", &["survival"]);
    let (window, view) = open(cx, &home);
    cx.update(|cx| {
        view.update(cx, |blocky, _| {
            blocky.supervisor.java = PathBuf::from("/no/such/java")
        })
    });
    click(cx, window, "start-0");
    cx.run_until_parked();
    assert!(log_has(cx, &view, "! Java not found at /no/such/java"));
    assert_eq!(status(cx, &view), ServerStatus::Stopped);
    assert_eq!(label(cx, window, "start-0"), "Start");
}

#[gpui_kit::test]
fn each_server_page_shows_only_its_own_console(cx: &mut TestAppContext) {
    let home = home("select", &["alpha", "beta"]);
    let (window, view) = open(cx, &home);
    click(cx, window, "start-1");
    wait_until(cx, |cx| {
        cx.read(|cx| view.read(cx).servers[1].status) == ServerStatus::Running
    });
    let opened_log_has = |cx: &mut TestAppContext, text: &str| {
        cx.read(|cx| view.read(cx).log().any(|line| line.contains(text)))
    };
    click(cx, window, "nest-server-0");
    assert_eq!(label(cx, window, "hero-name"), "alpha");
    assert!(!opened_log_has(cx, "Done ("));
    click(cx, window, "nav-back");
    click(cx, window, "nest-server-1");
    assert_eq!(label(cx, window, "hero-name"), "beta");
    assert!(opened_log_has(cx, "Done ("));
    click(cx, window, "nav-back");
    assert_eq!(label(cx, window, "status-1"), "Online");
    click(cx, window, "start-1");
    wait_until(cx, |cx| {
        cx.read(|cx| view.read(cx).servers[1].status) == ServerStatus::Stopped
    });
}

#[gpui_kit::test]
fn quitting_stops_running_servers(cx: &mut TestAppContext) {
    let home = home("quit", &["survival"]);
    let (window, view) = open(cx, &home);
    click(cx, window, "start-0");
    wait_until(cx, |cx| status(cx, &view) == ServerStatus::Running);
    cx.quit();
    assert_eq!(disk_status(&home, "survival"), "stopped");
}

fn shown(cx: &mut TestAppContext, window: WindowHandle<Root>, id: &'static str) -> bool {
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.try_find(id).is_some()
    })
    .unwrap()
}

fn log_count(cx: &mut TestAppContext, view: &Entity<Blocky>, text: &str) -> usize {
    cx.read(|cx| {
        let blocky = view.read(cx);
        blocky
            .supervisor
            .log(&blocky.servers[0].name)
            .filter(|line| line.contains(text))
            .count()
    })
}

#[gpui_kit::test]
fn restart_stops_and_starts_server_again(cx: &mut TestAppContext) {
    let home = home("restart", &["survival"]);
    let (window, view) = open(cx, &home);
    click(cx, window, "nest-server-0");
    assert!(!shown(cx, window, "hero-restart"));
    click(cx, window, "hero-power");
    wait_until(cx, |cx| status(cx, &view) == ServerStatus::Running);
    click(cx, window, "hero-restart");
    assert!(log_has(cx, &view, "Restarting survival"));
    wait_until(cx, |cx| {
        log_count(cx, &view, "Done (") == 2 && status(cx, &view) == ServerStatus::Running
    });
    assert!(log_has(cx, &view, "Stopping the server"));
    assert_eq!(disk_status(&home, "survival"), "running");
    assert!(shown(cx, window, "hero-restart"));
    click(cx, window, "hero-power");
    wait_until(cx, |cx| status(cx, &view) == ServerStatus::Stopped);
    assert!(!shown(cx, window, "hero-restart"));
    assert_eq!(disk_status(&home, "survival"), "stopped");
}

#[gpui_kit::test]
fn server_running_in_another_app_is_not_started_twice(cx: &mut TestAppContext) {
    let home = home("busy", &["survival"]);
    let (window, view) = open(cx, &home);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    rusqlite::Connection::open(home.join("blocky.db"))
        .unwrap()
        .execute(
            "UPDATE servers SET owner = 'blocky (pid 1)', heartbeat = ?1",
            [now],
        )
        .unwrap();
    click(cx, window, "start-0");
    assert!(log_has(
        cx,
        &view,
        "! server survival is already running in blocky (pid 1)"
    ));
    assert_eq!(label(cx, window, "start-0"), "Start");
}

#[gpui_kit::test]
fn backs_up_a_running_server_automatically(cx: &mut TestAppContext) {
    let home = home("auto", &["survival"]);
    std::fs::write(
        home.join("servers/survival/server/server.properties"),
        "server-port=25771\n",
    )
    .unwrap();
    let (window, view) = open(cx, &home);
    let schedule = blocky_core::backups::Schedule {
        every_hours: 24,
        keep: 1,
    };
    blocky_core::backups::set_schedule(&home, "survival", Some(schedule)).unwrap();
    click(cx, window, "start-0");
    wait_until(cx, |cx| log_has(cx, &view, "command: save-on"));
    let lines: Vec<String> =
        cx.read(|cx| view.read(cx).supervisor.log("survival").cloned().collect());
    let at = |text: &str| {
        lines
            .iter()
            .position(|line| line.contains(text))
            .unwrap_or_else(|| panic!("{text} missing in {lines:?}"))
    };
    assert!(at("> save-off") < at("> save-all flush"));
    assert!(at("> save-all flush") < at("Saved the game"));
    assert!(at("Saved the game") < at("Created automatic backup"));
    assert!(at("Created automatic backup") < at("> save-on"));
    let list = blocky_core::backups::list(&home, "survival").unwrap();
    assert_eq!(list.len(), 1);
    assert!(list[0].automatic);
    click(cx, window, "start-0");
    wait_until(cx, |cx| status(cx, &view) == ServerStatus::Stopped);
}

#[gpui_kit::test]
fn console_scrolls_and_follows_new_lines_only_at_the_end(cx: &mut TestAppContext) {
    let home = home("scroll", &["survival"]);
    let (window, view) = open(cx, &home);
    let note = |cx: &mut TestAppContext, count: usize| {
        cx.update(|cx| {
            view.update(cx, |blocky, cx| {
                for index in 0..count {
                    blocky.supervisor.note("survival", format!("line {index}"));
                }
                cx.notify();
            })
        });
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .unwrap();
    };
    let scroll = |cx: &mut TestAppContext| {
        cx.read(|cx| {
            let handle = &view.read(cx).console_scroll;
            (handle.offset().y, handle.max_offset().y)
        })
    };
    click(cx, window, "nest-server-0");
    click(cx, window, "nav-console");
    note(cx, 300);
    let (offset, max) = scroll(cx);
    assert!(max > px(0.));
    assert_eq!(offset, -max);
    let center = cx
        .update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            window.find("console-log").bounds().center()
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_event(ScrollWheelEvent {
        position: center,
        delta: ScrollDelta::Pixels(point(px(0.), px(400.))),
        ..Default::default()
    });
    visual.run_until_parked();
    let (reading, _) = scroll(cx);
    assert!(reading > -max);
    note(cx, 5);
    assert_eq!(scroll(cx).0, reading);
}
