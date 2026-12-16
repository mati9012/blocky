use std::sync::Arc;

use blocky_core::logs;
use gpui_kit::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement, Role, SharedString, Styled,
    TestSupportExt, div, prelude::*, px, uniform_list,
};

use crate::create::card;
use crate::{Blocky, Page, Palette};

pub struct Viewer {
    pub server: String,
    pub files: Vec<String>,
    pub file: Option<String>,
    pub lines: Arc<Vec<SharedString>>,
    pub error: Option<SharedString>,
}

impl Blocky {
    pub fn go(&mut self, page: Page, cx: &mut Context<Self>) {
        if page == Page::Activity {
            self.open_logs(None);
        }
        self.page = page;
        cx.notify();
    }

    pub fn open_logs(&mut self, file: Option<String>) {
        let Some(server) = self.selected_server().map(|server| server.name.clone()) else {
            self.viewer = None;
            return;
        };
        let loaded = logs::list(&self.home, &server).and_then(|files| {
            let file = file.or_else(|| files.first().cloned());
            let text = match &file {
                Some(file) => logs::read(&self.home, &server, file)?,
                None => String::new(),
            };
            Ok((files, file, text))
        });
        self.viewer = Some(match loaded {
            Ok((files, file, text)) => Viewer {
                server,
                files,
                file,
                lines: Arc::new(text.lines().map(|line| line.to_string().into()).collect()),
                error: None,
            },
            Err(error) => Viewer {
                server,
                files: Vec::new(),
                file: None,
                lines: Arc::default(),
                error: Some(error.to_string().into()),
            },
        });
    }
}

pub fn render(view: &Blocky, p: &Palette, cx: &mut Context<Blocky>) -> AnyElement {
    let heading = div().text_size(px(30.)).font_weight(FontWeight::EXTRA_BOLD);
    let Some(viewer) = view.viewer.as_ref() else {
        return div()
            .p(px(28.))
            .child(heading.child("Activity"))
            .child(div().text_color(p.muted).child("No servers yet"))
            .into_any_element();
    };
    let (text, bg, muted, track) = (p.text, p.bg, p.muted, p.track);
    let files = card("log-files", "Log files", p)
        .w(px(260.))
        .flex_none()
        .overflow_y_scroll()
        .children(viewer.files.iter().enumerate().map(|(index, file)| {
            let current = viewer.file.as_ref() == Some(file);
            let target = file.clone();
            div()
                .id(SharedString::from(format!("log-file-{index}")))
                .role(Role::Button)
                .test_support()
                .aria_label(file.clone())
                .px(px(12.))
                .py(px(8.))
                .rounded(px(10.))
                .cursor_pointer()
                .text_size(px(13.))
                .when(current, |d| d.bg(text).text_color(bg))
                .when(!current, |d| {
                    d.text_color(muted)
                        .hover(move |s| s.text_color(text).bg(track))
                })
                .child(file.clone())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.open_logs(Some(target.clone()));
                    cx.notify();
                }))
        }));
    let empty = match (&viewer.error, viewer.files.is_empty()) {
        (Some(error), _) => Some(error.clone()),
        (None, true) => Some("No logs yet. Start the server to create latest.log".into()),
        (None, false) => None,
    };
    let lines = viewer.lines.clone();
    let content = card("log-content", "Log", p)
        .flex_1()
        .min_w_0()
        .children(empty.map(|message| {
            div()
                .id("log-empty")
                .test_support()
                .aria_label(message.clone())
                .text_color(p.warn)
                .child(message)
        }))
        .child(
            uniform_list("log-lines", lines.len(), move |range, _, _| {
                range
                    .map(|index| {
                        div()
                            .id(SharedString::from(format!("log-line-{index}")))
                            .test_support()
                            .aria_label(lines[index].clone())
                            .text_size(px(12.))
                            .font_family("Menlo")
                            .whitespace_nowrap()
                            .child(lines[index].clone())
                    })
                    .collect()
            })
            .flex_1(),
        );
    div()
        .id("activity-page")
        .test_support()
        .size_full()
        .px(px(20.))
        .pb(px(20.))
        .flex()
        .flex_col()
        .gap(px(16.))
        .child(heading.child(format!("{} logs", viewer.server)))
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .gap(px(16.))
                .child(files)
                .child(content),
        )
        .into_any_element()
}
