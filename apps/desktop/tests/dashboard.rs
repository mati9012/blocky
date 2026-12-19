use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use blocky_core::servers::Sources;
use blocky_desktop::{Blocky, Look, Page};
use gpui_kit::component::ActiveTheme;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, Entity, TestAppContext, WindowHandle, base::Root, px, size};

static NEXT: AtomicUsize = AtomicUsize::new(0);

const SAMPLE: [(&str, &str, &str); 3] = [
    ("survival", "paper", "running"),
    ("modded", "forge", "starting"),
    ("creative", "vanilla", "stopped"),
];

fn home(test: &str, servers: &[(&str, &str, &str)]) -> PathBuf {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(test);
    let _ = std::fs::remove_dir_all(&home);
    for (name, kind, status) in servers {
        let directory = home.join("servers").join(name);
        std::fs::create_dir_all(&directory).unwrap();
        let metadata = format!(
            r#"{{"id":"{name}","name":"{name}","version":"1.21.4","server_type":"{kind}","runtime":"local","status":"{status}","memory_mb":4096,"port":25565,"directory":{directory:?}}}"#
        );
        std::fs::write(directory.join("metadata.json"), metadata).unwrap();
    }
    home
}

fn offline() -> Sources {
    Sources::at("http://127.0.0.1:9")
}

fn open_look(cx: &mut TestAppContext, look: Look) -> (WindowHandle<Root>, Entity<Blocky>) {
    let home = home(
        &format!("sample-{}", NEXT.fetch_add(1, Ordering::Relaxed)),
        &SAMPLE,
    );
    open_home(cx, look, &home)
}

fn open_home(
    cx: &mut TestAppContext,
    look: Look,
    home: &Path,
) -> (WindowHandle<Root>, Entity<Blocky>) {
    cx.update(blocky_desktop::init);
    let mut view = None;
    let window = cx.open_window(size(px(1440.), px(960.)), |window, cx| {
        let blocky = cx.new(|cx| {
            let mut blocky = Blocky::new(home, offline(), window, cx);
            blocky.look = look;
            blocky
        });
        view = Some(blocky.clone());
        Root::new(blocky, window, cx)
    });
    (window, view.expect("window built the view"))
}

fn row(look: Look, index: usize) -> String {
    match look {
        Look::Nest => format!("nest-server-{index}"),
        Look::Bento => format!("server-{index}"),
    }
}

fn enter(
    cx: &mut TestAppContext,
    look: Look,
    index: usize,
) -> (WindowHandle<Root>, Entity<Blocky>) {
    let (window, view) = open_look(cx, look);
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click(row(look, index), cx);
        window.render_frame(cx);
    })
    .unwrap();
    (window, view)
}

const LOOKS: [Look; 2] = [Look::Nest, Look::Bento];

#[gpui_kit::test]
fn home_summarizes_and_lists_every_server(cx: &mut TestAppContext) {
    let home = home(
        "home-list",
        &[
            ("alpha", "paper", "running"),
            ("beta", "paper", "stopped"),
            ("delta", "vanilla", "crashed"),
            ("gamma", "fabric", "stopped"),
        ],
    );
    for look in LOOKS {
        let (window, view) = open_home(cx, look, &home);
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(view.read(cx).page, Page::Home);
            assert_eq!(window.find("summary-servers-value").label(), Some("4"));
            assert_eq!(window.find("summary-online-value").label(), Some("0"));
            assert_eq!(window.find("summary-memory-value").label(), Some("0.0 GB"));
            for (i, (name, status)) in [
                ("alpha", "Offline"),
                ("beta", "Offline"),
                ("delta", "Crashed"),
                ("gamma", "Offline"),
            ]
            .into_iter()
            .enumerate()
            {
                assert_eq!(window.find(row(look, i)).label(), Some(name));
                assert_eq!(window.find(format!("status-{i}")).label(), Some(status));
            }
            assert!(window.try_find("nav-overview").is_none());
            assert!(window.try_find("create-server-empty").is_none());
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn entering_a_server_shows_its_pages_and_back_leads_home(cx: &mut TestAppContext) {
    for look in LOOKS {
        let (window, view) = enter(cx, look, 1);
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(view.read(cx).page, Page::Overview);
            assert_eq!(view.read(cx).selected_server().unwrap().name, "modded");
            assert_eq!(window.find("hero-status").label(), Some("Offline"));
            assert!(window.try_find("nav-home").is_none());
            let pages = view.read(cx).pages();
            assert!(pages.contains(&Page::Plugins));
            assert_eq!(view.read(cx).page_title(Page::Plugins), "Mods");
            for page in pages {
                window.click(page.nav_id(), cx);
                window.render_frame(cx);
                assert_eq!(view.read(cx).page, page, "{look:?}");
            }
            window.click("nav-back", cx);
            window.render_frame(cx);
            assert_eq!(view.read(cx).page, Page::Home);
            assert!(window.try_find("nav-overview").is_none());
            assert!(window.find("nav-home").visible());
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn nest_overview_shows_the_chosen_server(cx: &mut TestAppContext) {
    let (window, _) = enter(cx, Look::Nest, 2);
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("hero-name").label(), Some("survival"));
        assert_eq!(window.find("sidebar-server").label(), Some("survival"));
        for section in ["hero", "connect", "details", "hero-power", "hero-console"] {
            assert!(window.find(section).visible(), "{section} is hidden");
        }
        window.click("hero-console", cx);
        window.render_frame(cx);
        assert!(window.find("console-page").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn copy_puts_server_address_on_clipboard(cx: &mut TestAppContext) {
    for look in LOOKS {
        let (window, view) = enter(cx, look, 0);
        let shown = cx
            .update_window(window.into(), |_, window, cx| {
                window.render_frame(cx);
                window.click("copy-address", cx);
                assert!(view.read(cx).copied);
                window.find("server-address").label().unwrap().to_string()
            })
            .unwrap();
        assert!(shown.ends_with(":25565"), "{shown}");
        let copied = cx.read_from_clipboard().and_then(|item| item.text());
        assert_eq!(copied.as_deref(), Some(shown.as_str()));
    }
}

#[gpui_kit::test]
fn theme_toggle_switches_between_dark_and_light(cx: &mut TestAppContext) {
    let (window, _) = open_look(cx, Look::Bento);
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(cx.theme().is_dark());
        assert_eq!(
            window.find("theme-toggle").label(),
            Some("Switch to light theme")
        );
        window.click("theme-toggle", cx);
        assert!(!cx.theme().is_dark());
        assert_eq!(
            window.find("theme-toggle").label(),
            Some("Switch to dark theme")
        );
        window.click("theme-toggle", cx);
        assert!(cx.theme().is_dark());
    })
    .unwrap();
}

#[gpui_kit::test]
fn window_draws_its_own_title_bar(cx: &mut TestAppContext) {
    let (window, _) = open_look(cx, Look::Bento);
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("title-bar").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn console_command_is_sent_to_the_chosen_server(cx: &mut TestAppContext) {
    let (window, view) = enter(cx, Look::Nest, 0);
    cx.update_window(window.into(), |_, window, cx| {
        window.click(Page::Console.nav_id(), cx);
        window.render_frame(cx);
        window.click("console-input", cx);
        window.input("say hi", cx);
        window.click("console-send", cx);
        let log = |cx: &gpui_kit::App| {
            view.read(cx)
                .log()
                .map(|line| line.to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(log(cx), ["! Server is not running"]);
        window.click("console-send", cx);
        assert_eq!(log(cx).len(), 1);
    })
    .unwrap();
}

#[gpui_kit::test]
fn settings_switch_between_looks(cx: &mut TestAppContext) {
    let (window, view) = open_look(cx, Look::Nest);
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click(Page::Settings.nav_id(), cx);
        window.click("look-bento", cx);
        assert_eq!(view.read(cx).look, Look::Bento);
        window.click(Page::Home.nav_id(), cx);
        window.render_frame(cx);
        assert!(window.find("server-0").visible());
        assert!(window.try_find("nest-server-0").is_none());
        window.click(Page::Settings.nav_id(), cx);
        window.click("look-nest", cx);
        assert_eq!(view.read(cx).look, Look::Nest);
        window.click(Page::Home.nav_id(), cx);
        window.render_frame(cx);
        assert!(window.find("nest-server-0").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn empty_home_invites_to_create_a_server(cx: &mut TestAppContext) {
    let home = home("empty", &[]);
    for look in LOOKS {
        let (window, view) = open_home(cx, look, &home);
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("summary-servers-value").label(), Some("0"));
            assert!(window.try_find(row(look, 0)).is_none());
            assert!(window.try_find("servers-count").is_none());
            window.click("create-server-empty", cx);
            assert_eq!(view.read(cx).page, Page::Create);
        })
        .unwrap();
    }
}
