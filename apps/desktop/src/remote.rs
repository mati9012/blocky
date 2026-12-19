use std::sync::mpsc::{Receiver, Sender, channel};

use blocky_core::remote::{self, Panel, RemoteServer};
use blocky_core::servers::Error;
use futures_util::{SinkExt, StreamExt};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme, Icon};
use gpui_kit::{
    AnyElement, Context, Entity, FontWeight, IntoElement, ParentElement, Role, SharedString,
    Styled, Subscription, TestSupportExt, Window, div, prelude::*, px, white,
};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::header::COOKIE;

use crate::create::{block_on, card};
use crate::files::button;
use crate::{Blocky, Page, Palette};

pub struct Remotes {
    pub panels: Vec<(Panel, Result<Vec<RemoteServer>, String>)>,
    pub address: Entity<InputState>,
    pub username: Entity<InputState>,
    pub password: Entity<InputState>,
    pub code: Entity<InputState>,
    pub needs_code: bool,
    pub message: Option<SharedString>,
    pub console: Option<RemoteConsole>,
    command: Entity<InputState>,
    _command_events: Subscription,
}

pub struct RemoteConsole {
    pub panel: Panel,
    pub server: String,
    pub status: String,
    pub lines: Vec<String>,
    pub message: Option<SharedString>,
    pub scroll: gpui_kit::ScrollHandle,
    feed: Receiver<Feed>,
    commands: UnboundedSender<String>,
}

enum Feed {
    Log(String),
    Status(String),
    Closed(String),
}

impl Remotes {
    pub fn new(window: &mut Window, cx: &mut Context<Blocky>) -> Self {
        let input = |placeholder: &'static str, window: &mut Window, cx: &mut Context<Blocky>| {
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
        };
        let command = input("Type a command...", window, cx);
        let command_events = cx.subscribe_in(&command, window, |this, _, event, window, cx| {
            if let InputEvent::PressEnter { .. } = event {
                this.send_remote_command(window, cx);
            }
        });
        Self {
            panels: Vec::new(),
            address: input("https://panel.example.com:8080", window, cx),
            username: input("Username", window, cx),
            password: cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder("Password")
                    .masked(true)
            }),
            code: input("6-digit code", window, cx),
            needs_code: false,
            message: None,
            console: None,
            command,
            _command_events: command_events,
        }
    }
}

async fn watch(
    request: tokio_tungstenite::tungstenite::handshake::client::Request,
    feed: Sender<Feed>,
    mut commands: UnboundedReceiver<String>,
) {
    let mut socket = match tokio_tungstenite::connect_async(request).await {
        Ok((socket, _)) => socket,
        Err(error) => {
            let _ = feed.send(Feed::Closed(format!("Cannot open the console: {error}")));
            return;
        }
    };
    loop {
        tokio::select! {
            incoming = socket.next() => match incoming {
                Some(Ok(Message::Text(text))) => {
                    let event: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
                    let update = match (event["log"].as_str(), event["status"].as_str()) {
                        (Some(line), _) => Feed::Log(line.to_string()),
                        (_, Some(status)) => Feed::Status(status.to_string()),
                        _ => continue,
                    };
                    if feed.send(update).is_err() {
                        return;
                    }
                }
                Some(Ok(_)) => {}
                _ => {
                    let _ = feed.send(Feed::Closed("The panel closed the console".into()));
                    return;
                }
            },
            command = commands.recv() => match command {
                Some(command) => {
                    let body = serde_json::json!({ "command": command }).to_string();
                    if socket.send(Message::Text(body.into())).await.is_err() {
                        return;
                    }
                }
                None => return,
            },
        }
    }
}

fn open_console(panel: &Panel, server: &str) -> Result<RemoteConsole, String> {
    let mut request = panel
        .console_url(server)
        .into_client_request()
        .map_err(|error| error.to_string())?;
    let cookie = panel.cookie().parse().map_err(|_| "bad session token")?;
    request.headers_mut().insert(COOKIE, cookie);
    let (feed, updates) = channel();
    let (commands, typed) = unbounded_channel();
    std::thread::spawn(move || block_on(watch(request, feed, typed)));
    Ok(RemoteConsole {
        panel: panel.clone(),
        server: server.to_string(),
        status: String::new(),
        lines: Vec::new(),
        message: None,
        scroll: gpui_kit::ScrollHandle::new(),
        feed: updates,
        commands,
    })
}

impl Blocky {
    pub fn load_remotes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let panels = remote::panels(&self.home).unwrap_or_default();
        let task = cx.background_executor().spawn(async move {
            block_on(async move {
                let mut loaded = Vec::new();
                for panel in panels {
                    let servers = remote::servers(&panel)
                        .await
                        .map_err(|error| error.to_string());
                    loaded.push((panel, servers));
                }
                loaded
            })
        });
        cx.spawn_in(window, async move |this, cx| {
            let loaded = task.await;
            this.update(cx, |this, cx| {
                this.remotes.panels = loaded;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn connect_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed =
            |input: &Entity<InputState>, cx: &Context<Self>| input.read(cx).value().to_string();
        let remotes = &self.remotes;
        let (address, username, password, code) = (
            typed(&remotes.address, cx),
            typed(&remotes.username, cx),
            typed(&remotes.password, cx),
            typed(&remotes.code, cx),
        );
        let home = self.home.clone();
        let task = cx.background_executor().spawn(async move {
            block_on(remote::sign_in(
                &home, &address, &username, &password, &code,
            ))
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            this.update_in(cx, |this, window, cx| {
                let remotes = &mut this.remotes;
                match result {
                    Ok(panel) => {
                        remotes.needs_code = false;
                        remotes.message = Some(format!("Connected to {}", panel.url).into());
                        for input in [&remotes.password, &remotes.code] {
                            input.update(cx, |input, cx| input.set_value("", window, cx));
                        }
                        this.load_remotes(window, cx);
                    }
                    Err(Error::CodeNeeded) => {
                        remotes.needs_code = true;
                        remotes.message = Some(Error::CodeNeeded.to_string().into());
                    }
                    Err(error) => remotes.message = Some(error.to_string().into()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn forget_panel(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some((panel, _)) = self.remotes.panels.get(index) {
            let _ = remote::forget(&self.home, panel);
            let _forgotten = self.remotes.panels.remove(index);
        }
        cx.notify();
    }

    fn sign_in_again(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some((panel, _)) = self.remotes.panels.get(index) else {
            return;
        };
        let (url, username) = (panel.url.clone(), panel.username.clone());
        let remotes = &self.remotes;
        remotes
            .address
            .update(cx, |input, cx| input.set_value(url, window, cx));
        remotes
            .username
            .update(cx, |input, cx| input.set_value(username, window, cx));
        self.remotes.message = Some("Enter your password to sign in again".into());
        cx.notify();
    }

    fn open_remote(&mut self, panel: usize, server: usize, cx: &mut Context<Self>) {
        let Some((panel, Ok(servers))) = self.remotes.panels.get(panel) else {
            return;
        };
        let Some(server) = servers.get(server) else {
            return;
        };
        match open_console(panel, &server.name) {
            Ok(console) => {
                self.remotes.console = Some(console);
                self.page = Page::RemoteServer;
            }
            Err(error) => self.remotes.message = Some(error.into()),
        }
        cx.notify();
    }

    fn remote_act(&mut self, action: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(console) = self.remotes.console.as_ref() else {
            return;
        };
        let (panel, server) = (console.panel.clone(), console.server.clone());
        let task = cx
            .background_executor()
            .spawn(async move { block_on(remote::act(&panel, &server, action)) });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            this.update(cx, |this, cx| {
                if let Some(console) = this.remotes.console.as_mut() {
                    console.message = result.err().map(|error| error.to_string().into());
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn send_remote_command(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let command = self.remotes.command.read(cx).value().trim().to_string();
        let Some(console) = self.remotes.console.as_mut() else {
            return;
        };
        if command.is_empty() {
            return;
        }
        let _ = console.commands.send(command);
        self.remotes
            .command
            .update(cx, |input, cx| input.set_value("", window, cx));
        cx.notify();
    }

    pub fn poll_remote(&mut self) -> bool {
        let Some(console) = self.remotes.console.as_mut() else {
            return false;
        };
        let mut changed = false;
        while let Ok(update) = console.feed.try_recv() {
            changed = true;
            match update {
                Feed::Log(line) => console.lines.push(line),
                Feed::Status(status) => console.status = status,
                Feed::Closed(reason) => console.message = Some(reason.into()),
            }
        }
        let extra = console.lines.len().saturating_sub(500);
        console.lines.drain(..extra);
        changed
    }
}

fn label(
    id: impl Into<SharedString>,
    text: String,
) -> gpui_kit::base::ObservedElement<gpui_kit::Stateful<gpui_kit::Div>> {
    div()
        .id(gpui_kit::ElementId::Name(id.into()))
        .test_support()
        .aria_label(text.clone())
        .child(text)
}

fn field(id: &'static str, title: &'static str, input: &Entity<InputState>) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(
            div()
                .id(id)
                .test_support()
                .child(Input::new(input).aria_label(title)),
        )
}

pub fn render_panels(view: &Blocky, p: &Palette, cx: &mut Context<Blocky>) -> AnyElement {
    let remotes = &view.remotes;
    let message = remotes.message.clone().map(|text| {
        label("remote-message", text.to_string())
            .text_size(px(13.))
            .text_color(p.muted)
    });
    let connect = card("remote-connect-card", "Connect a panel", p)
        .child(div().text_size(px(13.)).text_color(p.muted).child(
            "Sign in to a Blocky panel running on another computer to see and control its servers.",
        ))
        .child(field("remote-address", "Panel address", &remotes.address))
        .child(field("remote-username", "Username", &remotes.username))
        .child(field("remote-password", "Password", &remotes.password))
        .children(
            remotes
                .needs_code
                .then(|| field("remote-code", "Authenticator code", &remotes.code)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .child(
                    button("remote-connect", "Connect", IconName::Server, p)
                        .bg(p.accent)
                        .text_color(white())
                        .on_click(
                            cx.listener(|this, _, window, cx| this.connect_panel(window, cx)),
                        ),
                )
                .children(message),
        );
    let panels = remotes
        .panels
        .iter()
        .enumerate()
        .map(|(index, (panel, servers))| {
            let rows: AnyElement = match servers {
                Ok(servers) if servers.is_empty() => div()
                    .text_color(p.muted)
                    .child("No servers on this panel")
                    .into_any_element(),
                Ok(servers) => div()
                    .flex()
                    .flex_col()
                    .children(servers.iter().enumerate().map(|(row, server)| {
                        let track = p.track;
                        div()
                            .id(SharedString::from(format!("remote-{index}-{row}")))
                            .role(Role::Button)
                            .test_support()
                            .aria_label(server.name.clone())
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .p(px(10.))
                            .rounded(px(10.))
                            .cursor_pointer()
                            .hover(move |s| s.bg(track))
                            .child(Icon::new(IconName::Server).size(px(16.)))
                            .child(
                                div()
                                    .flex_1()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(server.name.clone()),
                            )
                            .child(div().text_color(p.muted).child(server.version.clone()))
                            .child(
                                label(
                                    format!("remote-{index}-{row}-status"),
                                    server.status.clone(),
                                )
                                .text_color(p.muted),
                            )
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.open_remote(index, row, cx)),
                            )
                    }))
                    .into_any_element(),
                Err(error) => div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        label(format!("panel-{index}-error"), error.clone())
                            .flex_1()
                            .text_color(p.warn),
                    )
                    .child(
                        button(
                            format!("panel-{index}-again"),
                            "Sign in again",
                            IconName::RotateCw,
                            p,
                        )
                        .on_click(cx.listener(
                            move |this, _, window, cx| this.sign_in_again(index, window, cx),
                        )),
                    )
                    .into_any_element(),
            };
            div()
                .id(SharedString::from(format!("panel-{index}")))
                .test_support()
                .aria_label(panel.url.clone())
                .p(px(20.))
                .rounded(px(20.))
                .bg(p.tile)
                .border_1()
                .border_color(p.line)
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .child(
                            div()
                                .flex_1()
                                .font_weight(FontWeight::BOLD)
                                .child(panel.url.clone()),
                        )
                        .child(div().text_color(p.muted).child(panel.username.clone()))
                        .child(
                            button(
                                format!("panel-{index}-forget"),
                                "Forget",
                                IconName::Trash,
                                p,
                            )
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.forget_panel(index, cx)),
                            ),
                        ),
                )
                .child(rows)
        });
    div()
        .id("remote-page")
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
                .child("Remote panels"),
        )
        .children(panels)
        .child(connect)
        .into_any_element()
}

pub fn render_console(view: &Blocky, p: &Palette, cx: &mut Context<Blocky>) -> AnyElement {
    let Some(console) = view.remotes.console.as_ref() else {
        return div().into_any_element();
    };
    let mono = cx.theme().mono_font_family.clone();
    let page = console.panel.page(&console.server);
    let actions = [
        ("remote-start", "Start", IconName::Play, "start"),
        ("remote-stop", "Stop", IconName::Square, "stop"),
        ("remote-restart", "Restart", IconName::RotateCw, "restart"),
    ]
    .map(|(id, title, glyph, action)| {
        button(id, title, glyph, p)
            .on_click(cx.listener(move |this, _, window, cx| this.remote_act(action, window, cx)))
    });
    let message = console
        .message
        .clone()
        .map(|text| label("remote-console-message", text.to_string()).text_color(p.warn));
    div()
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
                    button("remote-back", "Remote panels", IconName::ArrowLeft, p).on_click(
                        cx.listener(|this, _, window, cx| this.go(Page::Remote, window, cx)),
                    ),
                )
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .child(
                            label("remote-name", console.server.clone())
                                .text_size(px(30.))
                                .font_weight(FontWeight::EXTRA_BOLD),
                        )
                        .child(div().text_color(p.muted).child(console.panel.url.clone())),
                )
                .child(label("remote-status", console.status.clone()).font_weight(FontWeight::BOLD))
                .children(actions)
                .child(
                    button("remote-browser", "Open in browser", IconName::Globe, p)
                        .on_click(move |_, _, cx| cx.open_url(&page)),
                ),
        )
        .children(message)
        .child(
            div()
                .id("remote-log")
                .test_support()
                .flex_1()
                .overflow_y_scroll()
                .track_scroll(crate::console::follow(&console.scroll))
                .p(px(16.))
                .rounded(px(16.))
                .bg(p.tile)
                .border_1()
                .border_color(p.line)
                .flex()
                .flex_col()
                .gap(px(4.))
                .font_family(mono)
                .text_size(px(12.))
                .children(
                    console
                        .lines
                        .iter()
                        .map(|line| div().text_color(p.muted).child(line.clone())),
                ),
        )
        .child(
            div()
                .id("remote-command")
                .test_support()
                .child(Input::new(&view.remotes.command).aria_label("Remote command")),
        )
        .into_any_element()
}
