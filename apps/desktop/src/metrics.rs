use std::time::Instant;

use blocky_core::stats::{self, Resources, Sample};
use gpui_kit::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement, SharedString, Styled,
    TestSupportExt, div, prelude::*, px,
};

use crate::{Blocky, Palette, draw};

const RANGES: [(i64, &str); 3] = [(1, "1h"), (24, "24h"), (168, "7d")];
const RELOAD_SECONDS: u64 = 5;

pub struct Metrics {
    pub hours: i64,
    pub history: Vec<Sample>,
    pub resources: Resources,
    loaded: Instant,
}

impl Metrics {
    pub fn new(home: &std::path::Path) -> Self {
        Self {
            hours: 1,
            history: Vec::new(),
            resources: stats::resources(home),
            loaded: Instant::now(),
        }
    }
}

impl Blocky {
    pub fn load_metrics(&mut self) {
        self.metrics.loaded = Instant::now();
        self.metrics.resources = stats::resources(&self.home);
        self.metrics.history = self
            .selected
            .as_ref()
            .and_then(|name| stats::history(&self.home, name, self.metrics.hours * 3600, 120).ok())
            .unwrap_or_default();
    }

    pub fn metrics_due(&self) -> bool {
        self.metrics.loaded.elapsed().as_secs() >= RELOAD_SECONDS
    }

    fn pick_range(&mut self, hours: i64, cx: &mut Context<Self>) {
        self.metrics.hours = hours;
        self.load_metrics();
        cx.notify();
    }
}

fn gigabytes(megabytes: u64) -> String {
    format!("{:.1} GB", megabytes as f32 / 1024.)
}

fn duration(seconds: u64) -> String {
    match seconds {
        0..60 => format!("{seconds}s"),
        60..3600 => format!("{}m", seconds / 60),
        3600..86400 => format!("{}h {}m", seconds / 3600, seconds % 3600 / 60),
        _ => format!("{}d {}h", seconds / 86400, seconds % 86400 / 3600),
    }
}

fn card(id: &'static str, p: &Palette) -> gpui_kit::Stateful<gpui_kit::Div> {
    div()
        .id(id)
        .p(px(18.))
        .rounded(px(18.))
        .bg(p.tile)
        .border_1()
        .border_color(p.line)
        .flex()
        .flex_col()
        .gap(px(6.))
}

fn figure(id: &'static str, value: String) -> impl IntoElement {
    div()
        .id(SharedString::from(format!("{id}-value")))
        .test_support()
        .aria_label(value.clone())
        .text_size(px(22.))
        .font_weight(FontWeight::EXTRA_BOLD)
        .child(value)
}

pub fn stats(view: &Blocky, p: &Palette, cx: &mut Context<Blocky>) -> AnyElement {
    let live = view
        .selected
        .as_ref()
        .and_then(|name| view.supervisor.live(name));
    let offline = || "Offline".to_string();
    let cpu = live.map_or_else(offline, |live| format!("{:.1}%", live.usage.cpu));
    let memory = live.map_or_else(offline, |live| format!("{} MB", live.usage.memory_mb));
    let players = live.map_or_else(offline, |live| {
        live.players
            .as_ref()
            .map_or("Not answering".to_string(), |players| {
                format!("{} / {}", players.online, players.max)
            })
    });
    let uptime = live.map_or_else(offline, |live| duration(live.started.elapsed().as_secs()));
    let history = &view.metrics.history;
    let series = |pick: fn(&Sample) -> f32| history.iter().map(pick).collect::<Vec<f32>>();
    let stat = |id: &'static str, label: &'static str, value: String, values: Vec<f32>| {
        card(id, p)
            .flex_1()
            .child(div().text_color(p.muted).text_size(px(13.)).child(label))
            .child(figure(id, value))
            .child(
                div()
                    .h(px(36.))
                    .child(draw::spark(values, p.accent).size_full()),
            )
    };
    let ranges = RANGES.map(|(hours, label)| {
        let picked = view.metrics.hours == hours;
        div()
            .id(SharedString::from(format!("range-{hours}")))
            .test_support()
            .aria_label(label)
            .px(px(10.))
            .py(px(4.))
            .rounded(px(8.))
            .text_size(px(12.))
            .cursor_pointer()
            .text_color(if picked { p.text } else { p.muted })
            .when(picked, |range| range.bg(p.track))
            .child(label)
            .on_click(cx.listener(move |this, _, _, cx| this.pick_range(hours, cx)))
    });
    div()
        .id("server-stats")
        .flex()
        .gap(px(16.))
        .child(stat("stat-cpu", "CPU", cpu, series(|sample| sample.cpu)))
        .child(stat(
            "stat-memory",
            "Memory",
            memory,
            series(|sample| sample.memory_mb as f32),
        ))
        .child(stat(
            "stat-players",
            "Players",
            players,
            series(|sample| sample.players.unwrap_or(0) as f32),
        ))
        .child(
            card("stat-uptime", p)
                .flex_1()
                .child(div().text_color(p.muted).text_size(px(13.)).child("Uptime"))
                .child(figure("stat-uptime", uptime))
                .child(div().flex().gap(px(4.)).children(ranges)),
        )
        .into_any_element()
}

pub fn resources(view: &Blocky, p: &Palette) -> AnyElement {
    let resources = view.metrics.resources;
    let row = |id: &'static str, label: &'static str, free: u64, total: u64| {
        let value = format!("{} free of {}", gigabytes(free), gigabytes(total));
        let used = if total == 0 {
            0.
        } else {
            1. - free as f32 / total as f32
        };
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .flex()
                    .child(div().flex_1().text_color(p.muted).child(label))
                    .child(
                        div()
                            .id(id)
                            .test_support()
                            .aria_label(value.clone())
                            .font_weight(FontWeight::BOLD)
                            .child(value),
                    ),
            )
            .child(
                div().h(px(6.)).rounded(px(3.)).bg(p.track).child(
                    div()
                        .h_full()
                        .rounded(px(3.))
                        .bg(p.accent)
                        .w(gpui_kit::relative(used.clamp(0., 1.))),
                ),
            )
    };
    card("resources", p)
        .gap(px(14.))
        .child(
            div()
                .text_size(px(17.))
                .font_weight(FontWeight::BOLD)
                .child("This computer"),
        )
        .child(row(
            "free-memory",
            "Memory",
            resources.free_memory_mb,
            resources.total_memory_mb,
        ))
        .child(row(
            "free-disk",
            "Disk",
            resources.free_disk_mb,
            resources.total_disk_mb,
        ))
        .into_any_element()
}

pub fn players_online(view: &Blocky) -> u32 {
    view.servers
        .iter()
        .filter_map(|server| view.supervisor.live(&server.name))
        .filter_map(|live| live.players.as_ref())
        .map(|players| players.online)
        .sum()
}
