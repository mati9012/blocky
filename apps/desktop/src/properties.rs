use blocky_core::properties;
use blocky_core::servers::GameSettings;
use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::{
    AnyElement, Context, Entity, FontWeight, IntoElement, ParentElement, Role, SharedString,
    Styled, TestSupportExt, Window, div, prelude::*, px, white,
};

use crate::create::{card, game_card};
use crate::{Blocky, Page, Palette};

const GENERAL: [(&str, &str, &str); 3] = [
    ("motd", "Message of the day", "A Minecraft Server"),
    ("max-players", "Max players", "20"),
    ("server-port", "Port", "25565"),
];

pub struct Editor {
    pub server: String,
    pub settings: GameSettings,
    fields: Vec<(String, Entity<InputState>)>,
    pub message: Option<(SharedString, bool)>,
    confirm: Entity<InputState>,
    pub refusal: Option<SharedString>,
}

impl Blocky {
    pub fn open_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(server) = self.selected_server().map(|server| server.name.clone()) else {
            return;
        };
        let pairs = match properties::read(&self.home, &server) {
            Ok(pairs) => pairs,
            Err(error) => {
                self.supervisor.note(&server, format!("! {error}"));
                cx.notify();
                return;
            }
        };
        let settings = GameSettings::from_pairs(&pairs);
        let game_keys: Vec<String> = settings.pairs().into_iter().map(|(key, _)| key).collect();
        let value = |key: &str| pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
        let general = GENERAL.iter().map(|(key, _, fallback)| {
            (key.to_string(), value(key).unwrap_or(fallback.to_string()))
        });
        let others = pairs
            .iter()
            .filter(|(key, _)| {
                !game_keys.contains(key) && !GENERAL.iter().any(|(known, ..)| known == key)
            })
            .cloned();
        let fields = general
            .chain(others)
            .map(|(key, value)| {
                let input = cx.new(|cx| InputState::new(window, cx).default_value(value));
                (key, input)
            })
            .collect();
        let confirm = cx
            .new(|cx| InputState::new(window, cx).placeholder(format!("Type {server} to confirm")));
        self.editor = Some(Editor {
            server,
            settings,
            fields,
            message: None,
            confirm,
            refusal: None,
        });
        self.page = Page::Properties;
        cx.notify();
    }

    pub fn save_properties(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = self.editor.as_ref() else {
            return;
        };
        let mut changes = editor.settings.pairs();
        changes.extend(
            editor
                .fields
                .iter()
                .map(|(key, input)| (key.clone(), input.read(cx).value().to_string())),
        );
        let server = editor.server.clone();
        let message = match properties::write(&self.home, &server, &changes) {
            Ok(()) if self.is_running(&server) => (
                format!("Saved. Restart {server} to apply the changes").into(),
                true,
            ),
            Ok(()) => ("Saved".into(), true),
            Err(error) => (error.to_string().into(), false),
        };
        if let Some(editor) = self.editor.as_mut() {
            editor.message = Some(message);
        }
        cx.notify();
    }

    fn delete_server(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor.as_mut() else {
            return;
        };
        let server = editor.server.clone();
        if editor.confirm.read(cx).value() != server {
            editor.refusal = Some(format!("Type {server} to confirm").into());
            return cx.notify();
        }
        if let Err(error) = blocky_core::servers::remove(&self.home, &server) {
            editor.refusal = Some(error.to_string().into());
            return cx.notify();
        }
        self.servers.retain(|known| known.name != server);
        self.selected = None;
        self.editor = None;
        self.go(Page::Home, window, cx);
    }
}

fn input_row(key: &str, label: &str, input: &Entity<InputState>, p: &Palette) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .child(
            div()
                .w(px(180.))
                .flex_none()
                .text_size(px(13.))
                .text_color(p.muted)
                .child(label.to_string()),
        )
        .child(
            div()
                .id(SharedString::from(format!("prop-{key}")))
                .test_support()
                .flex_1()
                .child(Input::new(input)),
        )
}

pub fn render(view: &Blocky, p: &Palette, cx: &mut Context<Blocky>) -> AnyElement {
    let Some(editor) = view.editor.as_ref() else {
        return div().into_any_element();
    };
    let (general, others) = editor.fields.split_at(GENERAL.len());
    let general_card = card("properties-general", "General", p).flex_1().children(
        general
            .iter()
            .zip(GENERAL)
            .map(|((key, input), (_, label, _))| input_row(key, label, input, p)),
    );
    let others_card = card("properties-other", "Other properties", p).child(
        div().grid().grid_cols(2).gap(px(10.)).children(
            others
                .iter()
                .map(|(key, input)| input_row(key, key, input, p)),
        ),
    );
    let game = game_card("properties-game", editor.settings, p, cx, |this| {
        this.editor.as_mut().map(|editor| &mut editor.settings)
    });
    let save = div()
        .id("properties-save")
        .role(Role::Button)
        .test_support()
        .aria_label("Save")
        .h(px(44.))
        .px(px(22.))
        .rounded(px(12.))
        .flex()
        .items_center()
        .gap(px(10.))
        .bg(p.accent)
        .text_color(white())
        .font_weight(FontWeight::BOLD)
        .cursor_pointer()
        .hover(|s| s.opacity(0.88))
        .child(Icon::new(IconName::Check).size(px(18.)))
        .child("Save")
        .on_click(cx.listener(|this, _, _, cx| this.save_properties(cx)));
    div()
        .id("properties-page")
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
                        .child(format!("{} settings", editor.server)),
                )
                .children(editor.message.clone().map(|(text, ok)| {
                    div()
                        .id("properties-message")
                        .test_support()
                        .aria_label(text.clone())
                        .text_size(px(13.))
                        .text_color(if ok { p.ok } else { p.warn })
                        .child(text)
                }))
                .child(save),
        )
        .child(div().flex().gap(px(16.)).child(game).child(general_card))
        .child(others_card)
        .child(
            card("delete-card", "Delete server", p)
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(p.muted)
                        .child("Removes the server folder, its backups, stats and activity. This cannot be undone. Stop the server first."),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .child(
                            div()
                                .id("delete-name")
                                .test_support()
                                .flex_1()
                                .child(Input::new(&editor.confirm)),
                        )
                        .child(
                            div()
                                .id("delete-server")
                                .role(Role::Button)
                                .test_support()
                                .aria_label("Delete server")
                                .h(px(40.))
                                .px(px(18.))
                                .rounded(px(12.))
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .bg(p.warn)
                                .text_color(p.bg)
                                .font_weight(FontWeight::BOLD)
                                .cursor_pointer()
                                .hover(|s| s.opacity(0.88))
                                .child(Icon::new(IconName::Trash).size(px(16.)))
                                .child("Delete server")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.delete_server(window, cx)
                                })),
                        ),
                )
                .children(editor.refusal.clone().map(|text| {
                    div()
                        .id("delete-message")
                        .test_support()
                        .aria_label(text.clone())
                        .text_size(px(13.))
                        .text_color(p.warn)
                        .child(text)
                })),
        )
        .into_any_element()
}
