use blocky_desktop::{ADDRESS, Blocky, Look, Page, Range, Tab};
use gpui_kit::component::ActiveTheme;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, Entity, TestAppContext, WindowHandle, base::Root, px, size};

fn open(cx: &mut TestAppContext) -> (WindowHandle<Root>, Entity<Blocky>) {
    open_look(cx, Look::Bento)
}

fn open_look(cx: &mut TestAppContext, look: Look) -> (WindowHandle<Root>, Entity<Blocky>) {
    cx.update(blocky_desktop::init);
    let mut view = None;
    let window = cx.open_window(size(px(1440.), px(960.)), |window, cx| {
        let blocky = cx.new(|cx| {
            let mut blocky = Blocky::new(window, cx);
            blocky.look = look;
            blocky
        });
        view = Some(blocky.clone());
        Root::new(blocky, window, cx)
    });
    (window, view.expect("window built the view"))
}

const TILES: [&str; 10] = [
    "players", "cpu", "uptime", "memory", "tps", "servers", "disk", "backups", "activity",
    "connect",
];

#[gpui_kit::test]
fn dashboard_shows_every_tile(cx: &mut TestAppContext) {
    let (window, _) = open(cx);
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        for tile in TILES {
            let found = window.find(tile);
            assert!(found.visible(), "{tile} is hidden");
            assert!(found.bounds().size.height > px(0.), "{tile} has no height");
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn theme_toggle_switches_between_dark_and_light(cx: &mut TestAppContext) {
    let (window, _) = open(cx);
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
fn rail_navigates_away_from_dashboard_and_back(cx: &mut TestAppContext) {
    let (window, view) = open(cx);
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        for page in Page::ALL {
            window.click(page.nav_id(), cx);
            assert_eq!(view.read(cx).page, page);
            assert_eq!(window.try_find("cpu").is_some(), page == Page::Dashboard);
        }
        window.click(Page::Dashboard.nav_id(), cx);
        assert!(window.find("cpu").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn players_chart_switches_range(cx: &mut TestAppContext) {
    let (window, view) = open(cx);
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(view.read(cx).range, Range::Day);
        window.click("range-7d", cx);
        assert_eq!(view.read(cx).range, Range::Week);
        window.click("range-24h", cx);
        assert_eq!(view.read(cx).range, Range::Day);
    })
    .unwrap();
}

#[gpui_kit::test]
fn copy_puts_server_address_on_clipboard(cx: &mut TestAppContext) {
    let (window, view) = open(cx);
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("copy-address", cx);
        assert!(view.read(cx).copied);
    })
    .unwrap();
    let copied = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some(ADDRESS));
}

#[gpui_kit::test]
fn last_rows_fit_inside_their_tiles(cx: &mut TestAppContext) {
    let (window, _) = open(cx);
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        for (tile, row) in [
            ("servers", "server-2"),
            ("disk", "disk-3"),
            ("activity", "activity-2"),
        ] {
            let tile_bottom = window.find(tile).bounds().bottom();
            let row_bottom = window.find(row).bounds().bottom();
            assert!(row_bottom <= tile_bottom, "{row} sticks out of {tile}");
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn players_chart_marks_peak_of_selected_range(cx: &mut TestAppContext) {
    let (window, _) = open(cx);
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("peak").label(), Some("Peak 12"));
        window.click("range-7d", cx);
        assert_eq!(window.find("peak").label(), Some("Peak 38"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn window_draws_its_own_title_bar(cx: &mut TestAppContext) {
    let (window, _) = open(cx);
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("title-bar").visible());
    })
    .unwrap();
}

const NEST_SECTIONS: [&str; 14] = [
    "hero",
    "stat-uptime",
    "stat-memory",
    "stat-cpu",
    "stat-players",
    "nest-servers",
    "console",
    "quick-actions",
    "performance",
    "nest-activity",
    "pro",
    "search",
    "notifications",
    "account",
];

#[gpui_kit::test]
fn nest_dashboard_shows_every_section(cx: &mut TestAppContext) {
    let (window, _) = open_look(cx, Look::Nest);
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        for section in NEST_SECTIONS {
            let found = window.find(section);
            assert!(found.visible(), "{section} is hidden");
            assert!(
                found.bounds().size.height > px(0.),
                "{section} has no height"
            );
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn console_tabs_switch_panel_content(cx: &mut TestAppContext) {
    let (window, view) = open_look(cx, Look::Nest);
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("console-log").visible());
        for tab in Tab::ALL.into_iter().skip(1) {
            window.click(tab.tab_id(), cx);
            assert_eq!(view.read(cx).tab, tab);
            assert!(window.try_find("console-log").is_none());
            assert!(window.find("tab-rows").visible());
        }
        window.click("hero-console", cx);
        assert_eq!(view.read(cx).tab, Tab::Console);
        assert!(window.find("console-log").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn console_command_is_appended_to_log(cx: &mut TestAppContext) {
    let (window, view) = open_look(cx, Look::Nest);
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("console-input", cx);
        window.input("say hi", cx);
        window.click("console-send", cx);
        assert_eq!(
            view.read(cx).console.last().map(|line| line.as_ref()),
            Some("> say hi")
        );
        let lines = view.read(cx).console.len();
        window.click("console-send", cx);
        assert_eq!(view.read(cx).console.len(), lines);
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
        window.click(Page::Dashboard.nav_id(), cx);
        assert!(window.find("players").visible());
        assert!(window.try_find("hero").is_none());
        window.click(Page::Settings.nav_id(), cx);
        window.click("look-nest", cx);
        assert_eq!(view.read(cx).look, Look::Nest);
        window.click(Page::Dashboard.nav_id(), cx);
        assert!(window.find("hero").visible());
    })
    .unwrap();
}
