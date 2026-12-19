use std::path::PathBuf;

use blocky_core::modrinth::{self, Project, Update};
use blocky_core::plugins::{self, Plugin};
use blocky_core::servers::Error;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::{
    AnyElement, Context, Entity, ExternalPaths, FontWeight, IntoElement, ParentElement,
    PathPromptOptions, PromptLevel, SharedString, Styled, TestSupportExt, Window, div, prelude::*,
    px, white,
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
}

impl Catalog {
    pub fn new(window: &mut Window, cx: &mut Context<Blocky>) -> Self {
        Self {
            query: cx.new(|cx| InputState::new(window, cx).placeholder("Search Modrinth")),
            found: Vec::new(),
            updates: Vec::new(),
        }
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

    fn search_modrinth(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let query = self.catalog.query.read(cx).value().trim().to_string();
        if query.is_empty() {
            return;
        }
        self.online(
            async move |home, sources, server| {
                modrinth::search(home, sources, server, &query).await
            },
            |this, result, cx| match result {
                Ok(found) => this.catalog.found = found,
                Err(error) => this.plugin_result(Err(error), cx),
            },
            window,
            cx,
        );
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
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .id(SharedString::from(format!("plugin-{index}-version")))
                            .test_support()
                            .aria_label(update.version.clone())
                            .text_size(px(13.))
                            .text_color(p.accent)
                            .child(format!("{} available", update.version)),
                    )
                    .child(
                        button(
                            format!("plugin-{index}-update"),
                            "Update",
                            IconName::Download,
                            p,
                        )
                        .on_click(cx.listener(
                            move |this, _, window, cx| this.update_plugin(file.clone(), window, cx),
                        )),
                    )
            });
        let enabled = plugin.enabled;
        let (label, glyph) = if enabled {
            ("Disable", IconName::CirclePause)
        } else {
            ("Enable", IconName::CirclePlay)
        };
        div()
            .id(SharedString::from(format!("plugin-{index}")))
            .test_support()
            .aria_label(plugin.name.clone())
            .flex()
            .items_center()
            .gap(px(12.))
            .py(px(8.))
            .border_b_1()
            .border_color(p.line)
            .child(
                div()
                    .flex_1()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if enabled { p.text } else { p.muted })
                    .child(plugin.name.clone()),
            )
            .child(
                div()
                    .id(SharedString::from(format!("plugin-{index}-state")))
                    .test_support()
                    .aria_label(if enabled { "Enabled" } else { "Disabled" })
                    .w(px(80.))
                    .text_size(px(13.))
                    .text_color(if enabled { p.ok } else { p.muted })
                    .child(if enabled { "Enabled" } else { "Disabled" }),
            )
            .child(
                div()
                    .w(px(80.))
                    .text_color(p.muted)
                    .text_size(px(13.))
                    .child(size(plugin.size)),
            )
            .children(update)
            .child(
                button(format!("plugin-{index}-switch"), label, glyph, p).on_click(cx.listener(
                    move |this, _, _, cx| this.switch_plugin(switched.clone(), !enabled, cx),
                )),
            )
            .child(
                button(
                    format!("plugin-{index}-delete"),
                    "Delete",
                    IconName::Delete,
                    p,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.confirm_plugin_delete(deleted.clone(), window, cx)
                })),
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
                .children(rows),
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
            div()
                .id(SharedString::from(format!("found-{index}")))
                .test_support()
                .aria_label(project.title.clone())
                .flex()
                .items_center()
                .gap(px(12.))
                .py(px(8.))
                .border_b_1()
                .border_color(p.line)
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(project.title.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(13.))
                                .text_color(p.muted)
                                .child(project.description.clone()),
                        ),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(p.muted)
                        .child(format!("{} downloads", project.downloads)),
                )
                .child(install)
        });
    let heading = if modded {
        "Find mods on Modrinth"
    } else {
        "Find plugins on Modrinth"
    };
    card("modrinth-card", heading, p)
        .child(
            div()
                .flex()
                .gap(px(8.))
                .child(
                    div()
                        .id("modrinth-query")
                        .test_support()
                        .flex_1()
                        .child(Input::new(&view.catalog.query).aria_label("Search Modrinth")),
                )
                .child(
                    button("modrinth-search", "Search", IconName::Search, p)
                        .bg(p.accent)
                        .text_color(white())
                        .on_click(
                            cx.listener(|this, _, window, cx| this.search_modrinth(window, cx)),
                        ),
                ),
        )
        .children(results)
        .into_any_element()
}
