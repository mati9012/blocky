use blocky_core::players::{self, Action};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::{
    AnyElement, Context, Entity, FontWeight, IntoElement, ParentElement, SharedString, Styled,
    TestSupportExt, Window, div, prelude::*, px, white,
};

use crate::create::card;
use crate::files::button;
use crate::{Blocky, Palette};

pub struct Roster {
    pub input: Entity<InputState>,
    pub whitelist: Vec<String>,
    pub message: Option<(SharedString, bool)>,
}

impl Roster {
    pub fn new(window: &mut Window, cx: &mut Context<Blocky>) -> Self {
        Self {
            input: cx.new(|cx| InputState::new(window, cx).placeholder("Player name")),
            whitelist: Vec::new(),
            message: None,
        }
    }
}

impl Blocky {
    pub fn open_players(&mut self) {
        self.roster.message = None;
        self.load_whitelist();
    }

    pub fn load_whitelist(&mut self) {
        self.roster.whitelist = self
            .selected
            .as_ref()
            .and_then(|name| players::whitelist(&self.home, name).ok())
            .unwrap_or_default();
    }

    fn player_action(&mut self, player: &str, action: Action, cx: &mut Context<Self>) {
        let Some(name) = self.selected.clone() else {
            return;
        };
        self.roster.message = Some(if !self.supervisor.is_running(&name) {
            (format!("Start {name} to manage players").into(), false)
        } else {
            match action.command(player) {
                Ok(command) => {
                    self.supervisor.send(&name, &command);
                    (format!("Sent: {command}").into(), true)
                }
                Err(error) => (error.to_string().into(), false),
            }
        });
        cx.notify();
    }

    fn whitelist_typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.roster.input.read(cx).value().trim().to_string();
        if typed.is_empty() {
            return;
        }
        self.player_action(&typed, Action::Allow, cx);
        self.roster
            .input
            .update(cx, |input, cx| input.set_value("", window, cx));
    }
}

pub fn render(view: &Blocky, p: &Palette, cx: &mut Context<Blocky>) -> AnyElement {
    let Some(server) = view.selected_server() else {
        return div().into_any_element();
    };
    let live = view.supervisor.live(&server.name);
    let online = live.and_then(|live| live.players.as_ref());
    let heading = online.map_or("Online".to_string(), |players| {
        format!("Online {} / {}", players.online, players.max)
    });
    let empty = match (live, online) {
        (None, _) => "Start the server to see who is online",
        (Some(_), None) => "The server is not answering yet",
        (Some(_), Some(_)) => "Nobody is online",
    };
    let names = online
        .map(|players| players.names.clone())
        .unwrap_or_default();
    let message = view.roster.message.clone().map(|(text, ok)| {
        div()
            .id("players-message")
            .test_support()
            .aria_label(text.clone())
            .text_size(px(13.))
            .text_color(if ok { p.ok } else { p.warn })
            .child(text)
    });
    let row = |id: String, player: &str| {
        div()
            .id(SharedString::from(id))
            .test_support()
            .aria_label(player.to_string())
            .flex()
            .items_center()
            .gap(px(8.))
            .py(px(6.))
            .border_b_1()
            .border_color(p.line)
            .child(
                div()
                    .flex_1()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(player.to_string()),
            )
    };
    let actions = [
        (Action::Kick, "kick", "Kick", IconName::LogOut),
        (Action::Ban, "ban", "Ban", IconName::Ban),
        (Action::Op, "op", "Op", IconName::Crown),
        (Action::Deop, "deop", "Deop", IconName::ShieldOff),
    ];
    let online_rows = names.iter().enumerate().map(|(index, player)| {
        row(format!("player-{index}"), player).children(actions.map(
            |(action, key, label, glyph)| {
                let target = player.clone();
                button(format!("player-{index}-{key}"), label, glyph, p).on_click(
                    cx.listener(move |this, _, _, cx| this.player_action(&target, action, cx)),
                )
            },
        ))
    });
    let whitelist_rows = view
        .roster
        .whitelist
        .iter()
        .enumerate()
        .map(|(index, player)| {
            let target = player.clone();
            row(format!("whitelisted-{index}"), player).child(
                button(
                    format!("whitelisted-{index}-remove"),
                    "Remove",
                    IconName::UserMinus,
                    p,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.player_action(&target, Action::Disallow, cx)
                })),
            )
        });
    let muted = |text: &'static str| div().text_color(p.muted).child(text);
    div()
        .id("players-page")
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
                        .child(format!("{} players", server.name)),
                )
                .children(message),
        )
        .child(
            card("online-players", "Online", p)
                .child(
                    div()
                        .id("players-heading")
                        .test_support()
                        .aria_label(heading.clone())
                        .text_color(p.muted)
                        .child(heading),
                )
                .when(names.is_empty(), |card| {
                    card.child(
                        muted(empty)
                            .id("players-empty")
                            .test_support()
                            .aria_label(empty),
                    )
                })
                .children(online_rows),
        )
        .child(
            card("whitelist", "Whitelist", p)
                .child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(
                            div()
                                .id("whitelist-input")
                                .test_support()
                                .flex_1()
                                .child(Input::new(&view.roster.input).aria_label("Player name")),
                        )
                        .child(
                            button("whitelist-add", "Add", IconName::UserPlus, p)
                                .bg(p.accent)
                                .text_color(white())
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.whitelist_typed(window, cx)
                                })),
                        ),
                )
                .when(view.roster.whitelist.is_empty(), |card| {
                    card.child(muted("Nobody is whitelisted"))
                })
                .children(whitelist_rows),
        )
        .into_any_element()
}
