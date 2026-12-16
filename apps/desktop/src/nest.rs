use std::sync::{Arc, LazyLock};

use gpui_kit::assets::IconName;
use gpui_kit::base::ObservedElement;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::Icon;
use gpui_kit::component::chart::AreaChart;
use gpui_kit::component::input::Input;
use gpui_kit::{
    AnyElement, ClipboardItem, Context, Div, FontWeight, Hsla, Image, ImageFormat, IntoElement,
    ObjectFit, ParentElement, Role, SharedString, Stateful, Styled, TestSupportExt, div, img,
    linear_color_stop, linear_gradient, prelude::*, px, relative, rgb, white,
};

use blocky_core::{MinecraftServer, ServerStatus, ServerType};

use crate::{Blocky, Page, Palette, Tab, draw, server_kind, server_memory, server_status};

fn jpeg(bytes: &'static [u8]) -> Arc<Image> {
    Arc::new(Image::from_bytes(ImageFormat::Jpeg, bytes.to_vec()))
}

static HERO: LazyLock<Arc<Image>> =
    LazyLock::new(|| jpeg(include_bytes!("../assets/images/hero.jpg")));
static THUMBS: LazyLock<[Arc<Image>; 3]> = LazyLock::new(|| {
    [
        jpeg(include_bytes!("../assets/images/survival.jpg")),
        jpeg(include_bytes!("../assets/images/modded.jpg")),
        jpeg(include_bytes!("../assets/images/creative.jpg")),
    ]
});

const TPS: [f32; 14] = [
    19.4, 19.6, 19.5, 19.8, 19.7, 19.9, 19.6, 19.8, 19.7, 19.9, 19.8, 19.6, 19.9, 19.8,
];
const CPU: [f32; 14] = [
    22.0, 25.0, 24.0, 27.0, 26.0, 24.0, 28.0, 30.0, 27.0, 29.0, 31.0, 28.0, 30.0, 28.0,
];
const PLAYERS: [f32; 8] = [2.0, 3.0, 4.0, 3.0, 5.0, 6.0, 7.0, 6.0];
const PERFORMANCE: [(&str, f64); 16] = [
    ("00", 18.0),
    ("04", 30.0),
    ("08", 42.0),
    ("12", 28.0),
    ("16", 20.0),
    ("20", 34.0),
    ("24", 46.0),
    ("28", 30.0),
    ("32", 24.0),
    ("36", 38.0),
    ("40", 44.0),
    ("44", 32.0),
    ("48", 26.0),
    ("52", 40.0),
    ("56", 46.0),
    ("60", 36.0),
];

const ACTIVITY: [(&str, &str, IconName, ActivityKind); 3] = [
    (
        "Backup completed",
        "2 min ago",
        IconName::CircleCheck,
        ActivityKind::Done,
    ),
    (
        "EssentialsX installed",
        "5 min ago",
        IconName::Puzzle,
        ActivityKind::Plugin,
    ),
    (
        "Server restarted",
        "12 min ago",
        IconName::Info,
        ActivityKind::Info,
    ),
];

#[derive(Clone, Copy)]
enum ActivityKind {
    Done,
    Plugin,
    Info,
}

fn tab_rows(tab: Tab) -> &'static [(&'static str, &'static str)] {
    match tab {
        Tab::Console => &[],
        Tab::Files => &[
            ("world/", "3.1 GB"),
            ("plugins/", "84 MB"),
            ("server.properties", "1.4 KB"),
            ("logs/latest.log", "212 KB"),
        ],
        Tab::Plugins => &[
            ("EssentialsX", "2.21.0"),
            ("LuckPerms", "5.4.141"),
            ("Vault", "1.7.3"),
            ("WorldEdit", "7.3.9"),
        ],
        Tab::Settings => &[
            ("Difficulty", "Normal"),
            ("PvP", "On"),
            ("Max players", "50"),
            ("View distance", "10"),
        ],
        Tab::Backups => &[
            ("Today 21:40", "1.2 GB"),
            ("Today 09:40", "1.2 GB"),
            ("Yesterday 21:40", "1.1 GB"),
            ("Yesterday 09:40", "1.1 GB"),
        ],
    }
}

fn panel(id: &'static str, p: &Palette) -> ObservedElement<Stateful<Div>> {
    div()
        .id(id)
        .test_support()
        .min_w_0()
        .min_h_0()
        .overflow_hidden()
        .p(px(16.))
        .rounded(px(18.))
        .bg(p.tile)
        .border_1()
        .border_color(p.line)
        .flex()
        .flex_col()
        .gap(px(12.))
}

fn title(text: &'static str) -> Div {
    div()
        .text_size(px(17.))
        .font_weight(FontWeight::EXTRA_BOLD)
        .child(text)
}

fn muted(text: impl Into<SharedString>, p: &Palette) -> Div {
    div()
        .text_size(px(13.))
        .text_color(p.muted)
        .child(text.into())
}

fn icon(name: IconName, size: f32, color: Hsla) -> Icon {
    Icon::new(name).size(px(size)).text_color(color)
}

fn button(id: &'static str, label: &'static str, p: &Palette) -> ObservedElement<Stateful<Div>> {
    let track = p.track;
    div()
        .id(id)
        .role(Role::Button)
        .test_support()
        .aria_label(label)
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .hover(move |s| s.bg(track))
}

fn link(id: &'static str, label: &'static str, p: &Palette) -> ObservedElement<Stateful<Div>> {
    button(id, label, p)
        .gap(px(4.))
        .px(px(6.))
        .rounded(px(8.))
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.strong)
        .child(label)
        .child(icon(IconName::ArrowRight, 14., p.strong))
}

pub fn shell(
    view: &Blocky,
    p: &Palette,
    dark: bool,
    content: AnyElement,
    cx: &mut Context<Blocky>,
) -> Div {
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .child(sidebar(view, p, dark, cx))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(topbar(p))
                .child(div().flex_1().min_h_0().child(content)),
        )
}

fn sidebar(view: &Blocky, p: &Palette, dark: bool, cx: &mut Context<Blocky>) -> Div {
    let (muted_color, track, text) = (p.muted, p.track, p.text);
    div()
        .w(px(240.))
        .h_full()
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(4.))
        .px(px(16.))
        .pb(px(16.))
        .border_r_1()
        .border_color(p.line)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .px(px(6.))
                .pt(px(8.))
                .pb(px(24.))
                .child(draw::logo(p).size(px(40.)).flex_none())
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(22.))
                                .font_weight(FontWeight::EXTRA_BOLD)
                                .child("Blocky"),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(p.muted)
                                .child("Minecraft servers, made simple."),
                        ),
                ),
        )
        .children(Page::ALL.map(|page| {
            let active = page == view.page;
            let count = view.servers.len();
            div()
                .id(page.nav_id())
                .role(Role::Button)
                .test_support()
                .aria_label(page.title())
                .h(px(44.))
                .px(px(14.))
                .rounded(px(12.))
                .flex()
                .items_center()
                .gap(px(12.))
                .cursor_pointer()
                .text_size(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .when(active, |d| d.bg(p.accent).text_color(white()))
                .when(!active, |d| {
                    d.text_color(muted_color)
                        .hover(move |s| s.bg(track).text_color(text))
                })
                .child(Icon::new(page.icon()).size(px(18.)))
                .child(div().flex_1().child(page.title()))
                .when(page == Page::Servers && count > 0, |d| {
                    d.child(
                        div()
                            .id("servers-count")
                            .test_support()
                            .aria_label(count.to_string())
                            .size(px(22.))
                            .rounded_full()
                            .bg(track)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(11.))
                            .text_color(text)
                            .child(count.to_string()),
                    )
                })
                .on_click(cx.listener(move |this, _, _, cx| this.go(page, cx)))
        }))
        .child(div().flex_1())
        .child(pro_card(p))
        .child(
            div()
                .mt(px(16.))
                .px(px(6.))
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .text_size(px(12.))
                                .text_color(p.ok)
                                .child(div().size(px(8.)).rounded_full().bg(p.ok))
                                .child("Connected"),
                        )
                        .child(muted(concat!("v", env!("CARGO_PKG_VERSION")), p)),
                )
                .child(view.theme_toggle(p, dark, cx))
                .child(
                    button("network-status", "Network", p)
                        .size(px(32.))
                        .rounded_full()
                        .text_color(p.muted)
                        .child(Icon::new(IconName::Globe).size(px(16.))),
                )
                .child(
                    button("community", "Community", p)
                        .size(px(32.))
                        .rounded_full()
                        .text_color(p.muted)
                        .child(Icon::new(IconName::MessageCircle).size(px(16.))),
                ),
        )
}

fn pro_card(p: &Palette) -> ObservedElement<Stateful<Div>> {
    div()
        .id("pro")
        .test_support()
        .p(px(16.))
        .rounded(px(16.))
        .border_1()
        .border_color(p.line)
        .bg(linear_gradient(
            160.,
            linear_color_stop(p.accent.opacity(0.28), 0.),
            linear_color_stop(p.tile, 1.),
        ))
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(icon(IconName::Crown, 22., p.strong))
        .child(
            div()
                .font_weight(FontWeight::EXTRA_BOLD)
                .child("Blocky Pro"),
        )
        .child(muted("Unlock advanced features for your servers.", p).text_size(px(12.)))
        .child(
            div().pt(px(6.)).flex().child(
                div()
                    .id("upgrade")
                    .role(Role::Button)
                    .test_support()
                    .aria_label("Upgrade")
                    .cursor_pointer()
                    .hover(|s| s.opacity(0.85))
                    .h(px(34.))
                    .px(px(14.))
                    .rounded(px(10.))
                    .bg(p.accent)
                    .text_color(white())
                    .text_size(px(13.))
                    .font_weight(FontWeight::BOLD)
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child("Upgrade")
                    .child(Icon::new(IconName::ArrowRight).size(px(14.))),
            ),
        )
}

fn topbar(p: &Palette) -> Div {
    div()
        .h(px(60.))
        .flex_none()
        .px(px(20.))
        .flex()
        .items_center()
        .gap(px(16.))
        .child(
            button("search", "Search", p)
                .w(px(520.))
                .h(px(42.))
                .px(px(14.))
                .justify_start()
                .gap(px(10.))
                .rounded(px(12.))
                .bg(p.tile)
                .border_1()
                .border_color(p.line)
                .child(icon(IconName::Search, 18., p.muted))
                .child(muted("Search servers, plugins, files...", p).text_size(px(14.)))
                .child(muted("(Ctrl + K)", p).text_size(px(12.))),
        )
        .child(div().flex_1())
        .child(
            button("notifications", "Notifications", p)
                .relative()
                .size(px(40.))
                .rounded_full()
                .child(icon(IconName::Bell, 20., p.text))
                .child(
                    div()
                        .absolute()
                        .top(px(8.))
                        .right(px(9.))
                        .size(px(8.))
                        .rounded_full()
                        .bg(rgb(0xEF4444)),
                ),
        )
        .child(
            button("account", "SteveAdmin", p)
                .h(px(44.))
                .pl(px(4.))
                .pr(px(10.))
                .gap(px(10.))
                .rounded_full()
                .child(
                    div()
                        .size(px(36.))
                        .rounded_full()
                        .bg(p.accent)
                        .text_color(white())
                        .text_size(px(13.))
                        .font_weight(FontWeight::BOLD)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child("SA"),
                )
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(FontWeight::BOLD)
                        .child("SteveAdmin"),
                )
                .child(icon(IconName::ChevronDown, 16., p.muted)),
        )
}

pub fn dashboard(view: &Blocky, p: &Palette, cx: &mut Context<Blocky>) -> Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .gap(px(16.))
        .px(px(20.))
        .pb(px(20.))
        .child(hero(view, p, cx))
        .child(stats(p))
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .gap(px(16.))
                .child(servers("nest-servers", "Your Servers", view, 3, p, cx).w(relative(0.42)))
                .child(console(view, p, cx).flex_1()),
        )
        .child(
            div()
                .h(px(150.))
                .flex_none()
                .flex()
                .gap(px(16.))
                .child(quick_actions(p, cx).w(relative(0.36)))
                .child(performance(p).flex_1())
                .child(activity(p, cx).w(relative(0.3))),
        )
}

fn hero(view: &Blocky, p: &Palette, cx: &mut Context<Blocky>) -> ObservedElement<Stateful<Div>> {
    let action = |id: &'static str, label: &'static str, glyph: IconName| {
        button(id, label, p)
            .h(px(44.))
            .px(px(18.))
            .gap(px(10.))
            .rounded(px(12.))
            .bg(p.track)
            .border_1()
            .border_color(p.line)
            .font_weight(FontWeight::SEMIBOLD)
            .child(Icon::new(glyph).size(px(18.)))
            .child(label)
    };
    let stat = |glyph: IconName, label: &'static str, value: &'static str| {
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .child(icon(glyph, 22., p.strong))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(muted(label, p).text_size(px(12.)))
                    .child(div().font_weight(FontWeight::BOLD).child(value)),
            )
    };
    let first = view.selected_server();
    let (name, subtitle) = match first {
        Some(server) => (
            server.name.clone(),
            format!("{} · {}", server_kind(server), server_memory(server)),
        ),
        None => (
            "Welcome to Blocky".to_string(),
            "Create your first server to get started.".to_string(),
        ),
    };
    let status = first.map(|server| server_status(server.status, p));
    div()
        .id("hero")
        .test_support()
        .h(px(240.))
        .flex_none()
        .relative()
        .rounded(px(20.))
        .overflow_hidden()
        .border_1()
        .border_color(p.line)
        .bg(p.tile)
        .child(
            img(HERO.clone())
                .absolute()
                .top_0()
                .right_0()
                .h_full()
                .w(relative(0.66))
                .object_fit(ObjectFit::Cover),
        )
        .child(div().absolute().inset_0().bg(linear_gradient(
            90.,
            linear_color_stop(p.tile, 0.34),
            linear_color_stop(p.tile.opacity(0.), 0.62),
        )))
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .bottom_0()
                .p(px(28.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .children(status.map(|(label, color)| {
                    div()
                        .id("hero-status")
                        .test_support()
                        .aria_label(label)
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_size(px(15.))
                        .child(div().size(px(10.)).rounded_full().bg(color))
                        .child(name.clone())
                        .child(div().text_color(p.muted).child("·"))
                        .child(div().text_color(color).child(label))
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(14.))
                        .child(
                            div()
                                .id("hero-name")
                                .test_support()
                                .aria_label(name.clone())
                                .text_size(px(44.))
                                .line_height(px(52.))
                                .font_weight(FontWeight::EXTRA_BOLD)
                                .child(name),
                        )
                        .child(icon(IconName::Pencil, 20., p.muted)),
                )
                .child(muted(subtitle, p).text_size(px(17.)))
                .child(
                    div()
                        .mt_auto()
                        .flex()
                        .gap(px(12.))
                        .child(
                            div()
                                .id("hero-console")
                                .role(Role::Button)
                                .test_support()
                                .aria_label("Console")
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .h(px(44.))
                                .px(px(20.))
                                .gap(px(10.))
                                .rounded(px(12.))
                                .bg(p.accent)
                                .text_color(white())
                                .font_weight(FontWeight::BOLD)
                                .hover(|s| s.opacity(0.88))
                                .child(Icon::new(IconName::SquareTerminal).size(px(18.)))
                                .child("Console")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.tab = Tab::Console;
                                    cx.notify();
                                })),
                        )
                        .children(first.map(|server| {
                            let (label, glyph) = power(view, server);
                            let target = server.name.clone();
                            action("hero-power", label, glyph).on_click(
                                cx.listener(move |this, _, _, cx| this.toggle_power(&target, cx)),
                            )
                        }))
                        .children(
                            first
                                .filter(|server| {
                                    view.is_running(&server.name)
                                        && server.status != ServerStatus::Stopping
                                })
                                .map(|server| {
                                    let target = server.name.clone();
                                    action("hero-restart", "Restart", IconName::RotateCw).on_click(
                                        cx.listener(move |this, _, _, cx| {
                                            this.restart(&target, cx)
                                        }),
                                    )
                                }),
                        )
                        .child(
                            action("hero-manage", "Manage", IconName::Settings).on_click(
                                cx.listener(|this, _, window, cx| this.open_editor(window, cx)),
                            ),
                        )
                        .child(
                            action("hero-more", "More", IconName::Package)
                                .child(Icon::new(IconName::ChevronDown).size(px(16.))),
                        ),
                ),
        )
        .child(
            div()
                .absolute()
                .top(px(16.))
                .right(px(16.))
                .bottom(px(16.))
                .w(px(200.))
                .p(px(16.))
                .rounded(px(16.))
                .bg(p.bg.opacity(0.78))
                .border_1()
                .border_color(p.line)
                .flex()
                .flex_col()
                .justify_between()
                .child(stat(IconName::Users, "Players", "7 / 50"))
                .child(stat(IconName::MemoryStick, "RAM", "4.2 / 6 GB"))
                .child(stat(IconName::Activity, "CPU", "28%"))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .child(stat(IconName::Zap, "TPS", "19.8"))
                        .child(draw::spark(&TPS, p.strong).flex_1().h(px(26.))),
                ),
        )
}

fn stats(p: &Palette) -> Div {
    let card = |id: &'static str, glyph: IconName, label: &'static str, value: &'static str| {
        div()
            .id(id)
            .test_support()
            .h(px(80.))
            .px(px(16.))
            .rounded(px(18.))
            .bg(p.tile)
            .border_1()
            .border_color(p.line)
            .flex()
            .items_center()
            .gap(px(14.))
            .child(
                div()
                    .size(px(44.))
                    .flex_none()
                    .rounded(px(12.))
                    .bg(p.accent.opacity(0.18))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(glyph, 22., p.strong)),
            )
            .child(
                div().flex().flex_col().child(muted(label, p)).child(
                    div()
                        .text_size(px(20.))
                        .font_weight(FontWeight::EXTRA_BOLD)
                        .child(value),
                ),
            )
            .child(div().flex_1())
    };
    let bars = div()
        .h(px(32.))
        .flex()
        .items_end()
        .gap(px(3.))
        .children(PLAYERS.iter().map(|v| {
            div()
                .w(px(5.))
                .h(relative(v / 7.0))
                .rounded(px(2.))
                .bg(p.ok)
        }));
    div()
        .flex_none()
        .grid()
        .grid_cols(4)
        .gap(px(16.))
        .child(
            card(
                "stat-uptime",
                IconName::Activity,
                "Server Uptime",
                "3d 12h 24m",
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .text_size(px(13.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(p.ok)
                    .child(Icon::new(IconName::ArrowUp).size(px(14.)))
                    .child("+2h"),
            ),
        )
        .child(
            card("stat-memory", IconName::MemoryStick, "Memory Usage", "70%").child(
                div()
                    .w(px(110.))
                    .h(px(6.))
                    .rounded_full()
                    .bg(p.track)
                    .child(div().h_full().w(relative(0.7)).rounded_full().bg(p.strong)),
            ),
        )
        .child(
            card("stat-cpu", IconName::Cpu, "CPU Usage", "28%")
                .child(draw::spark(&CPU, p.ok).w(px(110.)).h(px(30.))),
        )
        .child(card("stat-players", IconName::Users, "Online Players", "7 / 50").child(bars))
}

fn power(view: &Blocky, server: &MinecraftServer) -> (&'static str, IconName) {
    match (view.is_running(&server.name), server.status) {
        (true, ServerStatus::Stopping) => ("Kill", IconName::OctagonX),
        (true, _) => ("Stop", IconName::Square),
        (false, _) => ("Start", IconName::Play),
    }
}

fn thumb(server_type: ServerType) -> Arc<Image> {
    THUMBS[match server_type {
        ServerType::Paper | ServerType::Purpur => 0,
        ServerType::Fabric | ServerType::Forge | ServerType::NeoForge => 1,
        ServerType::Vanilla => 2,
    }]
    .clone()
}

pub fn servers_page(view: &Blocky, p: &Palette, cx: &mut Context<Blocky>) -> Div {
    div()
        .size_full()
        .px(px(20.))
        .pb(px(20.))
        .child(servers("servers-page", "Servers", view, usize::MAX, p, cx).size_full())
}

fn servers(
    id: &'static str,
    heading: &'static str,
    view: &Blocky,
    limit: usize,
    p: &Palette,
    cx: &mut Context<Blocky>,
) -> ObservedElement<Stateful<Div>> {
    let track = p.track;
    let small = |id: String, glyph: IconName, label: &'static str| {
        div()
            .id(SharedString::from(id))
            .role(Role::Button)
            .test_support()
            .aria_label(label)
            .size(px(32.))
            .flex_none()
            .rounded(px(10.))
            .bg(track)
            .cursor_pointer()
            .hover(|s| s.opacity(0.8))
            .flex()
            .items_center()
            .justify_center()
            .child(Icon::new(glyph).size(px(16.)))
    };
    let empty = view.servers.is_empty().then(|| {
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(12.))
            .child(muted("No servers yet", p).text_size(px(15.)))
            .child(
                button("create-server-empty", "Create server", p)
                    .h(px(40.))
                    .px(px(18.))
                    .gap(px(8.))
                    .rounded(px(12.))
                    .bg(p.accent)
                    .text_color(white())
                    .font_weight(FontWeight::BOLD)
                    .child(Icon::new(IconName::Plus).size(px(16.)))
                    .child("Create server")
                    .on_click(cx.listener(|this, _, window, cx| this.open_wizard(window, cx))),
            )
    });
    panel(id, p)
        .child(
            div()
                .flex()
                .items_center()
                .child(title(heading).flex_1())
                .child(link("servers-view-all", "View all", p)),
        )
        .children(empty)
        .child(
            div().flex().flex_col().gap(px(8.)).children(
                view.servers
                    .iter()
                    .take(limit)
                    .enumerate()
                    .map(|(i, server)| {
                        let (status, color) = server_status(server.status, p);
                        let selected = view
                            .selected_server()
                            .is_some_and(|chosen| chosen.name == server.name);
                        let (power_label, power_glyph) = power(view, server);
                        let (target, picked) = (server.name.clone(), server.name.clone());
                        div()
                            .id(SharedString::from(format!("nest-server-{i}")))
                            .test_support()
                            .aria_label(server.name.clone())
                            .h(px(60.))
                            .pl(px(10.))
                            .pr(px(8.))
                            .rounded(px(12.))
                            .border_l_4()
                            .border_color(color)
                            .when(selected, |d| d.bg(track.opacity(0.7)))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| this.select(&picked, cx)))
                            .hover(move |s| s.bg(track.opacity(0.7)))
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(
                                img(thumb(server.server_type))
                                    .w(px(64.))
                                    .h(px(44.))
                                    .flex_none()
                                    .rounded(px(8.))
                                    .object_fit(ObjectFit::Cover),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.))
                                            .child(div().size(px(8.)).rounded_full().bg(color))
                                            .child(
                                                div()
                                                    .text_size(px(14.))
                                                    .font_weight(FontWeight::BOLD)
                                                    .child(server.name.clone()),
                                            ),
                                    )
                                    .child(
                                        muted(
                                            format!(
                                                "{} · {}",
                                                server_kind(server),
                                                server_memory(server)
                                            ),
                                            p,
                                        )
                                        .text_size(px(12.)),
                                    ),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("status-{i}")))
                                    .test_support()
                                    .aria_label(status)
                                    .px(px(10.))
                                    .py(px(3.))
                                    .rounded_full()
                                    .bg(color.opacity(0.16))
                                    .text_color(color)
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::BOLD)
                                    .child(status),
                            )
                            .child(
                                small(format!("start-{i}"), power_glyph, power_label).on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.toggle_power(&target, cx);
                                    }),
                                ),
                            )
                            .child(small(format!("more-{i}"), IconName::Ellipsis, "More"))
                    }),
            ),
        )
}

fn console(view: &Blocky, p: &Palette, cx: &mut Context<Blocky>) -> ObservedElement<Stateful<Div>> {
    let (muted_color, text, track, accent) = (p.muted, p.text, p.track, p.accent);
    let tabs = div().flex().gap(px(4.)).children(Tab::ALL.map(|tab| {
        let on = view.tab == tab;
        div()
            .id(tab.tab_id())
            .role(Role::Button)
            .test_support()
            .aria_label(tab.title())
            .h(px(38.))
            .px(px(14.))
            .rounded(px(10.))
            .flex()
            .items_center()
            .gap(px(8.))
            .cursor_pointer()
            .text_size(px(14.))
            .font_weight(FontWeight::SEMIBOLD)
            .when(on, |d| d.bg(accent).text_color(white()))
            .when(!on, |d| {
                d.text_color(muted_color)
                    .hover(move |s| s.bg(track).text_color(text))
            })
            .child(
                Icon::new(match tab {
                    Tab::Console => IconName::SquareTerminal,
                    Tab::Files => IconName::File,
                    Tab::Plugins => IconName::Puzzle,
                    Tab::Settings => IconName::Settings,
                    Tab::Backups => IconName::DatabaseBackup,
                })
                .size(px(16.)),
            )
            .child(tab.title())
            .on_click(cx.listener(move |this, _, _, cx| {
                this.tab = tab;
                cx.notify();
            }))
    }));
    let body = if view.tab == Tab::Console {
        console_log(view, p, cx).into_any_element()
    } else {
        div()
            .id("tab-rows")
            .test_support()
            .flex()
            .flex_col()
            .children(tab_rows(view.tab).iter().map(|(name, value)| {
                div()
                    .flex()
                    .items_center()
                    .py(px(10.))
                    .border_b_1()
                    .border_color(p.line)
                    .text_size(px(14.))
                    .child(
                        div()
                            .flex_1()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(*name),
                    )
                    .child(muted(*value, p))
            }))
            .into_any_element()
    };
    panel("console", p).p(px(10.)).child(tabs).child(
        div()
            .flex_1()
            .min_h_0()
            .px(px(6.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(body),
    )
}

fn console_log(view: &Blocky, p: &Palette, cx: &mut Context<Blocky>) -> Div {
    let mono = cx.theme().mono_font_family.clone();
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(
            div()
                .flex_1()
                .min_h_0()
                .relative()
                .child(
                    div()
                        .id("console-log")
                        .test_support()
                        .size_full()
                        .overflow_hidden()
                        .pr(px(36.))
                        .flex()
                        .flex_col()
                        .justify_end()
                        .gap(px(4.))
                        .font_family(mono)
                        .text_size(px(12.))
                        .children(view.log().map(|line| {
                            let color = if line.starts_with('>') {
                                p.strong
                            } else if line.starts_with('!') || line.contains("joined the game") {
                                p.warn
                            } else {
                                p.muted
                            };
                            div().text_color(color).child(line.clone())
                        })),
                )
                .child(
                    button("copy-log", "Copy console", p)
                        .absolute()
                        .top_0()
                        .right_0()
                        .size(px(30.))
                        .rounded(px(8.))
                        .text_color(p.muted)
                        .child(Icon::new(IconName::Copy).size(px(16.)))
                        .on_click(cx.listener(|this, _, _, cx| {
                            let text = this
                                .log()
                                .map(|line| line.as_ref())
                                .collect::<Vec<_>>()
                                .join("\n");
                            cx.write_to_clipboard(ClipboardItem::new_string(text));
                        })),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(
                    div()
                        .id("console-input")
                        .test_support()
                        .flex_1()
                        .child(Input::new(&view.command).aria_label("Console command")),
                )
                .child(
                    div()
                        .id("console-send")
                        .role(Role::Button)
                        .test_support()
                        .aria_label("Send command")
                        .size(px(40.))
                        .flex_none()
                        .rounded(px(12.))
                        .bg(p.accent)
                        .text_color(white())
                        .cursor_pointer()
                        .hover(|s| s.opacity(0.85))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(Icon::new(IconName::ArrowRight).size(px(18.)))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.send_command(window, cx);
                        })),
                ),
        )
}

fn quick_actions(p: &Palette, cx: &mut Context<Blocky>) -> ObservedElement<Stateful<Div>> {
    let action = |id: &'static str, glyph: IconName, label: &'static str, page: Option<Page>| {
        button(id, label, p)
            .flex_1()
            .h_full()
            .flex_col()
            .gap(px(8.))
            .rounded(px(14.))
            .bg(p.track.opacity(0.6))
            .text_size(px(13.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(icon(glyph, 26., p.strong))
            .child(label)
            .on_click(cx.listener(move |this, _, window, cx| match page {
                Some(Page::Create) => this.open_wizard(window, cx),
                Some(page) => this.go(page, cx),
                None => {}
            }))
    };
    panel("quick-actions", p)
        .child(title("Quick Actions"))
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .gap(px(12.))
                .child(action(
                    "qa-create",
                    IconName::Box,
                    "Create Server",
                    Some(Page::Create),
                ))
                .child(action(
                    "qa-upload",
                    IconName::CloudUpload,
                    "Upload Plugin",
                    Some(Page::Plugins),
                ))
                .child(action(
                    "qa-files",
                    IconName::FolderOpen,
                    "Manage Files",
                    Some(Page::Files),
                )),
        )
}

fn performance(p: &Palette) -> ObservedElement<Stateful<Div>> {
    let legend = |color: Hsla, label: &'static str, value: &'static str| {
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(px(13.))
            .child(div().size(px(8.)).rounded_full().bg(color))
            .child(div().text_color(p.muted).child(label))
            .child(div().font_weight(FontWeight::BOLD).child(value))
    };
    panel("performance", p)
        .child(
            div()
                .flex()
                .items_center()
                .child(title("Server Performance").flex_1())
                .child(
                    button("performance-range", "Last 1h", p)
                        .h(px(28.))
                        .px(px(10.))
                        .gap(px(6.))
                        .rounded(px(8.))
                        .bg(p.track)
                        .text_size(px(12.))
                        .child("Last 1h")
                        .child(Icon::new(IconName::ChevronDown).size(px(14.))),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .gap(px(16.))
                .child(
                    div().flex_1().min_w_0().child(
                        AreaChart::new(PERFORMANCE.to_vec())
                            .x(|d| d.0)
                            .y(|d| d.1)
                            .stroke(p.strong)
                            .fill(linear_gradient(
                                180.,
                                linear_color_stop(p.accent.opacity(0.35), 0.),
                                linear_color_stop(p.accent.opacity(0.), 1.),
                            ))
                            .natural()
                            .grid(false)
                            .x_axis(false),
                    ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .justify_center()
                        .gap(px(10.))
                        .child(legend(rgb(0xEC4899).into(), "TPS", "19.8"))
                        .child(legend(p.ok, "RAM", "4.2 GB"))
                        .child(legend(rgb(0xA3E635).into(), "CPU", "28%")),
                ),
        )
}

fn activity(p: &Palette, cx: &mut Context<Blocky>) -> ObservedElement<Stateful<Div>> {
    panel("nest-activity", p)
        .child(
            div()
                .flex()
                .items_center()
                .child(title("Recent Activity").flex_1())
                .child(
                    link("activity-view-all", "View all", p)
                        .on_click(cx.listener(|this, _, _, cx| this.go(Page::Activity, cx))),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .children(ACTIVITY.iter().map(|(text, when, glyph, kind)| {
                    let color = match kind {
                        ActivityKind::Done => p.ok,
                        ActivityKind::Plugin => p.strong,
                        ActivityKind::Info => rgb(0x3B82F6).into(),
                    };
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .text_size(px(13.))
                        .child(icon(*glyph, 18., color))
                        .child(
                            div()
                                .flex_1()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(*text),
                        )
                        .child(muted(*when, p).text_size(px(12.)))
                })),
        )
}
