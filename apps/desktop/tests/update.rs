use std::path::PathBuf;

mod api;

use blocky_core::servers::Sources;
use blocky_core::update::CURRENT;
use blocky_desktop::{Blocky, Look};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, WindowHandle, base::Root, px, size};

fn settings(cx: &mut TestAppContext, test: &str, tag: &str) -> WindowHandle<Root> {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("desktop-update-{test}"));
    let _ = std::fs::remove_dir_all(&home);
    let body = format!(
        r#"{{"tag_name":"{tag}","html_url":"https://github.com/mati9012/blocky/releases/tag/{tag}","assets":[]}}"#
    );
    let api = api::fake_api(move |_| {
        vec![(
            "/repos/mati9012/blocky/releases/latest".into(),
            body.into_bytes(),
        )]
    });
    cx.update(blocky_desktop::init);
    let window = cx.open_window(size(px(1440.), px(960.)), |window, cx| {
        let blocky = cx.new(|cx| {
            let mut blocky = Blocky::new(&home, Sources::at(&api), window, cx);
            blocky.look = Look::Nest;
            blocky
        });
        Root::new(blocky, window, cx)
    });
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("nav-settings", cx);
    })
    .unwrap();
    cx.run_until_parked();
    window
}

fn read(cx: &mut TestAppContext, window: WindowHandle<Root>) -> (String, bool) {
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        (
            window
                .find("update-status")
                .label()
                .unwrap_or_default()
                .to_string(),
            window.try_find("update-open").is_some(),
        )
    })
    .unwrap()
}

#[gpui_kit::test]
fn settings_offer_a_newer_release(cx: &mut TestAppContext) {
    let window = settings(cx, "newer", "v99.0.0");
    assert_eq!(
        read(cx, window),
        (
            format!("Blocky 99.0.0 is available, you have {CURRENT}"),
            true
        )
    );
}

#[gpui_kit::test]
fn settings_say_when_blocky_is_up_to_date(cx: &mut TestAppContext) {
    let window = settings(cx, "current", &format!("v{CURRENT}"));
    assert_eq!(
        read(cx, window),
        (format!("Blocky {CURRENT} is up to date"), false)
    );
}
