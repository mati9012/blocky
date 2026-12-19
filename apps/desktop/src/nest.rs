use std::sync::{Arc, LazyLock};

use gpui_kit::assets::IconName;
use gpui_kit::base::ObservedElement;
use gpui_kit::component::Icon;
use gpui_kit::{
    AnyElement, ClipboardItem, Context, Div, FontWeight, Hsla, Image, ImageFormat, ObjectFit,
    ParentElement, Role, SharedString, Stateful, Styled, TestSupportExt, div, img,
    linear_color_stop, linear_gradient, prelude::*, px, relative, white,
};

use blocky_core::{MinecraftServer, ServerStatus, ServerType};

use crate::{Blocky, Page, Palette, address, draw, server_kind, server_memory, server_status};

pub const COMMUNITY: &str = "https://github.com/mati9012/blocky";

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

fn primary(
    id: &'static str,
    label: &'static str,
    glyph: IconName,
    p: &Palette,
) -> ObservedElement<Stateful<Div>> {
    div()
        .id(id)
        .role(Role::Button)
        .test_support()
        .aria_label(label)
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .h(px(44.))
        .px(px(20.))
        .gap(px(10.))
        .rounded(px(12.))
        .bg(p.accent)
        .text_color(white())
        .font_weight(FontWeight::BOLD)
        .hover(|s| s.opacity(0.88))
        .child(Icon::new(glyph).size(px(18.)))
        .child(label)
}

fn page_title(text: impl Into<SharedString>) -> Div {
    div()
        .flex_1()
        .text_size(px(30.))
        .font_weight(FontWeight::EXTRA_BOLD)
        .child(text.into())
}

pub fn shell(
    view: &Blocky,
    page: Page,
    p: &Palette,
    dark: bool,
    content: AnyElement,
    cx: &mut Context<Blocky>,
) -> Div {
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .child(sidebar(view, page, p, dark, cx))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .pt(px(20.))
                .flex()
                .flex_col()
                .child(div().flex_1().min_h_0().child(content)),
        )
}

fn nav_item(
    id: &'static str,
    label: impl Into<SharedString>,
    glyph: IconName,
    active: bool,
    p: &Palette,
) -> ObservedElement<Stateful<Div>> {
    let (muted_color, track, text) = (p.muted, p.track, p.text);
    let label = label.into();
    div()
        .id(id)
        .role(Role::Button)
        .test_support()
        .aria_label(label.clone())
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
        .child(Icon::new(glyph).size(px(18.)))
        .child(div().flex_1().child(label))
}

fn sidebar(view: &Blocky, page: Page, p: &Palette, dark: bool, cx: &mut Context<Blocky>) -> Div {
    let header = div()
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
        );
    let server = view.selected_server().filter(|_| page.in_server());
    let identity = server.map(|server| {
        let (status, color) = server_status(server.status, p);
        div()
            .id("sidebar-server")
            .test_support()
            .aria_label(server.name.clone())
            .mt(px(8.))
            .mb(px(12.))
            .p(px(14.))
            .rounded(px(14.))
            .bg(p.tile)
            .border_1()
            .border_color(p.line)
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().size(px(8.)).rounded_full().bg(color))
                    .child(
                        div()
                            .font_weight(FontWeight::EXTRA_BOLD)
                            .child(server.name.clone()),
                    ),
            )
            .child(muted(format!("{} · {status}", server_kind(server)), p).text_size(px(12.)))
    });
    let back = server.map(|_| {
        nav_item("nav-back", "All servers", IconName::ArrowLeft, false, p)
            .on_click(cx.listener(|this, _, window, cx| this.go(Page::Home, window, cx)))
    });
    let pages = view.pages();
    let count = view.servers.len();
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
        .child(header)
        .child(view.search_button(p, true, cx))
        .children(back)
        .children(identity)
        .children(pages.iter().map(|&target| {
            nav_item(
                target.nav_id(),
                view.page_title(target),
                target.icon(),
                target == page,
                p,
            )
            .when(target == Page::Home && count > 0, |d| {
                d.child(
                    div()
                        .id("servers-count")
                        .test_support()
                        .aria_label(count.to_string())
                        .size(px(22.))
                        .rounded_full()
                        .bg(p.track)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(11.))
                        .text_color(p.text)
                        .child(count.to_string()),
                )
            })
            .on_click(cx.listener(move |this, _, window, cx| this.go(target, window, cx)))
        }))
        .child(div().flex_1())
        .child(
            div()
                .px(px(6.))
                .flex()
                .items_center()
                .gap(px(6.))
                .child(muted(concat!("v", env!("CARGO_PKG_VERSION")), p).flex_1())
                .child(view.bell(p, cx))
                .child(view.theme_toggle(p, dark, cx))
                .child(
                    button("community", "Community", p)
                        .size(px(32.))
                        .rounded_full()
                        .text_color(p.muted)
                        .child(Icon::new(IconName::MessageCircle).size(px(16.)))
                        .on_click(|_, _, cx| cx.open_url(COMMUNITY)),
                ),
        )
}

pub fn home(view: &Blocky, p: &Palette, cx: &mut Context<Blocky>) -> AnyElement {
    let online: Vec<&MinecraftServer> = view
        .servers
        .iter()
        .filter(|server| view.is_running(&server.name))
        .collect();
    let memory: u32 = online.iter().map(|server| server.memory_mb).sum();
    let summary = |id: &'static str, glyph: IconName, label: &'static str, value: String| {
        panel(id, p)
            .flex_1()
            .flex_row()
            .items_center()
            .gap(px(14.))
            .child(icon(glyph, 26., p.strong))
            .child(
                div().flex().flex_col().child(muted(label, p)).child(
                    div()
                        .id(SharedString::from(format!("{id}-value")))
                        .test_support()
                        .aria_label(value.clone())
                        .text_size(px(24.))
                        .font_weight(FontWeight::EXTRA_BOLD)
                        .child(value),
                ),
            )
    };
    div()
        .id("home-page")
        .size_full()
        .flex()
        .flex_col()
        .gap(px(16.))
        .px(px(20.))
        .pb(px(20.))
        .child(
            div().flex().items_center().child(page_title("Home")).child(
                primary("create-server", "New server", IconName::Plus, p)
                    .on_click(cx.listener(|this, _, window, cx| this.open_wizard(window, cx))),
            ),
        )
        .child(
            div()
                .flex()
                .gap(px(16.))
                .child(summary(
                    "summary-servers",
                    IconName::Server,
                    "Servers",
                    view.servers.len().to_string(),
                ))
                .child(summary(
                    "summary-online",
                    IconName::Play,
                    "Online",
                    online.len().to_string(),
                ))
                .child(summary(
                    "summary-players",
                    IconName::Users,
                    "Players",
                    crate::metrics::players_online(view).to_string(),
                ))
                .child(summary(
                    "summary-memory",
                    IconName::MemoryStick,
                    "Memory in use",
                    format!("{:.1} GB", memory as f32 / 1024.),
                )),
        )
        .child(crate::metrics::resources(view, p))
        .child(servers(view, p, cx).flex_1())
        .into_any_element()
}

fn servers(view: &Blocky, p: &Palette, cx: &mut Context<Blocky>) -> ObservedElement<Stateful<Div>> {
    let track = p.track;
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
                primary("create-server-empty", "Create server", IconName::Plus, p)
                    .on_click(cx.listener(|this, _, window, cx| this.open_wizard(window, cx))),
            )
    });
    panel("server-list", p)
        .child(title("Servers"))
        .children(empty)
        .child(
            div()
                .id("server-rows")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(8.))
                .children(view.servers.iter().enumerate().map(|(i, server)| {
                    let (status, color) = server_status(server.status, p);
                    let (power_label, power_glyph) = power(view, server);
                    let (target, picked) = (server.name.clone(), server.name.clone());
                    div()
                        .id(SharedString::from(format!("nest-server-{i}")))
                        .role(Role::Button)
                        .test_support()
                        .aria_label(server.name.clone())
                        .h(px(64.))
                        .flex_none()
                        .pl(px(10.))
                        .pr(px(8.))
                        .rounded(px(12.))
                        .border_l_4()
                        .border_color(color)
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| this.open_server(&picked, cx)))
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
                                        .text_size(px(15.))
                                        .font_weight(FontWeight::BOLD)
                                        .child(server.name.clone()),
                                )
                                .child(
                                    muted(
                                        format!(
                                            "{} · {} · port {}",
                                            server_kind(server),
                                            server_memory(server),
                                            server.port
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
                            button(
                                Box::leak(format!("start-{i}").into_boxed_str()),
                                power_label,
                                p,
                            )
                            .size(px(32.))
                            .flex_none()
                            .rounded(px(10.))
                            .bg(track)
                            .child(Icon::new(power_glyph).size(px(16.)))
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.toggle_power(&target, cx);
                                },
                            )),
                        )
                })),
        )
}

pub fn overview(view: &Blocky, p: &Palette, cx: &mut Context<Blocky>) -> AnyElement {
    let Some(server) = view.selected_server() else {
        return div().into_any_element();
    };
    let address = address(server);
    let copied = address.clone();
    let detail = |label: &'static str, value: String| {
        div()
            .flex()
            .items_center()
            .py(px(8.))
            .border_b_1()
            .border_color(p.line)
            .child(muted(label, p).flex_1())
            .child(div().font_weight(FontWeight::BOLD).child(value))
    };
    div()
        .id("overview-page")
        .size_full()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(16.))
        .px(px(20.))
        .pb(px(20.))
        .child(hero(view, server, p, cx))
        .child(crate::metrics::stats(view, p, cx))
        .child(
            div()
                .flex()
                .gap(px(16.))
                .child(
                    panel("connect", p)
                        .flex_1()
                        .child(title("Connect"))
                        .child(muted("Players join with this address in Minecraft", p))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(12.))
                                .child(
                                    div()
                                        .id("server-address")
                                        .test_support()
                                        .aria_label(address.clone())
                                        .flex_1()
                                        .px(px(16.))
                                        .py(px(12.))
                                        .rounded(px(12.))
                                        .bg(p.track)
                                        .text_size(px(17.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(address),
                                )
                                .child(
                                    primary(
                                        "copy-address",
                                        if view.copied { "Copied" } else { "Copy" },
                                        IconName::Copy,
                                        p,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                copied.clone(),
                                            ));
                                            this.copied = true;
                                            cx.notify();
                                        },
                                    )),
                                ),
                        ),
                )
                .child(
                    panel("details", p)
                        .flex_1()
                        .gap(px(0.))
                        .child(title("Details").pb(px(8.)))
                        .child(detail("Software", format!("{:?}", server.server_type)))
                        .child(detail("Minecraft", server.version.clone()))
                        .child(detail("Memory", server_memory(server)))
                        .child(detail("Port", server.port.to_string()))
                        .child(detail(
                            "Folder",
                            server.directory.join("server").display().to_string(),
                        )),
                ),
        )
        .into_any_element()
}

fn hero(
    view: &Blocky,
    server: &MinecraftServer,
    p: &Palette,
    cx: &mut Context<Blocky>,
) -> ObservedElement<Stateful<Div>> {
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
    let (label, color) = server_status(server.status, p);
    let (power_label, power_glyph) = power(view, server);
    let restartable = view.is_running(&server.name) && server.status != ServerStatus::Stopping;
    let (power_target, restart_target) = (server.name.clone(), server.name.clone());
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
                .child(
                    div()
                        .id("hero-status")
                        .test_support()
                        .aria_label(label)
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_size(px(15.))
                        .child(div().size(px(10.)).rounded_full().bg(color))
                        .child(div().text_color(color).child(label)),
                )
                .child(
                    div()
                        .id("hero-name")
                        .test_support()
                        .aria_label(server.name.clone())
                        .text_size(px(44.))
                        .line_height(px(52.))
                        .font_weight(FontWeight::EXTRA_BOLD)
                        .child(server.name.clone()),
                )
                .child(
                    muted(
                        format!("{} · {}", server_kind(server), server_memory(server)),
                        p,
                    )
                    .text_size(px(17.)),
                )
                .child(
                    div()
                        .mt_auto()
                        .flex()
                        .gap(px(12.))
                        .child(primary("hero-power", power_label, power_glyph, p).on_click(
                            cx.listener(move |this, _, _, cx| this.toggle_power(&power_target, cx)),
                        ))
                        .when(restartable, |row| {
                            row.child(
                                action("hero-restart", "Restart", IconName::RotateCw).on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        this.restart(&restart_target, cx)
                                    }),
                                ),
                            )
                        })
                        .child(
                            action("hero-console", "Console", IconName::SquareTerminal).on_click(
                                cx.listener(|this, _, window, cx| {
                                    this.go(Page::Console, window, cx)
                                }),
                            ),
                        )
                        .child(
                            action("hero-manage", "Settings", IconName::Settings).on_click(
                                cx.listener(|this, _, window, cx| {
                                    this.go(Page::Properties, window, cx)
                                }),
                            ),
                        ),
                ),
        )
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
