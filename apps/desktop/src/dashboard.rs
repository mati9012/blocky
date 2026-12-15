use gpui_kit::component::chart::AreaChart;
use gpui_kit::{
    ClipboardItem, Context, Div, FontWeight, Hsla, IntoElement, ParentElement, Role, SharedString,
    Stateful, Styled, TestSupportExt, div, linear_color_stop, linear_gradient, prelude::*, px,
    relative,
};

use crate::{Blocky, Palette, Range, draw, server_kind, server_memory, server_status};
use gpui_kit::base::ObservedElement;

pub const ADDRESS: &str = "203.0.113.24:25565";

const DAY: [(&str, f64); 24] = [
    ("00", 3.0),
    ("01", 2.0),
    ("02", 2.0),
    ("03", 1.0),
    ("04", 1.0),
    ("05", 1.0),
    ("06", 2.0),
    ("07", 3.0),
    ("08", 4.0),
    ("09", 5.0),
    ("10", 6.0),
    ("11", 6.0),
    ("12", 7.0),
    ("13", 8.0),
    ("14", 7.0),
    ("15", 8.0),
    ("16", 9.0),
    ("17", 10.0),
    ("18", 11.0),
    ("19", 12.0),
    ("20", 11.0),
    ("21", 9.0),
    ("22", 8.0),
    ("23", 7.0),
];

const WEEK: [(&str, f64); 7] = [
    ("Mon", 18.0),
    ("Tue", 22.0),
    ("Wed", 19.0),
    ("Thu", 25.0),
    ("Fri", 31.0),
    ("Sat", 38.0),
    ("Sun", 34.0),
];

const UPTIME: [(&str, f32); 7] = [
    ("M", 100.0),
    ("T", 100.0),
    ("W", 99.2),
    ("T", 100.0),
    ("F", 97.6),
    ("S", 100.0),
    ("S", 98.8),
];

const TPS: [f32; 11] = [
    19.7, 19.8, 19.6, 19.9, 19.8, 19.2, 19.7, 19.9, 19.8, 19.9, 19.8,
];

const MEMORY: [(&str, f32, f32); 3] = [
    ("Survival", 4.2, 6.0),
    ("Modded", 1.2, 10.0),
    ("Creative", 0.0, 4.0),
];

const DISK: [(&str, f32); 4] = [
    ("Survival", 6.2),
    ("Modded", 9.8),
    ("Creative", 1.4),
    ("Logs", 0.6),
];

const ACTIVITY: [(&str, &str, &str); 3] = [
    ("Backup finished", "Survival SMP", "2 min ago"),
    ("EssentialsX installed", "Survival SMP", "5 min ago"),
    ("Server restarted", "by SteveAdmin", "12 min ago"),
];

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

fn players(view: &Blocky, p: &Palette, cx: &mut Context<Blocky>) -> ObservedElement<Stateful<Div>> {
    let data: Vec<(&'static str, f64)> = match view.range {
        Range::Day => DAY.to_vec(),
        Range::Week => WEEK.to_vec(),
    };
    let now = data.last().map_or(0.0, |d| d.1);
    let peak = data.iter().fold(0.0_f64, |m, d| m.max(d.1));
    let peak_at =
        data.iter().position(|d| d.1 == peak).unwrap_or(0) as f32 / (data.len() - 1) as f32;
    let text = p.text;
    let range_button = |id: &'static str, label: &'static str, range: Range| {
        let on = view.range == range;
        div()
            .id(id)
            .role(Role::Button)
            .test_support()
            .aria_label(label)
            .h(px(36.))
            .px(px(14.))
            .rounded_full()
            .flex()
            .items_center()
            .cursor_pointer()
            .text_size(px(13.))
            .font_weight(FontWeight::BOLD)
            .when(on, |d| d.bg(p.text).text_color(p.bg))
            .when(!on, |d| {
                d.text_color(p.muted).hover(move |s| s.text_color(text))
            })
            .child(label)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.range = range;
                cx.notify();
            }))
    };
    tile("players", p)
        .col_span(2)
        .row_span(2)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .child(heading(None, "Players online", p).flex_1())
                .child(
                    div()
                        .flex()
                        .p(px(4.))
                        .rounded_full()
                        .bg(p.track)
                        .child(range_button("range-24h", "24h", Range::Day))
                        .child(range_button("range-7d", "7d", Range::Week)),
                ),
        )
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(px(10.))
                .child(big(format!("{now}")))
                .child(muted(format!("now · peak {peak}"), p)),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .relative()
                .child(
                    AreaChart::new(data)
                        .x(|d| d.0)
                        .y(|d| d.1)
                        .stroke(p.accent)
                        .fill(linear_gradient(
                            180.,
                            linear_color_stop(p.accent.opacity(0.45), 0.),
                            linear_color_stop(p.accent.opacity(0.), 1.),
                        ))
                        .natural()
                        .grid(false)
                        .y_padding(PEAK_Y, 0.)
                        .tick_margin(if view.range == Range::Day { 4 } else { 1 }),
                )
                .child(peak_marker(peak, peak_at, p)),
        )
}

const PEAK_Y: f32 = 40.;

fn peak_marker(peak: f64, at: f32, p: &Palette) -> ObservedElement<Stateful<Div>> {
    let label = format!("Peak {peak}");
    div()
        .id("peak")
        .test_support()
        .aria_label(label.clone())
        .absolute()
        .top(px(PEAK_Y - 30.))
        .left(relative(at))
        .ml(px(-40.))
        .w(px(80.))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(4.))
        .child(
            div()
                .h(px(20.))
                .px(px(8.))
                .rounded_full()
                .bg(p.text)
                .text_color(p.bg)
                .text_size(px(12.))
                .font_weight(FontWeight::BOLD)
                .flex()
                .items_center()
                .child(label),
        )
        .child(
            div()
                .size(px(12.))
                .rounded_full()
                .bg(p.accent)
                .border_2()
                .border_color(p.tile),
        )
}

fn cpu(p: &Palette) -> ObservedElement<Stateful<Div>> {
    tile("cpu", p).child(
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .justify_between()
                    .child(heading(Some("All servers".into()), "CPU", p))
                    .child(big("31%")),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(draw::gauge(0.31, p)),
            ),
    )
}

fn uptime(p: &Palette) -> ObservedElement<Stateful<Div>> {
    let average = UPTIME.iter().map(|d| d.1).sum::<f32>() / UPTIME.len() as f32;
    tile("uptime", p)
        .child(
            div()
                .flex()
                .items_start()
                .child(heading(Some("This week".into()), "Uptime", p).flex_1())
                .child(
                    div()
                        .text_size(px(28.))
                        .font_weight(FontWeight::EXTRA_BOLD)
                        .child(format!("{average:.1}%")),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .gap(px(10.))
                .children(UPTIME.iter().map(|(day, percent)| {
                    let color = match *percent {
                        100.0.. => p.text,
                        99.0.. => p.accent,
                        _ => p.warn,
                    };
                    let share = ((percent - 95.0) / 5.0).max(0.1);
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .flex_1()
                                .w_full()
                                .flex()
                                .items_end()
                                .justify_center()
                                .child(
                                    div().w(px(14.)).h(relative(share)).rounded_full().bg(color),
                                ),
                        )
                        .child(div().text_size(px(11.)).text_color(p.muted).child(*day))
                })),
        )
}

fn legend_dot(color: Hsla) -> Div {
    div().size(px(8.)).rounded_full().bg(color)
}

fn memory(p: &Palette) -> ObservedElement<Stateful<Div>> {
    let colors = [p.accent, p.text, p.muted];
    let used: f32 = MEMORY.iter().map(|m| m.1).sum();
    let total: f32 = MEMORY.iter().map(|m| m.2).sum();
    let share = used / total * 100.0;
    tile("memory", p)
        .child(heading(
            Some(format!("{used:.1} of {total:.0} GB").into()),
            "Memory",
            p,
        ))
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .items_center()
                .gap(px(14.))
                .child(ring_with_label(
                    draw::donut(
                        MEMORY
                            .iter()
                            .zip(colors)
                            .map(|(m, c)| (m.1 / total, c))
                            .collect(),
                        p.track,
                        14.0,
                    ),
                    format!("{share:.0}%"),
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .text_size(px(13.))
                        .children(MEMORY.iter().zip(colors).map(|(m, c)| {
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(legend_dot(c))
                                .child(div().text_color(p.muted).child(m.0))
                                .child(
                                    div()
                                        .font_weight(FontWeight::BOLD)
                                        .child(format!("{} GB", m.1)),
                                )
                        })),
                ),
        )
}

fn ring_with_label(ring: impl IntoElement, label: String) -> Div {
    div()
        .size(px(104.))
        .flex_none()
        .relative()
        .child(ring)
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(20.))
                .font_weight(FontWeight::EXTRA_BOLD)
                .child(label),
        )
}

fn tps(p: &Palette) -> ObservedElement<Stateful<Div>> {
    tile("tps", p)
        .child(heading(Some("Average".into()), "TPS", p))
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(px(8.))
                .child(big("19.6"))
                .child(muted("/ 20", p)),
        )
        .child(
            draw::spark(&TPS, p.accent)
                .flex_none()
                .mt_auto()
                .w_full()
                .h(px(24.)),
        )
}

fn servers(view: &Blocky, p: &Palette) -> ObservedElement<Stateful<Div>> {
    tile("servers", p)
        .col_span(2)
        .child(heading(None, "Servers", p))
        .when(view.servers.is_empty(), |tile| {
            tile.child(muted("No servers yet", p).text_size(px(14.)))
        })
        .child(
            div()
                .flex()
                .flex_col()
                .children(view.servers.iter().take(3).enumerate().map(|(i, server)| {
                    let (status, color) = server_status(server.status, p);
                    row(format!("server-{i}"), p)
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
                                .w(px(88.))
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
                })),
        )
}

fn disk(p: &Palette) -> ObservedElement<Stateful<Div>> {
    tile("disk", p)
        .child(heading(Some("Per world".into()), "Disk", p))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .children(DISK.iter().enumerate().map(|(i, (name, gb))| {
                    div()
                        .id(SharedString::from(format!("disk-{i}")))
                        .test_support()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .text_size(px(12.))
                        .child(div().w(px(62.)).text_color(p.muted).child(*name))
                        .child(
                            div().flex_1().h(px(10.)).rounded_full().bg(p.track).child(
                                div()
                                    .h_full()
                                    .w(relative(gb / 10.0))
                                    .rounded_full()
                                    .bg(if i == 1 { p.accent } else { p.text }),
                            ),
                        )
                        .child(
                            div()
                                .w(px(44.))
                                .flex()
                                .justify_end()
                                .font_weight(FontWeight::BOLD)
                                .child(format!("{gb} GB")),
                        )
                })),
        )
}

fn backups(p: &Palette) -> ObservedElement<Stateful<Div>> {
    let stat = |value: &'static str, label: &'static str| {
        div()
            .flex()
            .gap(px(4.))
            .child(div().font_weight(FontWeight::BOLD).child(value))
            .child(div().text_color(p.muted).child(label))
    };
    tile("backups", p)
        .child(heading(Some("Last: 2 min ago".into()), "Backups", p))
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .items_center()
                .gap(px(16.))
                .child(ring_with_label(
                    draw::donut(vec![(0.63, p.accent)], p.track, 14.0),
                    "63%".into(),
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .text_size(px(13.))
                        .child(stat("12.6 GB", "used"))
                        .child(stat("7.4 GB", "free"))
                        .child(stat("24", "snapshots")),
                ),
        )
}

fn activity(p: &Palette) -> ObservedElement<Stateful<Div>> {
    tile("activity", p)
        .col_span(2)
        .child(heading(None, "Activity", p))
        .child(
            div()
                .flex()
                .flex_col()
                .children(ACTIVITY.iter().enumerate().map(|(i, (title, sub, when))| {
                    row(format!("activity-{i}"), p)
                        .text_size(px(14.))
                        .child(div().size(px(8.)).rounded(px(2.)).bg(p.accent))
                        .child(div().font_weight(FontWeight::BOLD).child(*title))
                        .child(div().flex_1().text_color(p.muted).child(format!("· {sub}")))
                        .child(muted(*when, p))
                })),
        )
}

fn connect(view: &Blocky, p: &Palette, cx: &mut Context<Blocky>) -> ObservedElement<Stateful<Div>> {
    let stat = |label: &'static str, value: &'static str| {
        div()
            .flex()
            .gap(px(4.))
            .child(div().text_color(p.muted).child(label))
            .child(div().font_weight(FontWeight::BOLD).child(value))
    };
    tile("connect", p)
        .col_span(2)
        .child(heading(Some("Survival SMP".into()), "Connect", p))
        .child(
            div()
                .mt_auto()
                .flex()
                .items_center()
                .gap(px(12.))
                .child(
                    div()
                        .flex_1()
                        .px(px(18.))
                        .py(px(14.))
                        .rounded(px(16.))
                        .bg(p.track)
                        .text_size(px(18.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(ADDRESS),
                )
                .child(
                    div()
                        .id("copy-address")
                        .role(Role::Button)
                        .test_support()
                        .aria_label("Copy server address")
                        .h(px(52.))
                        .px(px(22.))
                        .rounded(px(16.))
                        .bg(p.accent)
                        .text_color(p.bg)
                        .font_weight(FontWeight::EXTRA_BOLD)
                        .flex()
                        .items_center()
                        .cursor_pointer()
                        .hover(button_hover)
                        .child(if view.copied { "Copied" } else { "Copy" })
                        .on_click(cx.listener(|this, _, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(ADDRESS.into()));
                            this.copied = true;
                            cx.notify();
                        })),
                ),
        )
        .child(
            div()
                .flex()
                .gap(px(20.))
                .text_size(px(13.))
                .child(stat("Ping", "18 ms"))
                .child(stat("Port", "open"))
                .child(stat("Whitelist", "on")),
        )
}

pub fn render(view: &Blocky, p: &Palette, cx: &mut Context<Blocky>) -> impl IntoElement {
    div()
        .flex_1()
        .h_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(20.))
        .p(px(28.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(16.))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(30.))
                        .font_weight(FontWeight::EXTRA_BOLD)
                        .child("Overview"),
                )
                .child(
                    muted(
                        format!(
                            "{} servers · {} running",
                            view.servers.len(),
                            view.servers
                                .iter()
                                .filter(|server| server.status == blocky_core::ServerStatus::Running)
                                .count()
                        ),
                        p,
                    )
                    .text_size(px(14.)),
                )
                .child(
                    div()
                        .id("create-server")
                        .role(Role::Button)
                        .test_support()
                        .aria_label("Create server")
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
                        .child("+ Create server")
                        .on_click(cx.listener(|this, _, window, cx| this.open_wizard(window, cx))),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .grid()
                .grid_cols(4)
                .grid_rows(4)
                .gap(px(16.))
                .child(players(view, p, cx))
                .child(cpu(p))
                .child(uptime(p))
                .child(memory(p))
                .child(tps(p))
                .child(servers(view, p))
                .child(disk(p))
                .child(backups(p))
                .child(activity(p))
                .child(connect(view, p, cx)),
        )
}
