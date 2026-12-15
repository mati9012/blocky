use std::time::Duration;

use gpui_kit::component::TitleBar;
use gpui_kit::{AppContext, Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, size};

fn main() {
    let smoke_test = std::env::args().any(|arg| arg == "--smoke-test");
    let home = std::env::home_dir().unwrap_or_default().join(".blocky");
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            let home = home.clone();
            blocky_desktop::init(cx);
            let bounds = Bounds::centered(None, size(px(1440.), px(960.)), cx);
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some("Blocky".into()),
                        ..TitleBar::title_bar_options()
                    }),
                    ..TitleBar::window_options()
                },
                cx,
                move |window, cx| {
                    cx.new(|cx| blocky_desktop::Blocky::new(&home, sources(), window, cx))
                },
            )
            .detach();
            if smoke_test {
                cx.spawn(async |cx| {
                    cx.background_executor().timer(Duration::from_secs(2)).await;
                    cx.update(|cx| cx.quit());
                })
                .detach();
            }
            cx.activate(true);
        });
}

fn sources() -> blocky_core::servers::Sources {
    blocky_core::servers::Sources {
        paper: blocky_core::servers::PAPER_API.into(),
        mojang: blocky_core::servers::MOJANG_API.into(),
    }
}
