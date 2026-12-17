use std::path::{Path, PathBuf};
use std::time::Instant;

use blocky_core::activity::{self, Entry};
use gpui_kit::assets::IconName;
use gpui_kit::base::ObservedElement;
use gpui_kit::component::Icon;
use gpui_kit::{
    AnyElement, Context, Div, FontWeight, IntoElement, ParentElement, Role, SharedString, Stateful,
    Styled, TestSupportExt, div, prelude::*, px, white,
};

use crate::create::card;
use crate::{Blocky, Page, Palette};

const RELOAD_SECONDS: u64 = 5;
const SHOWN: u32 = 200;
const ALERTS: u32 = 10;

pub struct Feed {
    pub entries: Vec<Entry>,
    pub filter: Option<String>,
    pub alerts: Vec<Entry>,
    pub seen: i64,
    pub open: bool,
    loaded: Instant,
}

fn seen_file(home: &Path) -> PathBuf {
    home.join("desktop-seen")
}

impl Feed {
    pub fn new(home: &Path) -> Self {
        let seen = std::fs::read_to_string(seen_file(home))
            .ok()
            .and_then(|text| text.trim().parse().ok())
            .unwrap_or(0);
        Self {
            entries: Vec::new(),
            filter: None,
            alerts: activity::list(home, None, true, ALERTS).unwrap_or_default(),
            seen,
            open: false,
            loaded: Instant::now(),
        }
    }

    pub fn unread(&self) -> usize {
        self.alerts
            .iter()
            .filter(|entry| entry.id > self.seen)
            .count()
    }
}

impl Blocky {
    pub fn load_feed(&mut self) {
        self.feed.loaded = Instant::now();
        self.feed.alerts = activity::list(&self.home, None, true, ALERTS).unwrap_or_default();
        if self.page == Page::Activity {
            self.feed.entries =
                activity::list(&self.home, self.feed.filter.as_deref(), false, SHOWN)
                    .unwrap_or_default();
        }
    }

    pub fn feed_due(&self) -> bool {
        self.feed.loaded.elapsed().as_secs() >= RELOAD_SECONDS
    }

    fn filter_feed(&mut self, filter: Option<String>, cx: &mut Context<Self>) {
        self.feed.filter = filter;
        self.load_feed();
        cx.notify();
    }

    fn toggle_bell(&mut self, cx: &mut Context<Self>) {
        self.feed.open = !self.feed.open;
        if self.feed.open {
            self.load_feed();
            let latest = self.feed.alerts.first().map_or(0, |entry| entry.id);
            if latest > self.feed.seen {
                self.feed.seen = latest;
                let _ = std::fs::write(seen_file(&self.home), latest.to_string());
            }
        }
        cx.notify();
    }

    pub fn bell(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let unread = self.feed.unread();
        let track = p.track;
        let badge = (unread > 0).then(|| {
            div()
                .id("bell-count")
                .test_support()
                .aria_label(unread.to_string())
                .absolute()
                .top(px(-2.))
                .right(px(-2.))
                .min_w(px(16.))
                .h(px(16.))
                .px(px(4.))
                .rounded_full()
                .bg(p.warn)
                .text_color(p.bg)
                .text_size(px(10.))
                .font_weight(FontWeight::EXTRA_BOLD)
                .flex()
                .items_center()
                .justify_center()
                .child(unread.to_string())
        });
        div()
            .id("bell")
            .role(Role::Button)
            .test_support()
            .aria_label("Notifications")
            .relative()
            .size(px(32.))
            .flex_none()
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .text_color(p.muted)
            .hover(move |s| s.bg(track))
            .child(Icon::new(IconName::Bell).size(px(16.)))
            .children(badge)
            .on_click(cx.listener(|this, _, _, cx| this.toggle_bell(cx)))
    }

    pub fn bell_menu(&self, left: f32, p: &Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.feed.open {
            return None;
        }
        let empty = self
            .feed
            .alerts
            .is_empty()
            .then(|| div().text_color(p.muted).child("No crashes or errors"));
        Some(
            card("bell-menu", "Notifications", p)
                .absolute()
                .left(px(left))
                .bottom(px(20.))
                .w(px(360.))
                .shadow_lg()
                .children(empty)
                .children(
                    self.feed
                        .alerts
                        .iter()
                        .enumerate()
                        .map(|(index, entry)| event("notification", index, entry, p)),
                )
                .child(
                    div()
                        .id("bell-all")
                        .role(Role::Button)
                        .test_support()
                        .aria_label("See all activity")
                        .cursor_pointer()
                        .text_size(px(13.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.strong)
                        .child("See all activity")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.feed.open = false;
                            this.go(Page::Activity, window, cx);
                        })),
                )
                .into_any_element(),
        )
    }
}

fn ago(at: i64) -> String {
    let seconds = (blocky_core::db::now() - at).max(0);
    match seconds {
        0..60 => "just now".to_string(),
        60..3600 => format!("{} min ago", seconds / 60),
        3600..86400 => format!("{} h ago", seconds / 3600),
        _ => format!("{} d ago", seconds / 86400),
    }
}

fn event(prefix: &str, index: usize, entry: &Entry, p: &Palette) -> ObservedElement<Stateful<Div>> {
    let color = if entry.important { p.warn } else { p.text };
    div()
        .id(SharedString::from(format!("{prefix}-{index}")))
        .test_support()
        .aria_label(format!("{} {}", entry.server, entry.message))
        .flex()
        .items_center()
        .gap(px(12.))
        .py(px(8.))
        .border_b_1()
        .border_color(p.line)
        .child(
            Icon::new(if entry.important {
                IconName::TriangleAlert
            } else {
                IconName::Activity
            })
            .size(px(16.))
            .text_color(if entry.important { p.warn } else { p.strong }),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_color(color)
                .flex()
                .gap(px(6.))
                .child(
                    div()
                        .font_weight(FontWeight::BOLD)
                        .child(entry.server.clone()),
                )
                .child(entry.message.clone()),
        )
        .child(
            div()
                .text_size(px(12.))
                .text_color(p.muted)
                .child(ago(entry.at)),
        )
}

pub fn render(view: &Blocky, p: &Palette, cx: &mut Context<Blocky>) -> AnyElement {
    let (text, muted, track, accent) = (p.text, p.muted, p.track, p.accent);
    let chip = |id: SharedString, label: SharedString, on: bool| {
        div()
            .id(id)
            .role(Role::Button)
            .test_support()
            .aria_label(label.clone())
            .h(px(32.))
            .px(px(14.))
            .rounded_full()
            .flex()
            .items_center()
            .cursor_pointer()
            .text_size(px(13.))
            .font_weight(FontWeight::SEMIBOLD)
            .when(on, |d| d.bg(accent).text_color(white()))
            .when(!on, |d| {
                d.bg(track)
                    .text_color(muted)
                    .hover(move |s| s.text_color(text))
            })
            .child(label)
    };
    let filters = std::iter::once(
        chip(
            "activity-filter-all".into(),
            "All servers".into(),
            view.feed.filter.is_none(),
        )
        .on_click(cx.listener(|this, _, _, cx| this.filter_feed(None, cx))),
    )
    .chain(view.servers.iter().enumerate().map(|(index, server)| {
        let name = server.name.clone();
        chip(
            format!("activity-filter-{index}").into(),
            server.name.clone().into(),
            view.feed.filter.as_ref() == Some(&server.name),
        )
        .on_click(cx.listener(move |this, _, _, cx| this.filter_feed(Some(name.clone()), cx)))
    }));
    let empty = view
        .feed
        .entries
        .is_empty()
        .then(|| div().text_color(p.muted).child("Nothing happened yet"));
    div()
        .id("activity-page")
        .test_support()
        .size_full()
        .overflow_y_scroll()
        .px(px(20.))
        .pb(px(20.))
        .flex()
        .flex_col()
        .gap(px(16.))
        .child(
            div()
                .text_size(px(30.))
                .font_weight(FontWeight::EXTRA_BOLD)
                .child("Activity"),
        )
        .child(div().flex().flex_wrap().gap(px(8.)).children(filters))
        .child(
            card("activity-list", "Latest events", p)
                .children(empty)
                .children(
                    view.feed
                        .entries
                        .iter()
                        .enumerate()
                        .map(|(index, entry)| event("event", index, entry, p)),
                ),
        )
        .into_any_element()
}
