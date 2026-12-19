use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use blocky_core::modrinth::{self, Project, Update};
use blocky_core::plugins::{self, Plugin};
use blocky_core::servers::Error;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AnyElement, Context, Entity, ExternalPaths, FontWeight, Image, ImageFormat, IntoElement,
    ObjectFit, ParentElement, PathPromptOptions, PromptLevel, Role, SharedString, Styled,
    Subscription, Task, TestSupportExt, Window, div, img, prelude::*, px, white,
};

use crate::create::{block_on, card};
use crate::files::{button, size};
use crate::{Blocky, Palette};

pub struct Shelf {
    pub server: String,
    pub list: Vec<Plugin>,
    pub message: Option<(SharedString, bool)>,
}

pub struct Catalog {
    pub query: Entity<InputState>,
    pub found: Vec<Project>,
    pub updates: Vec<Update>,
    pub shown: String,
    pub page: u64,
    pub pages: u64,
    pub failure: Option<String>,
    pub icons: HashMap<String, Option<Arc<Image>>>,
    searching: Option<Task<()>>,
    _query_events: Subscription,
}

impl Catalog {
    pub fn new(window: &mut Window, cx: &mut Context<Blocky>) -> Self {
        let query = cx.new(|cx| InputState::new(window, cx).placeholder("Search Modrinth"));
        let query_events =
            cx.subscribe_in(&query, window, |this, _, event, window, cx| match event {
                InputEvent::Change => this.search_modrinth(1, true, window, cx),
                InputEvent::PressEnter { .. } => this.search_modrinth(1, false, window, cx),
                _ => {}
            });
        Self {
            query,
            found: Vec::new(),
            updates: Vec::new(),
            shown: String::new(),
            page: 1,
            pages: 0,
            failure: None,
            icons: HashMap::new(),
            searching: None,
            _query_events: query_events,
        }
    }
}

fn format(bytes: &[u8]) -> Option<ImageFormat> {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => Some(ImageFormat::Png),
        [0xFF, 0xD8, ..] => Some(ImageFormat::Jpeg),
        [b'G', b'I', b'F', ..] => Some(ImageFormat::Gif),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some(ImageFormat::Webp),
        _ if bytes.trim_ascii_start().starts_with(b"<") => Some(ImageFormat::Svg),
        _ => None,
    }
}

impl Blocky {
    fn online<T: Send + 'static>(
        &mut self,
        work: impl AsyncFnOnce(&std::path::Path, &blocky_core::servers::Sources, &str) -> T
        + Send
        + 'static,
        done: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(server) = self.selected.clone() else {
            return;
        };
        let (home, sources) = (self.home.clone(), self.sources.clone());
        let task = cx
            .background_executor()
            .spawn(async move { block_on(work(&home, &sources, &server)) });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            this.update(cx, |this, cx| {
                done(this, result, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn check_updates(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.catalog.updates.clear();
        if self
            .plugins
            .as_ref()
            .is_none_or(|shelf| shelf.list.is_empty())
        {
            return;
        }
        self.online(
            async |home, sources, server| modrinth::updates(home, sources, server).await,
            |this, result, _| this.catalog.updates = result.unwrap_or_default(),
            window,
            cx,
        );
    }

    pub fn search_modrinth(
        &mut self,
        page: u64,
        wait: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(server) = self.selected.clone() else {
            return;
        };
        let query = self.catalog.query.read(cx).value().trim().to_string();
        let (home, sources) = (self.home.clone(), self.sources.clone());
        self.catalog.searching = Some(cx.spawn_in(window, async move |this, cx| {
            if wait {
                cx.background_executor().timer(Duration::from_secs(1)).await;
            }
            let typed = query.clone();
            let found =
                cx.background_executor()
                    .spawn(async move {
                        block_on(modrinth::search(&home, &sources, &server, &typed, page))
                    })
                    .await;
            this.update(cx, |this, cx| {
                this.catalog.shown = query;
                this.catalog.page = page;
                match found {
                    Ok(found) => {
                        this.catalog.found = found.projects;
                        this.catalog.pages = found.pages;
                        this.catalog.failure = None;
                        this.load_icons(cx);
                    }
                    Err(error) => {
                        this.catalog.found.clear();
                        this.catalog.pages = 0;
                        this.catalog.failure = Some(error.to_string());
                    }
                }
                cx.notify();
            })
            .ok();
        }));
    }

    pub fn load_icons(&mut self, cx: &mut Context<Self>) {
        let wanted: Vec<String> = self
            .catalog
            .found
            .iter()
            .filter_map(|project| project.icon.clone())
            .chain(
                self.plugins
                    .iter()
                    .flat_map(|shelf| shelf.list.iter().filter_map(|plugin| plugin.icon.clone())),
            )
            .collect();
        for url in wanted {
            if self.catalog.icons.contains_key(&url) {
                continue;
            }
            self.catalog.icons.insert(url.clone(), None);
            let address = url.clone();
            let fetched = cx
                .background_executor()
                .spawn(async move { block_on(modrinth::picture(&address)) });
            cx.spawn(async move |this, cx| {
                let picture = fetched.await.ok().and_then(|bytes| {
                    format(&bytes).map(|format| Arc::new(Image::from_bytes(format, bytes)))
                });
                this.update(cx, |this, cx| {
                    this.catalog.icons.insert(url, picture);
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
    }

    fn install_modrinth(&mut self, slug: String, window: &mut Window, cx: &mut Context<Self>) {
        self.online(
            async move |home, sources, server| {
                modrinth::install(home, sources, server, &slug).await
            },
            |this, result, cx| {
                this.plugin_result(
                    result.map(|names| format!("Installed {}", names.join(", "))),
                    cx,
                )
            },
            window,
            cx,
        );
    }

    fn update_plugin(&mut self, file: String, window: &mut Window, cx: &mut Context<Self>) {
        self.online(
            async move |home, sources, server| {
                modrinth::update(home, sources, server, &file)
                    .await
                    .map(|update| format!("Updated {file} to {}", update.version))
            },
            |this, result, cx| {
                this.catalog.updates.clear();
                this.plugin_result(result, cx)
            },
            window,
            cx,
        );
    }

    pub fn open_plugins(&mut self) {
        let Some(server) = self.selected.clone() else {
            self.plugins = None;
            return;
        };
        let (list, message) = match plugins::list(&self.home, &server) {
            Ok(list) => (list, None),
            Err(error) => (Vec::new(), Some((error.to_string().into(), false))),
        };
        self.plugins = Some(Shelf {
            server,
            list,
            message,
        });
    }

    fn plugin_result(&mut self, result: Result<String, Error>, cx: &mut Context<Self>) {
        let server = self.selected.clone().unwrap_or_default();
        self.open_plugins();
        self.load_icons(cx);
        if let Some(shelf) = self.plugins.as_mut() {
            shelf.message = Some(match result {
                Ok(done) => (plugins::applied(&self.home, &server, done).into(), true),
                Err(error) => (error.to_string().into(), false),
            });
        }
        cx.notify();
    }

    fn switch_plugin(&mut self, name: String, enabled: bool, cx: &mut Context<Self>) {
        let server = self.selected.clone().unwrap_or_default();
        let verb = if enabled { "Enabled" } else { "Disabled" };
        let result = plugins::set_enabled(&self.home, &server, &name, enabled)
            .map(|()| format!("{verb} {name}"));
        self.plugin_result(result, cx);
    }

    fn confirm_plugin_delete(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let answer = window.prompt(
            PromptLevel::Warning,
            &format!("Delete {name}?"),
            Some("This cannot be undone."),
            &["Delete", "Cancel"],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            if answer.await == Ok(0) {
                this.update(cx, |this, cx| {
                    let server = this.selected.clone().unwrap_or_default();
                    let result = plugins::remove(&this.home, &server, &name)
                        .map(|()| format!("Deleted {name}"));
                    this.plugin_result(result, cx);
                })
                .ok();
            }
        })
        .detach();
    }

    fn choose_plugins(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Add".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = chosen.await {
                this.update_in(cx, |this, window, cx| this.add_plugins(paths, window, cx))
                    .ok();
            }
        })
        .detach();
    }

    pub fn add_plugins(
        &mut self,
        paths: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.spawn_in(window, async move |this, cx| {
            for path in paths {
                let Ok(result) = this.update(cx, |this, _| {
                    let server = this.selected.clone().unwrap_or_default();
                    plugins::add(&this.home, &server, &path, false)
                }) else {
                    return;
                };
                let existing = match result {
                    Err(Error::FileExists(existing)) => existing,
                    result => {
                        this.update(cx, |this, cx| {
                            this.plugin_result(result.map(|name| format!("Added {name}")), cx)
                        })
                        .ok();
                        continue;
                    }
                };
                let Ok(answer) = this.update_in(cx, |_, window, cx| {
                    window.prompt(
                        PromptLevel::Warning,
                        &format!("{existing} already exists"),
                        Some("Replace it?"),
                        &["Replace", "Cancel"],
                        cx,
                    )
                }) else {
                    return;
                };
                let replace = answer.await == Ok(0);
                this.update(cx, |this, cx| {
                    let result = if replace {
                        let server = this.selected.clone().unwrap_or_default();
                        plugins::add(&this.home, &server, &path, true)
                            .map(|name| format!("Added {name}"))
                    } else {
                        Ok(format!("Kept {existing}"))
                    };
                    this.plugin_result(result, cx);
                })
                .ok();
            }
        })
        .detach();
    }
}

pub fn render(view: &Blocky, p: &Palette, cx: &mut Context<Blocky>) -> AnyElement {
    let Some(shelf) = view.plugins.as_ref() else {
        return div().into_any_element();
    };
    let modded = view.modded();
    let words = if modded {
        Words {
            plural: "mods",
            add: "Add mod",
            heading: "Mods",
            empty: "No mods yet",
            hint: "Drop .jar files here. The mod loader loads every .jar in the mods folder; disabled mods stay on disk as .jar.disabled.",
        }
    } else {
        Words {
            plural: "plugins",
            add: "Add plugin",
            heading: "Plugins",
            empty: "No plugins yet",
            hint: "Drop .jar files here. Disabled plugins stay on disk as .jar.disabled.",
        }
    };
    let message = shelf.message.clone().map(|(text, ok)| {
        div()
            .id("plugins-message")
            .test_support()
            .aria_label(text.clone())
            .text_size(px(13.))
            .text_color(if ok { p.ok } else { p.warn })
            .child(text)
    });
    let catalog = catalog(view, modded, p, cx);
    let rows = shelf.list.iter().enumerate().map(|(index, plugin)| {
        let (switched, deleted) = (plugin.name.clone(), plugin.name.clone());
        let update = view
            .catalog
            .updates
            .iter()
            .find(|update| update.file == plugin.name)
            .map(|update| {
                let file = update.file.clone();
                [
                    div()
                        .id(SharedString::from(format!("plugin-{index}-version")))
                        .test_support()
                        .aria_label(update.version.clone())
                        .text_size(px(13.))
                        .text_color(p.accent)
                        .child(format!("{} available", update.version))
                        .into_any_element(),
                    button(
                        format!("plugin-{index}-update"),
                        "Update",
                        IconName::Download,
                        p,
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.update_plugin(file.clone(), window, cx)
                    }))
                    .into_any_element(),
                ]
            });
        let enabled = plugin.enabled;
        let (label, glyph) = if enabled {
            ("Disable", IconName::CirclePause)
        } else {
            ("Enable", IconName::CirclePlay)
        };
        let state = if enabled { "Enabled" } else { "Disabled" };
        let details = div()
            .flex()
            .gap(px(6.))
            .text_size(px(13.))
            .child(
                div()
                    .id(SharedString::from(format!("plugin-{index}-state")))
                    .test_support()
                    .aria_label(state)
                    .text_color(if enabled { p.ok } else { p.muted })
                    .child(state),
            )
            .child(div().text_color(p.muted).child(size(plugin.size)))
            .into_any_element();
        let mut actions = vec![
            button(format!("plugin-{index}-switch"), label, glyph, p)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.switch_plugin(switched.clone(), !enabled, cx)
                }))
                .into_any_element(),
            button(
                format!("plugin-{index}-delete"),
                "Delete",
                IconName::Delete,
                p,
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.confirm_plugin_delete(deleted.clone(), window, cx)
            }))
            .into_any_element(),
        ];
        actions.extend(update.into_iter().flatten());
        tile(
            format!("plugin-{index}"),
            plugin.name.clone(),
            picture(view, plugin.icon.as_ref()),
            !enabled,
            vec![details],
            actions,
            p,
        )
    });
    let empty = shelf
        .list
        .is_empty()
        .then(|| div().text_color(p.muted).child(words.empty));
    div()
        .id("plugins-page")
        .size_full()
        .overflow_y_scroll()
        .px(px(20.))
        .pb(px(20.))
        .flex()
        .flex_col()
        .gap(px(16.))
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
                        .child(format!("{} {}", shelf.server, words.plural)),
                )
                .children(message)
                .child(
                    button("plugin-add", words.add, IconName::Plus, p)
                        .bg(p.accent)
                        .text_color(white())
                        .on_click(
                            cx.listener(|this, _, window, cx| this.choose_plugins(window, cx)),
                        ),
                ),
        )
        .child(
            card("plugin-list", words.heading, p)
                .test_support()
                .drag_over::<ExternalPaths>(|style, _, _, _| style.opacity(0.7))
                .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                    this.add_plugins(paths.paths().to_vec(), window, cx)
                }))
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(p.muted)
                        .child(words.hint),
                )
                .children(empty)
                .child(div().grid().grid_cols(2).gap(px(12.)).children(rows)),
        )
        .child(catalog)
        .into_any_element()
}

struct Words {
    plural: &'static str,
    add: &'static str,
    heading: &'static str,
    empty: &'static str,
    hint: &'static str,
}

fn picture(view: &Blocky, icon: Option<&String>) -> Option<Arc<Image>> {
    icon.and_then(|url| view.catalog.icons.get(url).cloned().flatten())
}

fn tile(
    id: String,
    title: String,
    picture: Option<Arc<Image>>,
    off: bool,
    lines: Vec<AnyElement>,
    actions: Vec<AnyElement>,
    p: &Palette,
) -> impl IntoElement {
    let icon_id = SharedString::from(format!("{id}-icon"));
    let frame = div()
        .id(icon_id)
        .test_support()
        .flex_none()
        .size(px(48.))
        .rounded(px(10.))
        .overflow_hidden()
        .bg(p.track);
    let icon = match picture {
        Some(picture) => frame
            .aria_label("Icon")
            .child(img(picture).size_full().object_fit(ObjectFit::Cover)),
        None => {
            let letter: String = title.chars().take(1).flat_map(char::to_uppercase).collect();
            frame
                .aria_label(letter.clone())
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(20.))
                .font_weight(FontWeight::EXTRA_BOLD)
                .text_color(p.strong)
                .child(letter)
        }
    };
    div()
        .id(SharedString::from(id))
        .test_support()
        .aria_label(title.clone())
        .flex()
        .items_start()
        .gap(px(12.))
        .min_w(px(0.))
        .p(px(12.))
        .rounded(px(12.))
        .border_1()
        .border_color(p.line)
        .when(off, |tile| tile.opacity(0.45))
        .child(icon)
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if off { p.muted } else { p.text })
                        .truncate()
                        .child(title),
                )
                .children(lines)
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.))
                        .mt(px(4.))
                        .ml(px(-12.))
                        .children(actions),
                ),
        )
}

fn page_button(
    id: SharedString,
    label: String,
    page: u64,
    current: bool,
    p: &Palette,
    cx: &mut Context<Blocky>,
) -> AnyElement {
    let track = p.track;
    div()
        .id(id)
        .role(Role::Button)
        .test_support()
        .aria_label(label.clone())
        .h(px(30.))
        .px(px(10.))
        .rounded(px(8.))
        .flex()
        .items_center()
        .text_size(px(13.))
        .cursor_pointer()
        .hover(move |s| s.bg(track))
        .when(current, |button| {
            button.bg(track).font_weight(FontWeight::BOLD)
        })
        .on_click(
            cx.listener(move |this, _, window, cx| this.search_modrinth(page, false, window, cx)),
        )
        .child(label)
        .into_any_element()
}

fn catalog(view: &Blocky, modded: bool, p: &Palette, cx: &mut Context<Blocky>) -> AnyElement {
    let results = view
        .catalog
        .found
        .iter()
        .enumerate()
        .map(|(index, project)| {
            let slug = project.slug.clone();
            let install = if project.compatible {
                button(
                    format!("found-{index}-install"),
                    "Install",
                    IconName::Download,
                    p,
                )
                .bg(p.accent)
                .text_color(white())
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.install_modrinth(slug.clone(), window, cx)
                }))
            } else {
                button(
                    format!("found-{index}-install"),
                    "Not for this version",
                    IconName::Ban,
                    p,
                )
                .text_color(p.muted)
            };
            tile(
                format!("found-{index}"),
                project.title.clone(),
                picture(view, project.icon.as_ref()),
                !project.compatible,
                vec![
                    div()
                        .text_size(px(13.))
                        .text_color(p.muted)
                        .line_clamp(2)
                        .child(project.description.clone())
                        .into_any_element(),
                    div()
                        .text_size(px(13.))
                        .text_color(p.muted)
                        .child(format!("{} downloads", project.downloads))
                        .into_any_element(),
                ],
                vec![install.into_any_element()],
                p,
            )
        })
        .collect::<Vec<_>>();
    let (page, pages) = (view.catalog.page, view.catalog.pages);
    let mut pager = Vec::new();
    if pages > 1 {
        if page > 1 {
            pager.push(page_button(
                "page-previous".into(),
                "Previous".into(),
                page - 1,
                false,
                p,
                cx,
            ));
        }
        let first = page.saturating_sub(2).min(pages.saturating_sub(4)).max(1);
        for number in first..=pages.min(first + 4) {
            pager.push(page_button(
                format!("page-{number}").into(),
                number.to_string(),
                number,
                number == page,
                p,
                cx,
            ));
        }
        if page < pages {
            pager.push(page_button(
                "page-next".into(),
                "Next".into(),
                page + 1,
                false,
                p,
                cx,
            ));
        }
    }
    let heading = if modded {
        "Find mods on Modrinth"
    } else {
        "Find plugins on Modrinth"
    };
    let shown = if view.catalog.shown.is_empty() {
        "Most popular".to_string()
    } else {
        format!("Results for {}", view.catalog.shown)
    };
    let nothing = match &view.catalog.failure {
        Some(failure) => Some((failure.clone(), p.warn)),
        None => (results.is_empty() && !view.catalog.shown.is_empty())
            .then(|| (format!("Nothing found for {}", view.catalog.shown), p.muted)),
    }
    .map(|(text, color)| {
        div()
            .id("modrinth-message")
            .test_support()
            .aria_label(text.clone())
            .text_size(px(13.))
            .text_color(color)
            .child(text)
    });
    card("modrinth-card", heading, p)
        .child(
            div()
                .id("modrinth-query")
                .test_support()
                .child(Input::new(&view.catalog.query).aria_label("Search Modrinth")),
        )
        .child(
            div()
                .id("modrinth-heading")
                .test_support()
                .aria_label(shown.clone())
                .text_size(px(13.))
                .text_color(p.muted)
                .child(shown),
        )
        .children(nothing)
        .child(div().grid().grid_cols(2).gap(px(12.)).children(results))
        .child(
            div()
                .flex()
                .flex_wrap()
                .justify_center()
                .gap(px(4.))
                .children(pager),
        )
        .into_any_element()
}
