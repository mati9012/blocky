use std::path::PathBuf;

use blocky_core::files::{self, Entry, Transfer};
use blocky_core::servers::Error;
use gpui_kit::assets::IconName;
use gpui_kit::base::ObservedElement;
use gpui_kit::component::Icon;
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::{
    AnyElement, Context, Div, Entity, ExternalPaths, FontWeight, IntoElement, ParentElement,
    PathPromptOptions, PromptLevel, Role, SharedString, Stateful, Styled, TestSupportExt, Window,
    div, prelude::*, px, white,
};

use crate::{Blocky, Palette};

pub struct Browser {
    pub server: String,
    pub folder: String,
    pub entries: Vec<Entry>,
    pub editing: Option<(String, Entity<TextareaState>)>,
    pub message: Option<(SharedString, bool)>,
    ask: Option<(Ask, Entity<InputState>)>,
}

#[derive(Clone)]
enum Ask {
    NewFolder,
    Rename(String),
    Transfer(String, Transfer),
}

#[derive(Clone)]
enum Op {
    NewFolder(String),
    Rename(String, String),
    Transfer(String, String, Transfer),
    Delete(String),
    Upload(PathBuf, String),
    Download(String, PathBuf),
}

impl Blocky {
    pub fn open_files(&mut self, folder: &str) {
        let Some(server) = self.selected_server().map(|server| server.name.clone()) else {
            self.browser = None;
            return;
        };
        let (entries, message) = match files::list(&self.home, &server, folder) {
            Ok(entries) => (entries, None),
            Err(error) => (Vec::new(), Some((error.to_string().into(), false))),
        };
        self.browser = Some(Browser {
            server,
            folder: folder.to_string(),
            entries,
            editing: None,
            message,
            ask: None,
        });
    }

    fn browser_path(&self, file: &str) -> String {
        let folder = self.browser.as_ref().map_or("", |b| b.folder.as_str());
        if folder.is_empty() {
            file.to_string()
        } else {
            format!("{folder}/{file}")
        }
    }

    pub fn open_entry(&mut self, entry: &Entry, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.browser_path(&entry.name);
        if entry.folder {
            self.open_files(&path);
            return cx.notify();
        }
        let Some(browser) = self.browser.as_mut() else {
            return;
        };
        match files::read_text(&self.home, &browser.server, &path) {
            Ok(text) => {
                let editor = cx.new(|cx| TextareaState::new(window, cx).default_value(text));
                browser.editing = Some((path, editor));
                browser.message = None;
            }
            Err(error) => browser.message = Some((error.to_string().into(), false)),
        }
        cx.notify();
    }

    pub fn save_file(&mut self, cx: &mut Context<Self>) {
        let Some(browser) = self.browser.as_ref() else {
            return;
        };
        let Some((path, editor)) = browser.editing.as_ref() else {
            return;
        };
        let text = editor.read(cx).value().to_string();
        let server = browser.server.clone();
        let message = match files::write_text(&self.home, &server, path, &text) {
            Ok(()) if self.is_running(&server) => (
                format!("Saved. Restart {server} to apply the changes").into(),
                true,
            ),
            Ok(()) => ("Saved".into(), true),
            Err(error) => (error.to_string().into(), false),
        };
        if let Some(browser) = self.browser.as_mut() {
            browser.message = Some(message);
        }
        cx.notify();
    }

    fn ask(&mut self, ask: Ask, window: &mut Window, cx: &mut Context<Self>) {
        let value = match &ask {
            Ask::Rename(path) => path.rsplit('/').next().unwrap_or_default().to_string(),
            _ => String::new(),
        };
        let input = cx.new(|cx| InputState::new(window, cx).default_value(value));
        if let Some(browser) = self.browser.as_mut() {
            browser.ask = Some((ask, input));
        }
        cx.notify();
    }

    fn answer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((ask, input)) = self.browser.as_mut().and_then(|b| b.ask.take()) else {
            return;
        };
        let typed = input.read(cx).value().trim().to_string();
        let op = match ask {
            Ask::NewFolder => Op::NewFolder(self.browser_path(&typed)),
            Ask::Rename(path) => Op::Rename(path, typed),
            Ask::Transfer(path, mode) => Op::Transfer(path, typed, mode),
        };
        self.perform(vec![op], window, cx);
    }

    pub fn upload(&mut self, paths: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        let folder = self
            .browser
            .as_ref()
            .map(|b| b.folder.clone())
            .unwrap_or_default();
        let ops = paths
            .into_iter()
            .map(|path| Op::Upload(path, folder.clone()))
            .collect();
        self.perform(ops, window, cx);
    }

    fn choose_uploads(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: true,
            multiple: true,
            prompt: Some("Upload".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = chosen.await {
                this.update_in(cx, |this, window, cx| this.upload(paths, window, cx))
                    .ok();
            }
        })
        .detach();
    }

    fn choose_download(&mut self, path: String, window: &mut Window, cx: &mut Context<Self>) {
        let name = path.rsplit('/').next().unwrap_or_default().to_string();
        let directory = std::env::home_dir().unwrap_or_default().join("Downloads");
        let chosen = cx.prompt_for_new_path(&directory, Some(&name));
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(local))) = chosen.await {
                this.update_in(cx, |this, window, cx| {
                    this.perform(vec![Op::Download(path, local)], window, cx)
                })
                .ok();
            }
        })
        .detach();
    }

    fn confirm_delete(&mut self, path: String, window: &mut Window, cx: &mut Context<Self>) {
        let answer = window.prompt(
            PromptLevel::Warning,
            &format!("Delete {path}?"),
            Some("This cannot be undone."),
            &["Delete", "Cancel"],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            if answer.await == Ok(0) {
                this.update_in(cx, |this, window, cx| {
                    this.perform(vec![Op::Delete(path)], window, cx)
                })
                .ok();
            }
        })
        .detach();
    }

    fn perform(&mut self, ops: Vec<Op>, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            for op in ops {
                let mut overwrite = matches!(op, Op::Download(..));
                loop {
                    let Ok(result) = this.update(cx, |this, _| this.run(&op, overwrite)) else {
                        return;
                    };
                    let existing = match result {
                        Err(Error::FileExists(existing)) if !overwrite => existing,
                        result => {
                            this.update(cx, |this, cx| this.finish(result, cx)).ok();
                            break;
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
                    if answer.await != Ok(0) {
                        this.update(cx, |this, cx| {
                            this.finish(Ok(format!("Kept {existing}")), cx)
                        })
                        .ok();
                        break;
                    }
                    overwrite = true;
                }
            }
        })
        .detach();
    }

    fn run(&self, op: &Op, overwrite: bool) -> Result<String, Error> {
        let Some(browser) = self.browser.as_ref() else {
            return Ok(String::new());
        };
        let (home, server) = (&self.home, browser.server.as_str());
        Ok(match op {
            Op::NewFolder(path) => {
                files::create_folder(home, server, path)?;
                format!("Created folder {path}")
            }
            Op::Rename(path, name) => {
                let target = files::rename(home, server, path, name, overwrite)?;
                format!("Renamed {path} to {target}")
            }
            Op::Transfer(path, folder, mode) => {
                let target = files::transfer(home, server, path, folder, *mode, overwrite)?;
                match mode {
                    Transfer::Move => format!("Moved {path} to {target}"),
                    Transfer::Copy => format!("Copied {path} to {target}"),
                }
            }
            Op::Delete(path) => {
                files::remove(home, server, path)?;
                format!("Deleted {path}")
            }
            Op::Upload(local, folder) => {
                let target = files::upload(home, server, local, folder, overwrite)?;
                format!("Uploaded {target}")
            }
            Op::Download(path, local) => {
                files::download(home, server, path, local, overwrite)?;
                format!("Downloaded {path} to {}", local.display())
            }
        })
    }

    fn finish(&mut self, result: Result<String, Error>, cx: &mut Context<Self>) {
        let folder = self
            .browser
            .as_ref()
            .map(|b| b.folder.clone())
            .unwrap_or_default();
        self.open_files(&folder);
        if let Some(browser) = self.browser.as_mut() {
            browser.message = Some(match result {
                Ok(text) => (text.into(), true),
                Err(error) => (error.to_string().into(), false),
            });
        }
        cx.notify();
    }
}

pub(crate) fn button(
    id: impl Into<SharedString>,
    label: &'static str,
    glyph: IconName,
    p: &Palette,
) -> ObservedElement<Stateful<Div>> {
    let track = p.track;
    div()
        .id(gpui_kit::ElementId::Name(id.into()))
        .role(Role::Button)
        .test_support()
        .aria_label(label)
        .h(px(34.))
        .px(px(12.))
        .rounded(px(10.))
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(13.))
        .cursor_pointer()
        .hover(move |s| s.bg(track))
        .child(Icon::new(glyph).size(px(16.)))
        .child(label)
}

fn icon_button(
    id: String,
    label: &'static str,
    glyph: IconName,
    p: &Palette,
) -> ObservedElement<Stateful<Div>> {
    let (muted, text, track) = (p.muted, p.text, p.track);
    div()
        .id(gpui_kit::ElementId::Name(id.into()))
        .role(Role::Button)
        .test_support()
        .aria_label(label)
        .size(px(30.))
        .rounded(px(8.))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .text_color(muted)
        .hover(move |s| s.text_color(text).bg(track))
        .child(Icon::new(glyph).size(px(16.)))
}

fn message(browser: &Browser, p: &Palette) -> Option<impl IntoElement> {
    browser.message.clone().map(|(text, ok)| {
        div()
            .id("files-message")
            .test_support()
            .aria_label(text.clone())
            .text_size(px(13.))
            .text_color(if ok { p.ok } else { p.warn })
            .child(text)
    })
}

pub(crate) fn size(bytes: u64) -> String {
    match bytes {
        0..1024 => format!("{bytes} B"),
        1024..1048576 => format!("{:.1} KB", bytes as f64 / 1024.),
        _ => format!("{:.1} MB", bytes as f64 / 1048576.),
    }
}

pub fn render(view: &Blocky, p: &Palette, cx: &mut Context<Blocky>) -> AnyElement {
    let heading = div().text_size(px(30.)).font_weight(FontWeight::EXTRA_BOLD);
    let Some(browser) = view.browser.as_ref() else {
        return div()
            .p(px(28.))
            .child(heading.child("Files"))
            .child(div().text_color(p.muted).child("No servers yet"))
            .into_any_element();
    };
    if let Some((path, editor)) = browser.editing.as_ref() {
        return div()
            .id("files-editor")
            .test_support()
            .size_full()
            .px(px(20.))
            .pb(px(20.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        button("files-back", "Back", IconName::ArrowLeft, p).on_click(cx.listener(
                            |this, _, _, cx| {
                                if let Some(browser) = this.browser.as_mut() {
                                    browser.editing = None;
                                    browser.message = None;
                                }
                                cx.notify();
                            },
                        )),
                    )
                    .child(heading.flex_1().child(path.clone()))
                    .children(message(browser, p))
                    .child(
                        button("files-save", "Save", IconName::Check, p)
                            .bg(p.accent)
                            .text_color(white())
                            .font_weight(FontWeight::BOLD)
                            .on_click(cx.listener(|this, _, _, cx| this.save_file(cx))),
                    ),
            )
            .child(
                div()
                    .id("files-text")
                    .test_support()
                    .flex_1()
                    .min_h_0()
                    .child(Textarea::new(editor).h_full()),
            )
            .into_any_element();
    }
    let mut crumbs = vec![("server".to_string(), String::new())];
    let mut walked = Vec::new();
    for part in browser.folder.split('/').filter(|part| !part.is_empty()) {
        walked.push(part);
        crumbs.push((part.to_string(), walked.join("/")));
    }
    let (text, muted) = (p.text, p.muted);
    let breadcrumbs =
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .children(
                crumbs
                    .into_iter()
                    .enumerate()
                    .map(|(index, (label, target))| {
                        div()
                            .id(SharedString::from(format!("files-crumb-{index}")))
                            .role(Role::Button)
                            .test_support()
                            .aria_label(label.clone())
                            .cursor_pointer()
                            .text_color(muted)
                            .hover(move |s| s.text_color(text))
                            .child(format!("{label} /"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_files(&target);
                                cx.notify();
                            }))
                    }),
            );
    let ask = browser.ask.as_ref().map(|(ask, input)| {
        let label = match ask {
            Ask::NewFolder => "New folder name".to_string(),
            Ask::Rename(path) => format!("New name for {path}"),
            Ask::Transfer(path, Transfer::Move) => format!("Move {path} to folder"),
            Ask::Transfer(path, Transfer::Copy) => format!("Copy {path} to folder"),
        };
        div()
            .id("files-ask")
            .test_support()
            .aria_label(label.clone())
            .p(px(14.))
            .rounded(px(14.))
            .bg(p.tile)
            .border_1()
            .border_color(p.line)
            .flex()
            .items_center()
            .gap(px(12.))
            .child(div().text_size(px(13.)).text_color(p.muted).child(label))
            .child(
                div()
                    .id("files-ask-input")
                    .test_support()
                    .flex_1()
                    .child(Input::new(input)),
            )
            .child(
                button("files-ask-ok", "OK", IconName::Check, p)
                    .on_click(cx.listener(|this, _, window, cx| this.answer(window, cx))),
            )
            .child(
                button("files-ask-cancel", "Cancel", IconName::Close, p).on_click(cx.listener(
                    |this, _, _, cx| {
                        if let Some(browser) = this.browser.as_mut() {
                            browser.ask = None;
                        }
                        cx.notify();
                    },
                )),
            )
    });
    let rows = browser.entries.iter().enumerate().map(|(index, entry)| {
        let path = view.browser_path(&entry.name);
        let opened = entry.clone();
        let (rename, moved, copied, download, delete) =
            (path.clone(), path.clone(), path.clone(), path.clone(), path);
        div()
            .id(SharedString::from(format!("file-{index}")))
            .role(Role::Button)
            .test_support()
            .aria_label(entry.name.clone())
            .px(px(12.))
            .py(px(6.))
            .rounded(px(10.))
            .flex()
            .items_center()
            .gap(px(10.))
            .cursor_pointer()
            .hover(|s| s.bg(p.track))
            .child(
                Icon::new(if entry.folder {
                    IconName::Folder
                } else {
                    IconName::File
                })
                .size(px(18.)),
            )
            .child(div().flex_1().child(entry.name.clone()))
            .child(
                div()
                    .w(px(90.))
                    .text_size(px(12.))
                    .text_color(p.muted)
                    .child(if entry.folder {
                        String::new()
                    } else {
                        size(entry.size)
                    }),
            )
            .child(
                icon_button(
                    format!("file-rename-{index}"),
                    "Rename",
                    IconName::Pencil,
                    p,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.ask(Ask::Rename(rename.clone()), window, cx)
                })),
            )
            .child(
                icon_button(
                    format!("file-move-{index}"),
                    "Move",
                    IconName::ArrowRight,
                    p,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.ask(Ask::Transfer(moved.clone(), Transfer::Move), window, cx)
                })),
            )
            .child(
                icon_button(format!("file-copy-{index}"), "Copy", IconName::Copy, p).on_click(
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.ask(Ask::Transfer(copied.clone(), Transfer::Copy), window, cx)
                    }),
                ),
            )
            .child(
                icon_button(
                    format!("file-download-{index}"),
                    "Download",
                    IconName::ArrowDown,
                    p,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.choose_download(download.clone(), window, cx)
                })),
            )
            .child(
                icon_button(
                    format!("file-delete-{index}"),
                    "Delete",
                    IconName::Delete,
                    p,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.confirm_delete(delete.clone(), window, cx)
                })),
            )
            .on_click(cx.listener(move |this, _, window, cx| this.open_entry(&opened, window, cx)))
    });
    let empty = browser.entries.is_empty().then(|| {
        div()
            .p(px(12.))
            .text_color(p.muted)
            .child("Empty folder. Drop files here to upload them")
    });
    div()
        .id("files-page")
        .test_support()
        .size_full()
        .px(px(20.))
        .pb(px(20.))
        .flex()
        .flex_col()
        .gap(px(16.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .child(heading.flex_1().child(format!("{} files", browser.server)))
                .children(message(browser, p))
                .child(
                    button("files-new-folder", "New folder", IconName::FolderPlus, p).on_click(
                        cx.listener(|this, _, window, cx| this.ask(Ask::NewFolder, window, cx)),
                    ),
                )
                .child(
                    button("files-upload", "Upload", IconName::ArrowUp, p).on_click(
                        cx.listener(|this, _, window, cx| this.choose_uploads(window, cx)),
                    ),
                ),
        )
        .child(breadcrumbs)
        .children(ask)
        .child(
            div()
                .id("files-list")
                .test_support()
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p(px(8.))
                .rounded(px(20.))
                .bg(p.tile)
                .border_1()
                .border_color(p.line)
                .drag_over::<ExternalPaths>(|style, _, _, _| style.opacity(0.7))
                .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                    this.upload(paths.paths().to_vec(), window, cx)
                }))
                .children(rows)
                .children(empty),
        )
        .into_any_element()
}
