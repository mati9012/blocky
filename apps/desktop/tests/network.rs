use std::path::{Path, PathBuf};

mod api;

use blocky_core::servers::Sources;
use blocky_desktop::{Blocky, Look};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, WindowHandle, base::Root, px, size};

fn home() -> PathBuf {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("desktop-network");
    let _ = std::fs::remove_dir_all(&home);
    for (name, port) in [("survival", 25797), ("creative", 25798)] {
        let directory = home.join("servers").join(name);
        std::fs::create_dir_all(directory.join("server")).unwrap();
        std::fs::write(
            directory.join("server/server.properties"),
            format!("server-port={port}\n"),
        )
        .unwrap();
        let metadata = format!(
            r#"{{"id":"{name}","name":"{name}","version":"1.21.4","server_type":"paper","runtime":"local","status":"stopped","memory_mb":2048,"port":{port},"directory":{directory:?}}}"#
        );
        std::fs::write(directory.join("metadata.json"), metadata).unwrap();
    }
    home
}

fn open(cx: &mut TestAppContext, home: &Path) -> WindowHandle<Root> {
    cx.update(blocky_desktop::init);
    let api = api::fake_api(|_| vec![("/".into(), b"203.0.113.7".to_vec())]);
    let window = cx.open_window(size(px(1440.), px(960.)), |window, cx| {
        let blocky = cx.new(|cx| {
            let mut blocky = Blocky::new(home, Sources::at(&api), window, cx);
            blocky.look = Look::Nest;
            blocky
        });
        Root::new(blocky, window, cx)
    });
    click(cx, window, "nest-server-1");
    click(cx, window, "nav-network");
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

fn type_port(cx: &mut TestAppContext, window: WindowHandle<Root>, port: &str) {
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("port-input", cx);
        window.press("secondary-a", cx);
        window.input(port, cx);
    })
    .unwrap();
    click(cx, window, "port-save");
}

#[gpui_kit::test]
fn shows_addresses_and_changes_the_port(cx: &mut TestAppContext) {
    let home = home();
    let window = open(cx, &home);
    assert_eq!(label(cx, window, "address-local"), "127.0.0.1:25797");
    assert_eq!(label(cx, window, "forward-port"), "25797");
    assert!(!shown(cx, window, "address-public-copy"));
    click(cx, window, "public-show");
    assert_eq!(label(cx, window, "address-public"), "203.0.113.7:25797");
    assert!(!shown(cx, window, "public-show"));

    type_port(cx, window, "25798");
    assert_eq!(
        label(cx, window, "network-message"),
        "port 25798 is used by server creative"
    );
    type_port(cx, window, "25799");
    assert_eq!(
        label(cx, window, "network-message"),
        "Port changed to 25799"
    );
    assert_eq!(label(cx, window, "address-local"), "127.0.0.1:25799");
    assert!(shown(cx, window, "public-show"));
}
