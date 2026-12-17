use gpui_kit::assets::IconName;
use gpui_kit::base::ObservedElement;
use gpui_kit::component::Icon;
use gpui_kit::{
    AnyElement, ClipboardItem, Context, Div, FontWeight, IntoElement, ParentElement, Role,
    SharedString, Stateful, Styled, TestSupportExt, div, prelude::*, px,
};

use blocky_core::ServerStatus;

use crate::{Blocky, Page, Palette, address, server_kind, server_memory, server_status};

fn tile(id: &'static str, p: &Palette) -> ObservedElement<Stateful<Div>> {
    let hover = p.muted.opacity(0.45);
    div()
        .id(id)
        .test_support()
        .relative()
        .min_w_0()
        .min_h_0()
        .overflow_hidden()
        .p(px(18.))
        .rounded(px(24.))
        .bg(p.tile)
        .border_1()
        .border_color(p.line)
        .hover(move |s| s.border_color(hover))
        .flex()
        .flex_col()
        .gap(px(12.))
}

fn row(id: String, p: &Palette) -> ObservedElement<Stateful<Div>> {
    let hover = p.track.opacity(0.6);
    div()
        .id(SharedString::from(id))
        .test_support()
        .flex()
        .items_center()
        .gap(px(14.))
        .py(px(5.))
        .border_t_1()
        .border_color(p.line)
        .hover(move |s| s.bg(hover))
}

fn button_hover(s: gpui_kit::StyleRefinement) -> gpui_kit::StyleRefinement {
    s.opacity(0.85)
}

fn heading(kick: Option<SharedString>, title: &'static str, p: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .children(kick.map(|k| div().text_size(px(13.)).text_color(p.muted).child(k)))
        .child(
            div()
                .text_size(px(22.))
                .font_weight(FontWeight::EXTRA_BOLD)
                .child(title),
        )
}

fn big(value: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(40.))
        .line_height(px(44.))
        .font_weight(FontWeight::EXTRA_BOLD)
        .child(value.into())
}

fn muted(text: impl Into<SharedString>, p: &Palette) -> Div {
    div()
        .text_size(px(13.))
        .text_color(p.muted)
        .child(text.into())
}

fn pill_button(
    id: impl Into<SharedString>,
    label: &'static str,
    p: &Palette,
) -> ObservedElement<Stateful<Div>> {
    div()
        .id(id.into())
        .role(Role::Button)
        .test_support()
        .aria_label(label)
        .cursor_pointer()
        .hover(button_hover)
        .h(px(44.))
        .px(px(20.))
        .rounded_full()
        .bg(p.text)
        .text_color(p.bg)
        .font_weight(FontWeight::BOLD)
        .flex()
        .items_center()
        .child(label)
}

fn header(title: impl Into<SharedString>) -> Div {
    div().flex().items_center().gap(px(16.)).child(
        div()
            .flex_1()
            .text_size(px(30.))
            .font_weight(FontWeight::EXTRA_BOLD)
            .child(title.into()),
    )
}

fn power_label(view: &Blocky, name: &str, status: ServerStatus) -> &'static str {
    match (view.is_running(name), status) {
        (true, ServerStatus::Stopping) => "Kill",
        (true, _) => "Stop",
        (false, _) => "Start",
    }
}

pub fn home(view: &Blocky, p: &Palette, cx: &mut Context<Blocky>) -> AnyElement {
    let online = view
        .servers
        .iter()
        .filter(|server| view.is_running(&server.name));
    let memory: u32 = online.clone().map(|server| server.memory_mb).sum();
    let count = online.count();
    let figure = |id: &'static str, label: &'static str, value: String| {
        tile(id, p).child(muted(label, p)).child(
            big(value.clone())
                .id(SharedString::from(format!("{id}-value")))
                .test_support()
                .aria_label(value),
        )
    };
    let track = p.track;
    div()
        .id("home-page")
        .flex_1()
        .h_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(20.))
        .p(px(28.))
        .child(
            header("Home").child(
                pill_button("create-server", "+ New server", p)
                    .on_click(cx.listener(|this, _, window, cx| this.open_wizard(window, cx))),
            ),
        )
        .child(
            div()
                .grid()
                .grid_cols(4)
                .gap(px(16.))
                .child(figure(
                    "summary-servers",
                    "Servers",
                    view.servers.len().to_string(),
                ))
                .child(figure("summary-online", "Online", count.to_string()))
                .child(figure(
                    "summary-players",
                    "Players",
                    crate::metrics::players_online(view).to_string(),
                ))
                .child(figure(
                    "summary-memory",
                    "Memory in use",
                    format!("{:.1} GB", memory as f32 / 1024.),
                )),
        )
        .child(crate::metrics::resources(view, p))
        .child(
            tile("server-list", p)
                .flex_1()
                .child(heading(None, "Servers", p))
                .when(view.servers.is_empty(), |tile| {
                    tile.child(muted("No servers yet", p).text_size(px(14.)))
                        .child(div().flex().child(
                            pill_button("create-server-empty", "Create server", p).on_click(
                                cx.listener(|this, _, window, cx| this.open_wizard(window, cx)),
                            ),
                        ))
                })
                .child(
                    div()
                        .id("server-rows")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .children(view.servers.iter().enumerate().map(|(i, server)| {
                            let (status, color) = server_status(server.status, p);
                            let (picked, target) = (server.name.clone(), server.name.clone());
                            row(format!("server-{i}"), p)
                                .role(Role::Button)
                                .aria_label(server.name.clone())
                                .cursor_pointer()
                                .py(px(10.))
                                .on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        this.open_server(&picked, cx)
                                    }),
                                )
                                .child(div().size(px(10.)).rounded_full().bg(color))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .gap(px(6.))
                                        .text_size(px(14.))
                                        .child(
                                            div()
                                                .font_weight(FontWeight::BOLD)
                                                .child(server.name.clone()),
                                        )
                                        .child(
                                            div()
                                                .text_color(p.muted)
                                                .child(format!("· {}", server_kind(server))),
                                        ),
                                )
                                .child(muted(server_memory(server), p).w(px(88.)))
                                .child(
                                    div()
                                        .id(SharedString::from(format!("status-{i}")))
                                        .test_support()
                                        .aria_label(status)
                                        .w(px(96.))
                                        .py(px(2.))
                                        .rounded_full()
                                        .border_1()
                                        .border_color(p.line)
                                        .flex()
                                        .justify_center()
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(color)
                                        .child(status),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("start-{i}")))
                                        .role(Role::Button)
                                        .test_support()
                                        .aria_label(power_label(view, &server.name, server.status))
                                        .px(px(14.))
                                        .py(px(4.))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(track)
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::BOLD)
                                        .child(power_label(view, &server.name, server.status))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.toggle_power(&target, cx);
                                        })),
                                )
                        })),
                ),
        )
        .into_any_element()
}

pub fn overview(view: &Blocky, p: &Palette, cx: &mut Context<Blocky>) -> AnyElement {
    let Some(server) = view.selected_server() else {
        return div().into_any_element();
    };
    let (status, color) = server_status(server.status, p);
    let address = address(server);
    let copied = address.clone();
    let (power_target, restart_target) = (server.name.clone(), server.name.clone());
    let restartable = view.is_running(&server.name) && server.status != ServerStatus::Stopping;
    let detail = |label: &'static str, value: String| {
        div()
            .flex()
            .gap(px(4.))
            .text_size(px(14.))
            .child(div().w(px(110.)).text_color(p.muted).child(label))
            .child(div().font_weight(FontWeight::BOLD).child(value))
    };
    div()
        .id("overview-page")
        .flex_1()
        .h_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(20.))
        .p(px(28.))
        .child(
            header(server.name.clone())
                .child(
                    div()
                        .id("hero-status")
                        .test_support()
                        .aria_label(status)
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_color(color)
                        .font_weight(FontWeight::BOLD)
                        .child(div().size(px(10.)).rounded_full().bg(color))
                        .child(status),
                )
                .when(restartable, |row| {
                    row.child(
                        pill_button("hero-restart", "Restart", p)
                            .bg(p.track)
                            .text_color(p.text)
                            .on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.restart(&restart_target, cx)
                                }),
                            ),
                    )
                })
                .child(
                    pill_button(
                        "hero-power",
                        power_label(view, &server.name, server.status),
                        p,
                    )
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.toggle_power(&power_target, cx)),
                    ),
                ),
        )
        .child(crate::metrics::stats(view, p, cx))
        .child(
            div()
                .grid()
                .grid_cols(2)
                .gap(px(16.))
                .child(
                    tile("connect", p)
                        .child(heading(Some(server.name.clone().into()), "Connect", p))
                        .child(
                            div()
                                .mt_auto()
                                .flex()
                                .items_center()
                                .gap(px(12.))
                                .child(
                                    div()
                                        .id("server-address")
                                        .test_support()
                                        .aria_label(address.clone())
                                        .flex_1()
                                        .px(px(18.))
                                        .py(px(14.))
                                        .rounded(px(16.))
                                        .bg(p.track)
                                        .text_size(px(18.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(address),
                                )
                                .child(
                                    pill_button(
                                        "copy-address",
                                        if view.copied { "Copied" } else { "Copy" },
                                        p,
                                    )
                                    .bg(p.accent)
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
                    tile("details", p)
                        .child(heading(None, "Details", p))
                        .child(detail("Software", format!("{:?}", server.server_type)))
                        .child(detail("Minecraft", server.version.clone()))
                        .child(detail("Memory", server_memory(server)))
                        .child(detail("Port", server.port.to_string())),
                ),
        )
        .child(div().flex().gap(px(12.)).children(
            [Page::Console, Page::Files, Page::Logs, Page::Properties].map(|page| {
                pill_button(format!("open-{}", page.nav_id()), page.title(), p)
                    .bg(p.track)
                    .text_color(p.text)
                    .gap(px(8.))
                    .child(Icon::new(IconName::ArrowRight).size(px(14.)))
                    .on_click(cx.listener(move |this, _, window, cx| this.go(page, window, cx)))
            }),
        ))
        .into_any_element()
}
