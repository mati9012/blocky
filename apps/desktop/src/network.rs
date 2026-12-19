use blocky_core::network::{self, Addresses};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::{
    AnyElement, ClipboardItem, Context, Entity, FontWeight, IntoElement, ParentElement,
    SharedString, Styled, TestSupportExt, Window, div, prelude::*, px, white,
};

use crate::create::{block_on, card};
use crate::files::button;
use crate::{Blocky, Palette};

pub struct Signpost {
    pub server: String,
    pub addresses: Option<Addresses>,
    pub public: Option<String>,
    pub port: Entity<InputState>,
    pub message: Option<(SharedString, bool)>,
}

impl Blocky {
    pub fn open_network(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(server) = self.selected.clone() else {
            self.signpost = None;
            return;
        };
        let (addresses, message) = match network::addresses(&self.home, &server) {
            Ok(addresses) => (Some(addresses), None),
            Err(error) => (None, Some((error.to_string().into(), false))),
        };
        let current = addresses
            .as_ref()
            .map(|addresses| addresses.port.to_string())
            .unwrap_or_default();
        self.signpost = Some(Signpost {
            server,
            addresses,
            public: None,
            port: cx.new(|cx| InputState::new(window, cx).default_value(current)),
            message,
        });
    }

    fn show_public(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(signpost) = self.signpost.as_ref() else {
            return;
        };
        let (home, sources, server) = (
            self.home.clone(),
            self.sources.clone(),
            signpost.server.clone(),
        );
        let task = cx
            .background_executor()
            .spawn(async move { block_on(network::public_address(&home, &sources, &server)) });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            this.update(cx, |this, cx| {
                if let Some(signpost) = this.signpost.as_mut() {
                    match result {
                        Ok(address) => signpost.public = Some(address),
                        Err(error) => signpost.message = Some((error.to_string().into(), false)),
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn change_port(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(signpost) = self.signpost.as_ref() else {
            return;
        };
        let typed = signpost.port.read(cx).value().trim().to_string();
        let server = signpost.server.clone();
        let result = typed
            .parse::<u16>()
            .map_err(|_| format!("{typed} is not a port from 1 to 65535"))
            .and_then(|port| {
                network::set_port(&self.home, &server, port)
                    .map(|()| format!("Port changed to {port}"))
                    .map_err(|error| error.to_string())
            });
        self.open_network(window, cx);
        if let Some(signpost) = self.signpost.as_mut() {
            signpost.message = Some(match result {
                Ok(text) => (text.into(), true),
                Err(text) => (text.into(), false),
            });
        }
        cx.notify();
    }
}

fn row(
    id: &'static str,
    label: &'static str,
    address: Option<String>,
    empty: &'static str,
    p: &Palette,
    cx: &mut Context<Blocky>,
) -> impl IntoElement {
    let copy = address.clone().map(|address| {
        button(format!("{id}-copy"), "Copy", IconName::Copy, p).on_click(cx.listener(
            move |_, _, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(address.clone())),
        ))
    });
    let shown = address.unwrap_or_else(|| empty.to_string());
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .py(px(8.))
        .border_b_1()
        .border_color(p.line)
        .child(
            div()
                .w(px(160.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(label),
        )
        .child(
            div()
                .id(id)
                .test_support()
                .aria_label(shown.clone())
                .flex_1()
                .child(shown),
        )
        .children(copy)
}

pub fn render(view: &Blocky, p: &Palette, cx: &mut Context<Blocky>) -> AnyElement {
    let Some(signpost) = view.signpost.as_ref() else {
        return div().into_any_element();
    };
    let message = signpost.message.clone().map(|(text, ok)| {
        div()
            .id("network-message")
            .test_support()
            .aria_label(text.clone())
            .text_size(px(13.))
            .text_color(if ok { p.ok } else { p.warn })
            .child(text)
    });
    let addresses = signpost.addresses.clone();
    let port = addresses.as_ref().map_or(0, |addresses| addresses.port);
    let show = signpost.public.is_none().then(|| {
        button("public-show", "Show public address", IconName::Globe, p)
            .on_click(cx.listener(|this, _, window, cx| this.show_public(window, cx)))
    });
    div()
        .id("network-page")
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
                        .child(format!("{} network", signpost.server)),
                )
                .children(message),
        )
        .child(
            card("join-addresses", "Join addresses", p)
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(p.muted)
                        .child("Players type one of these in Minecraft under Multiplayer, Add Server."),
                )
                .child(row(
                    "address-local",
                    "This computer",
                    addresses.as_ref().map(|addresses| addresses.local.clone()),
                    "",
                    p,
                    cx,
                ))
                .child(row(
                    "address-lan",
                    "Home network",
                    addresses.as_ref().and_then(|addresses| addresses.lan.clone()),
                    "Not connected to a network",
                    p,
                    cx,
                ))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .child(div().flex_1().child(row(
                            "address-public",
                            "Internet",
                            signpost.public.clone(),
                            "",
                            p,
                            cx,
                        )))
                        .children(show),
                )
                .child(
                    div()
                        .id("forward-port")
                        .test_support()
                        .aria_label(port.to_string())
                        .text_size(px(13.))
                        .text_color(p.muted)
                        .child(format!(
                            "Friends on the internet can join only after port {port} is forwarded to this computer on your router."
                        )),
                ),
        )
        .child(
            card("port-card", "Minecraft port", p)
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(p.muted)
                        .child("Stop the server before changing its port."),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(
                            div()
                                .id("port-input")
                                .test_support()
                                .w(px(160.))
                                .child(Input::new(&signpost.port).aria_label("Minecraft port")),
                        )
                        .child(
                            button("port-save", "Change port", IconName::Check, p)
                                .bg(p.accent)
                                .text_color(white())
                                .on_click(
                                    cx.listener(|this, _, window, cx| this.change_port(window, cx)),
                                ),
                        ),
                ),
        )
        .into_any_element()
}
