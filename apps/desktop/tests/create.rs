use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::thread;

use blocky_core::servers::Sources;
use blocky_desktop::{Blocky, Look, Page};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, Entity, TestAppContext, WindowHandle, base::Root, px, size};

fn fake_api() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let routes: Vec<(String, Vec<u8>)> = vec![
        (
            "/v3/projects/paper".into(),
            br#"{"versions":{"1.21":["1.21.4","1.21.4-rc1"],"1.20":["1.20.1"]}}"#.to_vec(),
        ),
        (
            "/v3/projects/paper/versions/1.21.4/builds/latest".into(),
            format!(r#"{{"downloads":{{"server:default":{{"url":"{base}/paper.jar"}}}}}}"#)
                .into_bytes(),
        ),
        ("/paper.jar".into(), b"paper-jar".to_vec()),
        (
            "/v2/versions/game".into(),
            br#"[{"version":"1.21.4","stable":true}]"#.to_vec(),
        ),
        (
            "/v2/versions/loader".into(),
            br#"[{"version":"0.16.10","stable":true}]"#.to_vec(),
        ),
        (
            "/v2/versions/installer".into(),
            br#"[{"version":"1.0.1","stable":true}]"#.to_vec(),
        ),
        (
            "/v2/versions/loader/1.21.4/0.16.10/1.0.1/server/jar".into(),
            b"fabric-jar".to_vec(),
        ),
        (
            "/mc/game/version_manifest_v2.json".into(),
            format!(
                r#"{{"versions":[{{"id":"1.20.1","type":"release","url":"{base}/1.20.1.json"}}]}}"#
            )
            .into_bytes(),
        ),
    ];
    thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(&stream);
            let mut request = String::new();
            reader.read_line(&mut request).unwrap();
            let path = request
                .split_whitespace()
                .nth(1)
                .unwrap_or_default()
                .to_string();
            let mut header = String::new();
            while reader.read_line(&mut header).unwrap() > 2 {
                header.clear();
            }
            let (status, body) = routes
                .iter()
                .find(|(route, _)| *route == path)
                .map_or(("404 Not Found", &[][..]), |(_, body)| {
                    ("200 OK", &body[..])
                });
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(head.as_bytes()).unwrap();
            stream.write_all(body).unwrap();
        }
    });
    base
}

fn home(test: &str) -> PathBuf {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("create-{test}"));
    let _ = std::fs::remove_dir_all(&home);
    home
}

fn open(cx: &mut TestAppContext, look: Look, home: &Path) -> (WindowHandle<Root>, Entity<Blocky>) {
    cx.update(blocky_desktop::init);
    let api = fake_api();
    let sources = Sources::at(&api);
    let mut view = None;
    let window = cx.open_window(size(px(1440.), px(960.)), |window, cx| {
        let blocky = cx.new(|cx| {
            let mut blocky = Blocky::new(home, sources, window, cx);
            blocky.look = look;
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
        cx.run_until_parked();
    }
}

fn label(cx: &mut TestAppContext, window: WindowHandle<Root>, id: &'static str) -> Option<String> {
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window
            .try_find(id)
            .and_then(|found| found.label().map(str::to_string))
    })
    .unwrap()
}

fn version(cx: &mut TestAppContext, view: &Entity<Blocky>) -> Option<String> {
    cx.read(|cx| {
        view.read(cx)
            .wizard
            .as_ref()
            .and_then(|wizard| wizard.version(cx))
            .map(|version| version.to_string())
    })
}

fn type_name(cx: &mut TestAppContext, window: WindowHandle<Root>, name: &str) {
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("create-name", cx);
        window.input(name, cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn wizard_creates_server_with_chosen_settings(cx: &mut TestAppContext) {
    let home = home("full");
    let (window, view) = open(cx, Look::Nest, &home);
    click(cx, window, &["create-server-empty"]);
    assert_eq!(cx.read(|cx| view.read(cx).page), Page::Create);
    assert_eq!(version(cx, &view).as_deref(), Some("1.21.4"));
    assert!(
        label(cx, window, "create-java")
            .unwrap()
            .starts_with("Java 21 needed")
    );
    type_name(cx, window, "smp");
    click(
        cx,
        window,
        &[
            "gamemode-creative",
            "difficulty-hard",
            "memory-8",
            "pvp",
            "whitelist",
            "view-distance-more",
            "view-distance-more",
            "simulation-distance-less",
            "create-eula",
            "create-submit",
        ],
    );
    assert_eq!(cx.read(|cx| view.read(cx).page), Page::Overview);
    assert!(cx.read(|cx| view.read(cx).wizard.is_none()));
    assert_eq!(label(cx, window, "hero-name").as_deref(), Some("smp"));
    let server = home.join("servers/smp");
    assert_eq!(
        std::fs::read(server.join("server/server.jar")).unwrap(),
        b"paper-jar"
    );
    assert_eq!(
        std::fs::read_to_string(server.join("server/server.properties")).unwrap(),
        "gamemode=creative\ndifficulty=hard\npvp=false\nwhite-list=true\nonline-mode=true\nview-distance=12\nsimulation-distance=7\nserver-port=25565\n"
    );
    assert_eq!(
        blocky_core::servers::list(&home).unwrap()[0].memory_mb,
        8192
    );
}

#[gpui_kit::test]
fn wizard_explains_what_blocks_creation(cx: &mut TestAppContext) {
    let home = home("errors");
    let (window, view) = open(cx, Look::Nest, &home);
    click(cx, window, &["create-server-empty", "create-submit"]);
    assert_eq!(
        label(cx, window, "create-error").as_deref(),
        Some("Accept the Minecraft EULA to continue")
    );
    type_name(cx, window, "Bad Name");
    click(cx, window, &["create-eula", "create-submit"]);
    assert_eq!(
        label(cx, window, "create-error").as_deref(),
        Some("server name must use only lowercase letters, digits, - and _")
    );
    assert_eq!(cx.read(|cx| view.read(cx).page), Page::Create);
    assert!(!home.join("servers").exists());
}

#[gpui_kit::test]
fn wizard_loads_versions_for_chosen_software(cx: &mut TestAppContext) {
    let home = home("software");
    let (window, view) = open(cx, Look::Nest, &home);
    click(cx, window, &["create-server", "type-vanilla"]);
    assert_eq!(version(cx, &view).as_deref(), Some("1.20.1"));
    assert!(
        label(cx, window, "create-java")
            .unwrap()
            .starts_with("Java 17 needed")
    );
    click(cx, window, &["type-paper"]);
    assert_eq!(version(cx, &view).as_deref(), Some("1.21.4"));
}

#[gpui_kit::test]
fn bento_create_button_opens_wizard(cx: &mut TestAppContext) {
    let home = home("bento");
    let (window, view) = open(cx, Look::Bento, &home);
    click(cx, window, &["create-server"]);
    assert_eq!(cx.read(|cx| view.read(cx).page), Page::Create);
    assert!(label(cx, window, "create-submit").is_some());
}

#[gpui_kit::test]
fn wizard_creates_a_fabric_server(cx: &mut TestAppContext) {
    let home = home("fabric");
    let (window, view) = open(cx, Look::Nest, &home);
    click(cx, window, &["create-server-empty", "type-fabric"]);
    assert_eq!(version(cx, &view).as_deref(), Some("1.21.4"));
    type_name(cx, window, "modded");
    click(cx, window, &["create-eula", "create-submit"]);
    assert_eq!(cx.read(|cx| view.read(cx).page), Page::Overview);
    assert_eq!(
        std::fs::read(home.join("servers/modded/server/server.jar")).unwrap(),
        b"fabric-jar"
    );
}
