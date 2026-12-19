use blocky_core::backups::{self, Backup, EVERY_HOURS, Schedule};
use gpui_kit::assets::IconName;
use gpui_kit::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement, PromptLevel, SharedString, Styled,
    TestSupportExt, Window, div, prelude::*, px, white,
};

use crate::create::card;
use crate::files::{button, size};
use crate::{Blocky, Palette};

pub struct Shelf {
    pub server: String,
    pub list: Vec<Backup>,
    pub message: Option<(SharedString, bool)>,
    pub busy: bool,
    pub schedule: Option<Schedule>,
    pub keep: u32,
}

enum Job {
    Create,
    Restore(String),
    Delete(String),
}

impl Blocky {
    pub fn open_backups(&mut self) {
        let Some(server) = self.selected_server().map(|server| server.name.clone()) else {
            self.shelf = None;
            return;
        };
        let (list, message) = match backups::list(&self.home, &server) {
            Ok(list) => (list, None),
            Err(error) => (Vec::new(), Some((error.to_string().into(), false))),
        };
        let schedule = backups::schedule(&self.home, &server).ok().flatten();
        self.shelf = Some(Shelf {
            server,
            list,
            message,
            busy: false,
            keep: schedule.map_or(10, |schedule| schedule.keep),
            schedule,
        });
    }

    fn set_auto(&mut self, every: Option<u32>, keep: u32, cx: &mut Context<Self>) {
        let Some(shelf) = self.shelf.as_mut() else {
            return;
        };
        shelf.keep = keep.max(1);
        let schedule = every.map(|every_hours| Schedule {
            every_hours,
            keep: shelf.keep,
        });
        if schedule.is_some() || shelf.schedule.is_some() {
            shelf.message = Some(
                match backups::set_schedule(&self.home, &shelf.server, schedule) {
                    Ok(()) => {
                        shelf.schedule = schedule;
                        let text = match schedule {
                            Some(Schedule { every_hours, keep }) => {
                                format!("Automatic backups every {every_hours} h, keeping {keep}")
                            }
                            None => "Automatic backups off".to_string(),
                        };
                        (text.into(), true)
                    }
                    Err(error) => (error.to_string().into(), false),
                },
            );
        }
        cx.notify();
    }

    fn ask_backup(&mut self, job: Job, window: &mut Window, cx: &mut Context<Self>) {
        let (question, detail, verb) = match &job {
            Job::Restore(name) => (
                format!("Restore {name}?"),
                "The server folder is replaced. Its current state is saved as a new backup first.",
                "Restore",
            ),
            Job::Delete(name) => (
                format!("Delete backup {name}?"),
                "This cannot be undone.",
                "Delete",
            ),
            Job::Create => return self.run_backup(job, window, cx),
        };
        let answer = window.prompt(
            PromptLevel::Warning,
            &question,
            Some(detail),
            &[verb, "Cancel"],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            if answer.await == Ok(0) {
                this.update_in(cx, |this, window, cx| this.run_backup(job, window, cx))
                    .ok();
            }
        })
        .detach();
    }

    fn run_backup(&mut self, job: Job, window: &mut Window, cx: &mut Context<Self>) {
        let Some(shelf) = self.shelf.as_mut() else {
            return;
        };
        if shelf.busy {
            return;
        }
        shelf.busy = true;
        shelf.message = Some(("Working...".into(), true));
        let (home, server) = (self.home.clone(), shelf.server.clone());
        let task = cx.background_executor().spawn(async move {
            match job {
                Job::Create => backups::create(&home, &server)
                    .map(|backup| format!("Created backup {}", backup.name)),
                Job::Restore(name) => backups::restore(&home, &server, &name).map(|safety| {
                    format!(
                        "Restored {name}. The previous state is backup {}",
                        safety.name
                    )
                }),
                Job::Delete(name) => {
                    backups::remove(&home, &server, &name).map(|()| format!("Deleted {name}"))
                }
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            this.update(cx, |this, cx| {
                this.open_backups();
                if let Some(shelf) = this.shelf.as_mut() {
                    shelf.message = Some(match result {
                        Ok(text) => (text.into(), true),
                        Err(error) => (error.to_string().into(), false),
                    });
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }
}

pub fn render(view: &Blocky, p: &Palette, cx: &mut Context<Blocky>) -> AnyElement {
    let Some(shelf) = view.shelf.as_ref() else {
        return div().into_any_element();
    };
    let message = shelf.message.clone().map(|(text, ok)| {
        div()
            .id("backups-message")
            .test_support()
            .aria_label(text.clone())
            .text_size(px(13.))
            .text_color(if ok { p.ok } else { p.warn })
            .child(text)
    });
    let automatic = auto(shelf, p, cx);
    let rows = shelf.list.iter().enumerate().map(|(index, backup)| {
        let (restore, delete) = (backup.name.clone(), backup.name.clone());
        div()
            .id(SharedString::from(format!("backup-{index}")))
            .test_support()
            .aria_label(backup.name.clone())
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
                    .child(backup.name.clone()),
            )
            .children(backup.automatic.then(|| {
                div()
                    .id(SharedString::from(format!("backup-auto-{index}")))
                    .test_support()
                    .aria_label("Automatic")
                    .text_color(p.muted)
                    .text_size(px(13.))
                    .child("Automatic")
            }))
            .child(
                div()
                    .w(px(90.))
                    .text_color(p.muted)
                    .text_size(px(13.))
                    .child(size(backup.size)),
            )
            .child(
                button(
                    format!("backup-restore-{index}"),
                    "Restore",
                    IconName::RotateCcw,
                    p,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.ask_backup(Job::Restore(restore.clone()), window, cx)
                })),
            )
            .child(
                button(
                    format!("backup-delete-{index}"),
                    "Delete",
                    IconName::Delete,
                    p,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.ask_backup(Job::Delete(delete.clone()), window, cx)
                })),
            )
    });
    let empty = shelf
        .list
        .is_empty()
        .then(|| div().text_color(p.muted).child("No backups yet"));
    div()
        .id("backups-page")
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
                .flex()
                .items_center()
                .gap(px(16.))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(30.))
                        .font_weight(FontWeight::EXTRA_BOLD)
                        .child(format!("{} backups", shelf.server)),
                )
                .children(message)
                .child(
                    button("backup-create", "Create backup", IconName::Plus, p)
                        .bg(p.accent)
                        .text_color(white())
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.ask_backup(Job::Create, window, cx)
                        })),
                ),
        )
        .child(automatic)
        .child(
            card("backup-list", "Backups", p)
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(p.muted)
                        .child("A backup zips the whole server folder. Stop the server before creating or restoring one."),
                )
                .children(empty)
                .children(rows),
        )
        .into_any_element()
}

fn auto(shelf: &Shelf, p: &Palette, cx: &mut Context<Blocky>) -> AnyElement {
    let every = shelf.schedule.map(|schedule| schedule.every_hours);
    let keep = shelf.keep;
    let choice = |id: String, text: String, hours: Option<u32>| {
        let chosen = every == hours;
        div()
            .id(SharedString::from(id))
            .role(gpui_kit::Role::Button)
            .test_support()
            .aria_label(text.clone())
            .h(px(34.))
            .px(px(12.))
            .rounded(px(10.))
            .flex()
            .items_center()
            .text_size(px(13.))
            .cursor_pointer()
            .border_1()
            .border_color(p.line)
            .when(chosen, |this| this.bg(p.accent).text_color(white()))
            .child(text)
            .on_click(cx.listener(move |this, _, _, cx| this.set_auto(hours, keep, cx)))
    };
    let choices = std::iter::once(choice("auto-every-off".into(), "Off".into(), None)).chain(
        EVERY_HOURS.iter().map(|&hours| {
            choice(
                format!("auto-every-{hours}"),
                format!("{hours} h"),
                Some(hours),
            )
        }),
    );
    card("auto-card", "Automatic backups", p)
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.muted)
                .child("Backs up the running server without stopping it and deletes the oldest automatic backups. Manual backups stay."),
        )
        .child(div().flex().flex_wrap().gap(px(8.)).children(choices))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .text_size(px(13.))
                .child("Keep")
                .child(
                    button("auto-keep-less", "Fewer", IconName::Minus, p).on_click(cx.listener(
                        move |this, _, _, cx| this.set_auto(every, keep.saturating_sub(1), cx),
                    )),
                )
                .child(
                    div()
                        .id("auto-keep")
                        .test_support()
                        .aria_label(keep.to_string())
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format!("{keep} backups")),
                )
                .child(
                    button("auto-keep-more", "More", IconName::Plus, p).on_click(cx.listener(
                        move |this, _, _, cx| this.set_auto(every, keep + 1, cx),
                    )),
                ),
        )
        .into_any_element()
}
