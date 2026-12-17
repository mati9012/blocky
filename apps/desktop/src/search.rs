use blocky_core::files::Entry;
use blocky_core::search::{self, Hit, Kind};
use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::component::command::{Command, CommandItem, CommandState};
use gpui_kit::{
    AnyElement, Context, Entity, FontWeight, IntoElement, ParentElement, Role, Styled,
    TestSupportExt, Window, div, prelude::*, px,
};

use crate::{Blocky, Page, Palette};

gpui_kit::actions!(blocky, [OpenSearch]);

pub struct Finder {
    state: Entity<CommandState>,
    hits: Vec<Hit>,
}

impl Blocky {
    pub fn open_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.finder.is_some() {
            return;
        }
        let state = cx.new(|cx| CommandState::new(window, cx));
        state.update(cx, |state, cx| state.focus(window, cx));
        self.finder = Some(Finder {
            state,
            hits: Vec::new(),
        });
        cx.notify();
    }

    fn close_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.finder = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn find(&mut self, query: &str, cx: &mut Context<Self>) {
        if let Some(finder) = self.finder.as_mut() {
            finder.hits = search::find(&self.home, query).unwrap_or_default();
        }
        cx.notify();
    }

    fn pick(&mut self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(hit) = self.finder.as_ref().and_then(|f| f.hits.get(row).cloned()) else {
            return;
        };
        self.close_search(window, cx);
        self.open_server(&hit.server, cx);
        match hit.kind {
            Kind::Server => {}
            Kind::Plugin => self.go(Page::Plugins, window, cx),
            Kind::Folder => {
                self.go(Page::Files, window, cx);
                self.open_files(&hit.path);
            }
            Kind::File => {
                let (folder, name) = hit.path.rsplit_once('/').unwrap_or(("", &hit.path));
                self.go(Page::Files, window, cx);
                self.open_files(folder);
                let entry = Entry {
                    name: name.to_string(),
                    folder: false,
                    size: 0,
                };
                self.open_entry(&entry, window, cx);
            }
        }
    }

    pub fn search_button(&self, p: &Palette, wide: bool, cx: &mut Context<Self>) -> AnyElement {
        let (text, track) = (p.text, p.track);
        div()
            .id("search-open")
            .role(Role::Button)
            .test_support()
            .aria_label("Search")
            .flex()
            .items_center()
            .justify_center()
            .gap(px(10.))
            .cursor_pointer()
            .text_color(p.muted)
            .when(wide, |d| {
                d.h(px(40.))
                    .mb(px(12.))
                    .px(px(12.))
                    .rounded(px(12.))
                    .bg(p.tile)
                    .border_1()
                    .border_color(p.line)
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .hover(move |s| s.text_color(text))
                    .child(Icon::new(IconName::Search).size(px(16.)))
                    .child(div().flex_1().child("Search"))
                    .child(
                        div()
                            .px(px(6.))
                            .rounded(px(6.))
                            .bg(track)
                            .text_size(px(11.))
                            .child(SHORTCUT),
                    )
            })
            .when(!wide, |d| {
                d.size(px(48.))
                    .rounded(px(14.))
                    .hover(move |s| s.text_color(text).bg(track))
                    .child(Icon::new(IconName::Search).size(px(20.)))
            })
            .on_click(cx.listener(|this, _, window, cx| this.open_search(window, cx)))
            .into_any_element()
    }

    pub fn search_overlay(&self, p: &Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        let finder = self.finder.as_ref()?;
        let view = cx.entity();
        let (query, confirm, cancel) = (view.clone(), view.clone(), view);
        let muted = p.muted;
        let items = finder.hits.iter().map(|hit| {
            let (glyph, kind) = match hit.kind {
                Kind::Server => (IconName::Server, "Server"),
                Kind::Plugin => (IconName::Puzzle, "Plugin"),
                Kind::Folder => (IconName::Folder, "Folder"),
                Kind::File => (IconName::File, "File"),
            };
            let label = if hit.path.is_empty() {
                format!("{} · {kind}", hit.server)
            } else {
                format!("{} · {kind} · {}", hit.path, hit.server)
            };
            CommandItem::new().label(label).icon(Icon::new(glyph))
        });
        let command = Command::new(&finder.state)
            .filterable(false)
            .placeholder("Search servers, plugins and files")
            .aria_label("Search")
            .max_h(px(420.))
            .items(items)
            .empty(move |state, _, cx| {
                let typed = !state.query(cx).trim().is_empty();
                div()
                    .id("search-empty")
                    .test_support()
                    .p(px(16.))
                    .text_color(muted)
                    .child(if typed {
                        "Nothing found"
                    } else {
                        "Type to find servers, plugins and files"
                    })
            })
            .on_query(move |text, _, cx| {
                let text = text.to_string();
                query.update(cx, |this, cx| this.find(&text, cx));
            })
            .on_confirm(move |index, window, cx| {
                confirm.update(cx, |this, cx| this.pick(index.row, window, cx));
            })
            .on_cancel(move |window, cx| {
                cancel.update(cx, |this, cx| this.close_search(window, cx));
            });
        Some(
            div()
                .absolute()
                .size_full()
                .child(
                    div()
                        .id("search-backdrop")
                        .absolute()
                        .size_full()
                        .bg(gpui_kit::black().opacity(0.5))
                        .on_click(cx.listener(|this, _, window, cx| this.close_search(window, cx))),
                )
                .child(
                    div()
                        .id("search")
                        .test_support()
                        .occlude()
                        .absolute()
                        .top(px(120.))
                        .left_0()
                        .right_0()
                        .mx_auto()
                        .w(px(560.))
                        .p(px(8.))
                        .rounded(px(20.))
                        .bg(p.tile)
                        .border_1()
                        .border_color(p.line)
                        .shadow_lg()
                        .child(command.bordered(false)),
                )
                .into_any_element(),
        )
    }
}

const MAC: bool = cfg!(target_os = "macos");
pub const KEY: &str = if MAC { "cmd-k" } else { "ctrl-k" };
const SHORTCUT: &str = if MAC { "⌘ K" } else { "Ctrl K" };
