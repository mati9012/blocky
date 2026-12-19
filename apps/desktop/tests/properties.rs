use std::path::{Path, PathBuf};
use std::time::Duration;

use blocky_core::ServerStatus;
use blocky_core::servers::{Difficulty, Sources};
use blocky_desktop::{Blocky, Look, Page};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, Entity, TestAppContext, WindowHandle, base::Root, px, size};

const ORIGINAL: &str = "#Minecraft server properties\ngamemode=survival\ndifficulty=easy\npvp=true\nmotd=Hello\nlevel-seed=\nspawn-protection=16\n";

fn home(test: &str) -> PathBuf {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("properties-{test}"));
    let _ = std::fs::remove_dir_all(&home);
    let directory = home.join("servers").join("survival");
    std::fs::create_dir_all(directory.join("server")).unwrap();
    let metadata = format!(
        r#"{{"id":"survival","name":"survival","version":"1.21.4","server_type":"paper","runtime":"local","status":"stopped","memory_mb":2048,"port":25565,"directory":{directory:?}}}"#
    );
    std::fs::write(directory.join("metadata.json"), metadata).unwrap();
    std::fs::write(directory.join("server/server.properties"), ORIGINAL).unwrap();
    home
}

fn file(home: &Path) -> String {
    std::fs::read_to_string(home.join("servers/survival/server/server.properties")).unwrap()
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
            blocky.supervisor.java = assert_cmd::cargo::cargo_bin("blocky-desktop")
                .parent()
                .unwrap()
                .join("examples")
                .join(format!("fake_java{}", std::env::consts::EXE_SUFFIX));
            blocky
        });
        view = Some(blocky.clone());
        Root::new(blocky, window, cx)
    });
    (window, view.expect("window built the view"))
}

fn click(cx: &mut TestAppContext, window: WindowHandle<Root>, ids: &[&'static str]) {
    for id in ids {
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            window.click(*id, cx);
        })
        .unwrap();
    }
}

fn type_into(cx: &mut TestAppContext, window: WindowHandle<Root>, id: &'static str, text: &str) {
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click(id, cx);
        window.input(text, cx);
    })
    .unwrap();
}

fn message(cx: &mut TestAppContext, window: WindowHandle<Root>) -> String {
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window
            .find("properties-message")
            .label()
            .unwrap_or_default()
            .to_string()
    })
    .unwrap()
}

#[gpui_kit::test]
fn manage_edits_and_saves_server_properties(cx: &mut TestAppContext) {
    let home = home("save");
    let (window, view) = open(cx, &home);
    click(cx, window, &["nest-server-0", "hero-manage"]);
    assert_eq!(cx.read(|cx| view.read(cx).page), Page::Properties);
    assert_eq!(
        cx.read(|cx| view.read(cx).editor.as_ref().unwrap().settings.difficulty),
        Difficulty::Easy
    );
    click(
        cx,
        window,
        &["gamemode-creative", "pvp", "view-distance-more"],
    );
    type_into(cx, window, "prop-motd", " world");
    type_into(cx, window, "prop-spawn-protection", "0");
    click(cx, window, &["properties-save"]);
    assert_eq!(message(cx, window), "Saved");
    let text = file(&home);
    assert!(text.starts_with("#Minecraft server properties\ngamemode=creative\ndifficulty=easy\npvp=false\nmotd=Hello world\nlevel-seed=\nspawn-protection=160\n"));
    assert!(text.contains("\nview-distance=11\n"));
    assert!(text.contains("\nmax-players=20\n"));
}

#[gpui_kit::test]
fn invalid_value_is_reported_and_file_is_kept(cx: &mut TestAppContext) {
    let home = home("invalid");
    let (window, _) = open(cx, &home);
    click(cx, window, &["nest-server-0", "hero-manage"]);
    type_into(cx, window, "prop-server-port", "x");
    click(cx, window, &["properties-save"]);
    assert_eq!(
        message(cx, window),
        "server-port=25565x is invalid: expected a number from 1 to 65535"
    );
    assert_eq!(file(&home), ORIGINAL);
}

#[gpui_kit::test]
fn saving_while_running_asks_for_restart(cx: &mut TestAppContext) {
    let home = home("running");
    let (window, view) = open(cx, &home);
    click(cx, window, &["start-0"]);
    for _ in 0..300 {
        cx.executor().advance_clock(Duration::from_millis(100));
        cx.run_until_parked();
        if cx.read(|cx| view.read(cx).servers[0].status) == ServerStatus::Running {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    click(
        cx,
        window,
        &["nest-server-0", "hero-manage", "properties-save"],
    );
    assert_eq!(
        message(cx, window),
        "Saved. Restart survival to apply the changes"
    );
    type_into(cx, window, "delete-name", "survival");
    click(cx, window, &["delete-server"]);
    assert_eq!(
        label(cx, window, "delete-message"),
        "stop server survival first"
    );
    assert!(home.join("servers/survival").is_dir());
    cx.quit();
}

fn label(cx: &mut TestAppContext, window: WindowHandle<Root>, id: &'static str) -> String {
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.find(id).label().unwrap_or_default().to_string()
    })
    .unwrap()
}

#[gpui_kit::test]
fn deletes_the_server_after_its_name_is_typed(cx: &mut TestAppContext) {
    let home = home("delete");
    let (window, view) = open(cx, &home);
    click(cx, window, &["nest-server-0", "hero-manage"]);
    type_into(cx, window, "delete-name", "surv");
    click(cx, window, &["delete-server"]);
    assert_eq!(
        label(cx, window, "delete-message"),
        "Type survival to confirm"
    );
    assert!(home.join("servers/survival").is_dir());
    type_into(cx, window, "delete-name", "ival");
    click(cx, window, &["delete-server"]);
    assert_eq!(cx.read(|cx| view.read(cx).page), Page::Home);
    assert!(cx.read(|cx| view.read(cx).servers.is_empty()));
    assert!(!home.join("servers/survival").exists());
    assert!(blocky_core::servers::list(&home).unwrap().is_empty());
}
