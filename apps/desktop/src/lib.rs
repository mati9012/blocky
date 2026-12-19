mod activity;
mod backups;
mod console;
mod create;
mod dashboard;
mod draw;
mod files;
mod logs;
mod metrics;
mod nest;
mod network;
mod players;
mod plugins;
mod properties;
mod remote;
mod search;

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::time::Duration;

use blocky_core::supervisor::{Event, Supervisor};

use blocky_core::servers::Sources;
use blocky_core::{MinecraftServer, ServerStatus};

use gpui_kit::assets::IconName;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{ActiveTheme, Icon, Theme, ThemeMode, TitleBar};
use gpui_kit::{
    App, Context, Entity, FocusHandle, FontWeight, Hsla, IntoElement, KeyBinding, ParentElement,
    Render, Role, Styled, Subscription, Task, TestSupportExt, Window, div, prelude::*, px, rgb,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Page {
    #[default]
    Home,
    Activity,
    Remote,
    RemoteServer,
    Settings,
    Create,
    Overview,
    Console,
    Players,
    Plugins,
    Files,
    Logs,
    Backups,
    Network,
    Properties,
}

impl Page {
    pub const WORKSPACE: [Page; 4] = [Page::Home, Page::Activity, Page::Remote, Page::Settings];
    pub const SERVER: [Page; 9] = [
        Page::Overview,
        Page::Console,
        Page::Players,
        Page::Plugins,
        Page::Files,
        Page::Logs,
        Page::Backups,
        Page::Network,
        Page::Properties,
    ];

    pub fn in_server(self) -> bool {
        Page::SERVER.contains(&self)
    }

    pub fn title(self) -> &'static str {
        match self {
            Page::Home => "Home",
            Page::Activity => "Activity",
            Page::Remote | Page::RemoteServer => "Remote",
            Page::Settings | Page::Properties => "Settings",
            Page::Create => "Create Server",
            Page::Overview => "Overview",
            Page::Console => "Console",
            Page::Players => "Players",
            Page::Plugins => "Plugins",
            Page::Files => "Files",
            Page::Logs => "Logs",
            Page::Backups => "Backups",
            Page::Network => "Network",
        }
    }

    pub fn nav_id(self) -> &'static str {
        match self {
            Page::Home => "nav-home",
            Page::Activity => "nav-activity",
            Page::Remote | Page::RemoteServer => "nav-remote",
            Page::Settings => "nav-settings",
            Page::Create => "nav-create",
            Page::Overview => "nav-overview",
            Page::Console => "nav-console",
            Page::Players => "nav-players",
            Page::Plugins => "nav-plugins",
            Page::Files => "nav-files",
            Page::Logs => "nav-logs",
            Page::Backups => "nav-backups",
            Page::Network => "nav-network",
            Page::Properties => "nav-properties",
        }
    }

    pub fn icon(self) -> IconName {
        match self {
            Page::Home => IconName::House,
            Page::Activity => IconName::Activity,
            Page::Remote | Page::RemoteServer => IconName::Server,
            Page::Settings | Page::Properties => IconName::Settings,
            Page::Create => IconName::Plus,
            Page::Overview => IconName::LayoutDashboard,
            Page::Console => IconName::SquareTerminal,
            Page::Players => IconName::Users,
            Page::Plugins => IconName::Puzzle,
            Page::Files => IconName::Folder,
            Page::Logs => IconName::ScrollText,
            Page::Backups => IconName::DatabaseBackup,
            Page::Network => IconName::Globe,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Look {
    Bento,
    #[default]
    Nest,
}

const POLL: Duration = Duration::from_millis(100);
const QUIT_PATIENCE: Duration = Duration::from_secs(30);

pub struct Blocky {
    pub page: Page,
    pub copied: bool,
    pub look: Look,
    pub servers: Vec<MinecraftServer>,
    pub selected: Option<String>,
    pub supervisor: Supervisor,
    _poll: Task<()>,
    _quit: Subscription,
    pub wizard: Option<create::Wizard>,
    pub editor: Option<properties::Editor>,
    pub viewer: Option<logs::Viewer>,
    pub browser: Option<files::Browser>,
    pub shelf: Option<backups::Shelf>,
    pub plugins: Option<plugins::Shelf>,
    pub metrics: metrics::Metrics,
    pub roster: players::Roster,
    pub catalog: plugins::Catalog,
    pub console_scroll: gpui_kit::ScrollHandle,
    pub signpost: Option<network::Signpost>,
    pub feed: activity::Feed,
    pub finder: Option<search::Finder>,
    pub release: Option<Result<blocky_core::update::Release, String>>,
    pub remotes: remote::Remotes,
    focus: FocusHandle,
    home: PathBuf,
    sources: Sources,
    command: Entity<InputState>,
    _command_events: Subscription,
}

impl Blocky {
    pub fn new(home: &Path, sources: Sources, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let command = cx.new(|cx| InputState::new(window, cx).placeholder("Type a command..."));
        let command_events = cx.subscribe_in(&command, window, |this, _, event, window, cx| {
            if let InputEvent::PressEnter { .. } = event {
                this.send_command(window, cx);
            }
        });
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            page: Page::default(),
            copied: false,
            look: Look::default(),
            selected: None,
            supervisor: Supervisor::new(home, blocky_core::java::find(None)),
            _poll: cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(POLL).await;
                    if this.update(cx, |this, cx| this.poll(cx)).is_err() {
                        break;
                    }
                }
            }),
            _quit: cx.on_app_quit(|this, _| {
                this.supervisor.shut_down(QUIT_PATIENCE);
                async {}
            }),
            servers: blocky_core::servers::list(home).unwrap_or_default(),
            wizard: None,
            editor: None,
            viewer: None,
            browser: None,
            shelf: None,
            plugins: None,
            metrics: metrics::Metrics::new(home),
            roster: players::Roster::new(window, cx),
            catalog: plugins::Catalog::new(window, cx),
            console_scroll: gpui_kit::ScrollHandle::new(),
            signpost: None,
            feed: activity::Feed::new(home),
            finder: None,
            release: None,
            remotes: remote::Remotes::new(window, cx),
            focus,
            home: home.to_path_buf(),
            sources,
            command,
            _command_events: command_events,
        }
    }

    pub fn go(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.remotes.console = None;
        match page {
            Page::Logs => self.open_logs(None),
            Page::Files => self.open_files(""),
            Page::Backups => self.open_backups(),
            Page::Players => self.open_players(),
            Page::Plugins => {
                self.open_plugins();
                self.check_updates(window, cx);
                self.search_modrinth(1, false, window, cx);
                self.load_icons(cx);
            }
            Page::Network => self.open_network(window, cx),
            Page::Properties => return self.open_editor(window, cx),
            Page::Create => return self.open_wizard(window, cx),
            _ => {}
        }
        self.page = page;
        if page == Page::Activity {
            self.load_feed();
        }
        if page == Page::Settings {
            self.check_release(window, cx);
        }
        if page == Page::Remote {
            self.load_remotes(window, cx);
        }
        cx.notify();
    }

    fn check_release(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.release = None;
        let sources = self.sources.clone();
        let task = cx.background_executor().spawn(async move {
            create::block_on(blocky_core::update::latest(&sources))
                .map_err(|error| error.to_string())
        });
        cx.spawn_in(window, async move |this, cx| {
            let release = task.await;
            this.update(cx, |this, cx| {
                this.release = Some(release);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn updates(&self, p: &Palette) -> impl IntoElement {
        use blocky_core::update::CURRENT;
        let status = match &self.release {
            None => "Checking for updates...".to_string(),
            Some(Ok(release)) if release.is_newer() => {
                format!(
                    "Blocky {} is available, you have {CURRENT}",
                    release.version()
                )
            }
            Some(Ok(_)) => format!("Blocky {CURRENT} is up to date"),
            Some(Err(error)) => format!("Could not check for updates: {error}"),
        };
        let page = match &self.release {
            Some(Ok(release)) if release.is_newer() => Some(release.page.clone()),
            _ => None,
        };
        div()
            .max_w(px(560.))
            .p(px(20.))
            .rounded(px(20.))
            .bg(p.tile)
            .border_1()
            .border_color(p.line)
            .flex()
            .items_center()
            .gap(px(16.))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(div().font_weight(FontWeight::BOLD).child("Updates"))
                    .child(
                        div()
                            .id("update-status")
                            .test_support()
                            .aria_label(status.clone())
                            .text_size(px(13.))
                            .text_color(p.muted)
                            .child(status),
                    ),
            )
            .children(page.map(|page| {
                files::button("update-open", "Download", IconName::ArrowDown, p)
                    .on_click(move |_, _, cx| cx.open_url(&page))
            }))
    }

    pub fn open_server(&mut self, name: &str, cx: &mut Context<Self>) {
        self.selected = Some(name.to_string());
        self.copied = false;
        self.page = Page::Overview;
        self.load_metrics();
        cx.notify();
    }

    pub fn send_command(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.command.read(cx).value();
        let typed = typed.trim().to_string();
        let Some(name) = self.selected_server().map(|server| server.name.clone()) else {
            return;
        };
        if typed.is_empty() {
            return;
        }
        self.supervisor.send(&name, &typed);
        self.command
            .update(cx, |input, cx| input.set_value("", window, cx));
        cx.notify();
    }

    pub fn pages(&self) -> Vec<Page> {
        if !self.page.in_server() {
            return Page::WORKSPACE.to_vec();
        }
        let plugins = self
            .selected_server()
            .is_some_and(|server| blocky_core::plugins::supported(server.server_type));
        Page::SERVER
            .into_iter()
            .filter(|page| *page != Page::Plugins || plugins)
            .collect()
    }

    pub fn modded(&self) -> bool {
        self.selected_server()
            .is_some_and(|server| blocky_core::plugins::modded(server.server_type))
    }

    pub fn page_title(&self, page: Page) -> &'static str {
        if page == Page::Plugins && self.modded() {
            "Mods"
        } else {
            page.title()
        }
    }

    pub fn selected_server(&self) -> Option<&MinecraftServer> {
        self.selected
            .as_ref()
            .and_then(|name| self.servers.iter().find(|server| &server.name == name))
    }

    pub fn log(&self) -> impl Iterator<Item = &String> {
        self.selected_server()
            .into_iter()
            .flat_map(|server| self.supervisor.log(&server.name))
    }

    pub fn toggle_power(&mut self, name: &str, cx: &mut Context<Self>) {
        if let Err(error) = self.supervisor.power(name) {
            self.supervisor.note(name, format!("! {error}"));
        }
        self.poll(cx);
        cx.notify();
    }

    pub fn restart(&mut self, name: &str, cx: &mut Context<Self>) {
        if let Err(error) = self.supervisor.restart(name) {
            self.supervisor.note(name, format!("! {error}"));
        }
        self.poll(cx);
        cx.notify();
    }

    fn poll(&mut self, cx: &mut Context<Self>) {
        let events = self.supervisor.poll();
        for event in &events {
            if let Event::Status(name, status) = event
                && let Some(server) = self.servers.iter_mut().find(|server| &server.name == name)
            {
                server.status = *status;
            }
        }
        let watching = matches!(self.page, Page::Home | Page::Overview | Page::Players);
        if watching && self.metrics_due() {
            self.load_metrics();
            self.load_whitelist();
            cx.notify();
        } else if !events.is_empty() {
            cx.notify();
        }
        if self.feed_due() {
            self.load_feed();
            cx.notify();
        }
        if self.poll_remote() {
            cx.notify();
        }
    }

    pub fn is_running(&self, name: &str) -> bool {
        self.supervisor.is_running(name)
    }
}

const FONT: &str = "Manrope";

pub fn init(cx: &mut App) {
    gpui_kit::init(cx);
    cx.text_system()
        .add_fonts(vec![
            Cow::Borrowed(include_bytes!("../assets/fonts/Manrope-Regular.ttf")),
            Cow::Borrowed(include_bytes!("../assets/fonts/Manrope-SemiBold.ttf")),
            Cow::Borrowed(include_bytes!("../assets/fonts/Manrope-Bold.ttf")),
            Cow::Borrowed(include_bytes!("../assets/fonts/Manrope-ExtraBold.ttf")),
        ])
        .expect("embedded Manrope font loads");
    cx.bind_keys([KeyBinding::new(search::KEY, search::OpenSearch, None)]);
    Theme::change(ThemeMode::Dark, None, cx);
}

pub struct Palette {
    pub bg: Hsla,
    pub tile: Hsla,
    pub line: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub accent: Hsla,
    pub strong: Hsla,
    pub track: Hsla,
    pub ok: Hsla,
    pub warn: Hsla,
    pub off: Hsla,
}

pub fn palette(look: Look, dark: bool) -> Palette {
    let c = |hex: u32| Hsla::from(rgb(hex));
    match (look, dark) {
        (Look::Nest, true) => Palette {
            bg: c(0x0C0A18),
            tile: c(0x151227),
            line: c(0x272244),
            text: c(0xF4F2FF),
            muted: c(0x9A93B8),
            accent: c(0x7C3AED),
            strong: c(0xA78BFA),
            track: c(0x221D3B),
            ok: c(0x22C55E),
            warn: c(0xF5B83D),
            off: c(0x8E89A6),
        },
        (Look::Nest, false) => Palette {
            bg: c(0xF5F3FC),
            tile: c(0xFFFFFF),
            line: c(0xE6E1F5),
            text: c(0x16122B),
            muted: c(0x66607F),
            accent: c(0x6D28D9),
            strong: c(0x7C3AED),
            track: c(0xEEEAF9),
            ok: c(0x15803D),
            warn: c(0xB45309),
            off: c(0x6E6A80),
        },
        (Look::Bento, true) => bento(c, true),
        (Look::Bento, false) => bento(c, false),
    }
}

fn bento(c: impl Fn(u32) -> Hsla, dark: bool) -> Palette {
    if dark {
        Palette {
            bg: c(0x0B0B0D),
            tile: c(0x151518),
            line: c(0x26262C),
            text: c(0xF5F5F7),
            muted: c(0xA09FAA),
            accent: c(0xC4B1F5),
            strong: c(0xA78BFA),
            track: c(0x2A2A31),
            ok: c(0x4ADE80),
            warn: c(0xFBBF24),
            off: c(0x8E8D98),
        }
    } else {
        Palette {
            bg: c(0xF3F2F7),
            tile: c(0xFFFFFF),
            line: c(0xE4E2EC),
            text: c(0x131216),
            muted: c(0x5D5B68),
            accent: c(0x6D4FD0),
            strong: c(0x7C5CD6),
            track: c(0xECE9F3),
            ok: c(0x15803D),
            warn: c(0xB45309),
            off: c(0x6E6C78),
        }
    }
}

impl Blocky {
    fn settings(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let (text, bg, muted, track) = (p.text, p.bg, p.muted, p.track);
        let option = |id: &'static str, label: &'static str, look: Look| {
            let on = self.look == look;
            div()
                .id(id)
                .role(Role::Button)
                .test_support()
                .aria_label(label)
                .h(px(36.))
                .px(px(18.))
                .rounded_full()
                .flex()
                .items_center()
                .cursor_pointer()
                .font_weight(FontWeight::BOLD)
                .when(on, |d| d.bg(text).text_color(bg))
                .when(!on, |d| {
                    d.text_color(muted).hover(move |s| s.text_color(text))
                })
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.look = look;
                    cx.notify();
                }))
        };
        div()
            .p(px(28.))
            .flex()
            .flex_col()
            .gap(px(20.))
            .child(
                div()
                    .text_size(px(30.))
                    .font_weight(FontWeight::EXTRA_BOLD)
                    .child("Settings"),
            )
            .child(
                div()
                    .max_w(px(560.))
                    .p(px(20.))
                    .rounded(px(20.))
                    .bg(p.tile)
                    .border_1()
                    .border_color(p.line)
                    .flex()
                    .items_center()
                    .gap(px(16.))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(div().font_weight(FontWeight::BOLD).child("Look"))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .text_color(muted)
                                    .child("How the dashboard is laid out"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .p(px(4.))
                            .rounded_full()
                            .bg(track)
                            .child(option("look-bento", "Bento", Look::Bento))
                            .child(option("look-nest", "Nest", Look::Nest)),
                    ),
            )
            .child(self.updates(p))
    }

    fn theme_toggle(&self, p: &Palette, dark: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let track = p.track;
        div()
            .id("theme-toggle")
            .role(Role::Button)
            .test_support()
            .aria_label(if dark {
                "Switch to light theme"
            } else {
                "Switch to dark theme"
            })
            .size(px(40.))
            .rounded_full()
            .border_1()
            .border_color(p.line)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(move |s| s.bg(track))
            .child(Icon::new(if dark { IconName::Sun } else { IconName::Moon }).size(px(18.)))
            .on_click(cx.listener(move |_, _, window, cx| {
                let mode = if dark {
                    ThemeMode::Light
                } else {
                    ThemeMode::Dark
                };
                Theme::change(mode, Some(window), cx);
                cx.notify();
            }))
    }

    fn rail(
        &self,
        current: Page,
        p: &Palette,
        dark: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (text, bg, muted, track) = (p.text, p.bg, p.muted, p.track);
        let item = |id: &'static str, label: &'static str, glyph: IconName, active: bool| {
            div()
                .id(id)
                .role(Role::Button)
                .test_support()
                .aria_label(label)
                .size(px(48.))
                .rounded(px(14.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .when(active, |d| d.bg(text).text_color(bg))
                .when(!active, |d| {
                    d.text_color(muted)
                        .hover(move |s| s.text_color(text).bg(track))
                })
                .child(Icon::new(glyph).size(px(20.)))
        };
        let pages = self.pages();
        div()
            .w(px(76.))
            .h_full()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.))
            .py(px(24.))
            .border_r_1()
            .border_color(p.line)
            .child(draw::logo(p).size(px(36.)).mb(px(20.)))
            .child(self.search_button(p, false, cx))
            .when(current.in_server(), |rail| {
                rail.child(
                    item("nav-back", "All servers", IconName::ArrowLeft, false)
                        .mb(px(12.))
                        .on_click(
                            cx.listener(|this, _, window, cx| this.go(Page::Home, window, cx)),
                        ),
                )
            })
            .children(pages.iter().map(|&page| {
                item(
                    page.nav_id(),
                    self.page_title(page),
                    page.icon(),
                    page == current,
                )
                .on_click(cx.listener(move |this, _, window, cx| this.go(page, window, cx)))
            }))
            .child(div().flex_1())
            .child(self.bell(p, cx))
            .child(self.theme_toggle(p, dark, cx))
    }
}

fn server_status(status: ServerStatus, p: &Palette) -> (&'static str, Hsla) {
    match status {
        ServerStatus::Running => ("Online", p.ok),
        ServerStatus::Creating => ("Creating...", p.warn),
        ServerStatus::Starting => ("Starting...", p.warn),
        ServerStatus::Stopping => ("Stopping...", p.warn),
        ServerStatus::Stopped => ("Offline", p.off),
        ServerStatus::Crashed => ("Crashed", p.warn),
        ServerStatus::Error => ("Error", p.warn),
    }
}

pub fn address(server: &MinecraftServer) -> String {
    let host = std::net::UdpSocket::bind("0.0.0.0:0")
        .and_then(|socket| {
            socket.connect("192.0.2.1:9")?;
            socket.local_addr()
        })
        .map(|local| local.ip().to_string())
        .unwrap_or_else(|_| "localhost".to_string());
    format!("{host}:{}", server.port)
}

fn server_kind(server: &MinecraftServer) -> String {
    format!("{:?} · {}", server.server_type, server.version)
}

fn server_memory(server: &MinecraftServer) -> String {
    if server.memory_mb.is_multiple_of(1024) {
        format!("{} GB RAM", server.memory_mb / 1024)
    } else {
        format!("{} MB RAM", server.memory_mb)
    }
}

impl Render for Blocky {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = cx.theme().is_dark();
        let p = palette(self.look, dark);
        let page = if self.page.in_server() && self.selected_server().is_none() {
            Page::Home
        } else {
            self.page
        };
        let content = match (page, self.look) {
            (Page::Settings, _) => self.settings(&p, cx).into_any_element(),
            (Page::Remote, _) => remote::render_panels(self, &p, cx),
            (Page::RemoteServer, _) => remote::render_console(self, &p, cx),
            (Page::Activity, _) => activity::render(self, &p, cx),
            (Page::Home, Look::Bento) => dashboard::home(self, &p, cx).into_any_element(),
            (Page::Home, Look::Nest) => nest::home(self, &p, cx).into_any_element(),
            (Page::Overview, Look::Bento) => dashboard::overview(self, &p, cx).into_any_element(),
            (Page::Overview, Look::Nest) => nest::overview(self, &p, cx).into_any_element(),
            (Page::Console, _) => console::render(self, &p, cx),
            (Page::Create, _) => create::render(self, &p, cx).into_any_element(),
            (Page::Properties, _) => properties::render(self, &p, cx),
            (Page::Logs, _) => logs::render(self, &p, cx),
            (Page::Files, _) => files::render(self, &p, cx),
            (Page::Backups, _) => backups::render(self, &p, cx),
            (Page::Network, _) => network::render(self, &p, cx),
            (Page::Players, _) => players::render(self, &p, cx),
            (Page::Plugins, _) => plugins::render(self, &p, cx),
        };
        let body = match self.look {
            Look::Bento => div()
                .flex_1()
                .min_h_0()
                .flex()
                .child(self.rail(page, &p, dark, cx))
                .child(content),
            Look::Nest => nest::shell(self, page, &p, dark, content, cx),
        };
        let menu = self.bell_menu(
            match self.look {
                Look::Bento => 92.,
                Look::Nest => 260.,
            },
            &p,
            cx,
        );
        let search = self.search_overlay(&p, cx);
        div()
            .size_full()
            .relative()
            .track_focus(&self.focus)
            .on_action(
                cx.listener(|this, _: &search::OpenSearch, window, cx| {
                    this.open_search(window, cx)
                }),
            )
            .flex()
            .flex_col()
            .bg(p.bg)
            .text_color(p.text)
            .font_family(FONT)
            .child(TitleBar::new().bg(p.bg).border_color(p.bg))
            .child(body)
            .children(menu)
            .children(search)
    }
}
