use std::path::{Path, PathBuf};

use blocky_core::servers::Sources;
use blocky_desktop::{Blocky, Look};
use gpui_kit::component::IndexPath;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, WindowHandle, base::Root, px, size};

fn home(test: &str) -> PathBuf {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("desktop-search-{test}"));
    let _ = std::fs::remove_dir_all(&home);
    let directory = home.join("servers/survival");
    let server = directory.join("server");
    std::fs::create_dir_all(server.join("plugins")).unwrap();
    std::fs::write(server.join("plugins/Essentials.jar"), "jar").unwrap();
    std::fs::write(server.join("notes.txt"), "remember the spawn").unwrap();
    let metadata = format!(
        r#"{{"id":"survival","name":"survival","version":"1.21.4","server_type":"paper","runtime":"local","status":"stopped","memory_mb":2048,"port":25565,"directory":{directory:?}}}"#
    );
    std::fs::write(directory.join("metadata.json"), metadata).unwrap();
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

fn act(
    cx: &mut TestAppContext,
    window: WindowHandle<Root>,
    step: impl FnOnce(&mut gpui_kit::Window, &mut gpui_kit::App),
) {
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        step(window, cx);
    })
    .unwrap();
    cx.run_until_parked();
}

fn label(
    cx: &mut TestAppContext,
    window: WindowHandle<Root>,
    id: impl Into<gpui_kit::ElementId>,
) -> String {
    let id = id.into();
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
fn ctrl_k_finds_a_plugin_and_opens_its_page(cx: &mut TestAppContext) {
    let home = home("plugin");
    let window = open(cx, &home, Look::Nest);
    assert!(!shown(cx, window, "search"));
    act(cx, window, |window, cx| window.press("secondary-k", cx));
    assert!(shown(cx, window, "search"));
    assert!(shown(cx, window, "search-empty"));
    act(cx, window, |window, cx| window.input("zzz", cx));
    assert!(shown(cx, window, "search-empty"));
    act(cx, window, |window, cx| {
        window.press("secondary-a", cx);
        window.input("essen", cx);
    });
    assert_eq!(
        label(cx, window, IndexPath::new(0)),
        "Essentials.jar · Plugin · survival"
    );
    act(cx, window, |window, cx| window.press("enter", cx));
    assert!(!shown(cx, window, "search"));
    assert_eq!(label(cx, window, "plugin-0"), "Essentials.jar");
    act(cx, window, |window, cx| window.press("secondary-k", cx));
    assert!(shown(cx, window, "search"));
    act(cx, window, |window, cx| window.press("escape", cx));
    assert!(!shown(cx, window, "search"));
}

#[gpui_kit::test]
fn search_button_in_bento_opens_a_file_in_the_editor(cx: &mut TestAppContext) {
    let home = home("file");
    let window = open(cx, &home, Look::Bento);
    act(cx, window, |window, cx| window.click("search-open", cx));
    act(cx, window, |window, cx| window.input("notes", cx));
    assert_eq!(
        label(cx, window, IndexPath::new(0)),
        "notes.txt · File · survival"
    );
    act(cx, window, |window, cx| window.click(IndexPath::new(0), cx));
    assert!(!shown(cx, window, "search"));
    assert!(shown(cx, window, "files-editor"));
}
