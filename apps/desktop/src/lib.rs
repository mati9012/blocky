mod activity;
mod create;
mod dashboard;
mod draw;
mod files;
mod nest;
mod properties;

use std::borrow::Cow;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::time::Duration;

use blocky_core::process::ServerProcess;

use blocky_core::servers::Sources;
use blocky_core::{MinecraftServer, ServerStatus};

use gpui_kit::assets::IconName;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{ActiveTheme, Icon, Theme, ThemeMode, TitleBar};
use gpui_kit::{
    App, Context, Entity, FontWeight, Hsla, IntoElement, ParentElement, Render, Role, SharedString,
    Styled, Subscription, Task, TestSupportExt, Window, div, prelude::*, px, rgb,
};

pub use dashboard::ADDRESS;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Page {
    #[default]
    Dashboard,
    Servers,
    Backups,
    Plugins,
    Mods,
    Files,
    Activity,
    Settings,
    Network,
    Create,
    Properties,
}

impl Page {
    pub const ALL: [Page; 9] = [
        Page::Dashboard,
        Page::Servers,
        Page::Backups,
        Page::Plugins,
        Page::Mods,
        Page::Files,
        Page::Activity,
        Page::Settings,
        Page::Network,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Page::Dashboard => "Dashboard",
            Page::Servers => "Servers",
            Page::Backups => "Backups",
            Page::Plugins => "Plugins",
            Page::Mods => "Mods",
            Page::Files => "Files",
            Page::Activity => "Activity",
            Page::Settings => "Settings",
            Page::Network => "Network",
            Page::Create => "Create Server",
            Page::Properties => "Server Settings",
        }
    }

    pub fn nav_id(self) -> &'static str {
        match self {
            Page::Dashboard => "nav-dashboard",
            Page::Servers => "nav-servers",
            Page::Backups => "nav-backups",
            Page::Plugins => "nav-plugins",
            Page::Mods => "nav-mods",
            Page::Files => "nav-files",
            Page::Activity => "nav-activity",
            Page::Settings => "nav-settings",
            Page::Network => "nav-network",
            Page::Create => "nav-create",
            Page::Properties => "nav-properties",
        }
    }

    pub fn icon(self) -> IconName {
        match self {
            Page::Dashboard => IconName::House,
            Page::Servers => IconName::Server,
            Page::Backups => IconName::DatabaseBackup,
            Page::Plugins => IconName::Puzzle,
            Page::Mods => IconName::Box,
            Page::Files => IconName::Folder,
            Page::Activity => IconName::Activity,
            Page::Settings => IconName::Settings,
            Page::Network => IconName::Globe,
            Page::Create => IconName::Plus,
            Page::Properties => IconName::Settings,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Range {
    #[default]
    Day,
    Week,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Look {
    Bento,
    #[default]
    Nest,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tab {
    #[default]
    Console,
    Files,
    Plugins,
    Settings,
    Backups,
}

impl Tab {
    pub const ALL: [Tab; 5] = [
        Tab::Console,
        Tab::Files,
        Tab::Plugins,
        Tab::Settings,
        Tab::Backups,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Tab::Console => "Console",
            Tab::Files => "Files",
            Tab::Plugins => "Plugins",
            Tab::Settings => "Settings",
            Tab::Backups => "Backups",
        }
    }

    pub fn tab_id(self) -> &'static str {
        match self {
            Tab::Console => "tab-console",
            Tab::Files => "tab-files",
            Tab::Plugins => "tab-plugins",
            Tab::Settings => "tab-settings",
            Tab::Backups => "tab-backups",
        }
    }
}

const LOG_LINES: usize = 1000;
const POLL: Duration = Duration::from_millis(100);
const QUIT_PATIENCE: Duration = Duration::from_secs(30);

pub struct Blocky {
    pub page: Page,
    pub range: Range,
    pub copied: bool,
    pub look: Look,
    pub tab: Tab,
    pub servers: Vec<MinecraftServer>,
    pub selected: Option<String>,
    pub java: PathBuf,
    logs: HashMap<String, VecDeque<SharedString>>,
    processes: HashMap<String, ServerProcess>,
    _poll: Task<()>,
    _quit: Subscription,
    pub wizard: Option<create::Wizard>,
    pub editor: Option<properties::Editor>,
    pub viewer: Option<activity::Viewer>,
    pub browser: Option<files::Browser>,
    restarting: HashSet<String>,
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
        Self {
            page: Page::default(),
            range: Range::default(),
            copied: false,
            look: Look::default(),
            tab: Tab::default(),
            selected: None,
            java: blocky_core::java::find(None),
            logs: HashMap::new(),
            processes: HashMap::new(),
            _poll: cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(POLL).await;
                    if this.update(cx, |this, cx| this.poll(cx)).is_err() {
                        break;
                    }
                }
            }),
            _quit: cx.on_app_quit(|this, _| {
                let processes: Vec<ServerProcess> =
                    this.processes.drain().map(|(_, process)| process).collect();
                let stopping: Vec<_> = processes
                    .into_iter()
                    .map(|process| std::thread::spawn(move || process.shut_down(QUIT_PATIENCE)))
                    .collect();
                for handle in stopping {
                    let _ = handle.join();
                }
                async {}
            }),
            servers: blocky_core::servers::list(home).unwrap_or_default(),
            wizard: None,
            editor: None,
            viewer: None,
            browser: None,
            restarting: HashSet::new(),
            home: home.to_path_buf(),
            sources,
            command,
            _command_events: command_events,
        }
    }

    pub fn go(&mut self, page: Page, cx: &mut Context<Self>) {
        match page {
            Page::Activity => self.open_logs(None),
            Page::Files => self.open_files(""),
            _ => {}
        }
        self.page = page;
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
        let sent = match self.processes.get_mut(&name) {
            Some(process) => process
                .send(&typed)
                .map(|()| format!("> {typed}"))
                .unwrap_or_else(|error| format!("! {error}")),
            None => "! Server is not running".to_string(),
        };
        self.push_log(&name, sent);
        self.command
            .update(cx, |input, cx| input.set_value("", window, cx));
        cx.notify();
    }

    pub fn selected_server(&self) -> Option<&MinecraftServer> {
        self.selected
            .as_ref()
            .and_then(|name| self.servers.iter().find(|server| &server.name == name))
            .or(self.servers.first())
    }

    pub fn log(&self) -> impl Iterator<Item = &SharedString> {
        self.selected_server()
            .and_then(|server| self.logs.get(&server.name))
            .into_iter()
            .flatten()
    }

    pub fn select(&mut self, name: &str, cx: &mut Context<Self>) {
        self.selected = Some(name.to_string());
        cx.notify();
    }

    pub fn toggle_power(&mut self, name: &str, cx: &mut Context<Self>) {
        let result = match self.processes.get_mut(name) {
            Some(process) if process.status() == ServerStatus::Stopping => {
                process.kill().map_err(Into::into)
            }
            Some(process) => process.stop(),
            None => blocky_core::process::launch(&self.home, name, &self.java).map(|process| {
                self.logs.remove(name);
                self.processes.insert(name.to_string(), process);
            }),
        };
        if let Err(error) = result {
            self.push_log(name, format!("! {error}"));
        }
        self.poll(cx);
        cx.notify();
    }

    pub fn restart(&mut self, name: &str, cx: &mut Context<Self>) {
        if let Some(process) = self.processes.get_mut(name)
            && process.status() != ServerStatus::Stopping
        {
            match process.stop() {
                Ok(()) => {
                    self.restarting.insert(name.to_string());
                    self.push_log(name, format!("Restarting {name}"));
                }
                Err(error) => self.push_log(name, format!("! {error}")),
            }
        }
        self.poll(cx);
        cx.notify();
    }

    fn poll(&mut self, cx: &mut Context<Self>) {
        let mut changed = false;
        let mut updates = Vec::new();
        for (name, process) in &mut self.processes {
            let lines = process.read_lines().unwrap_or_default();
            let exited = process.exited().ok().flatten();
            updates.push((name.clone(), lines, process.status(), exited.is_some()));
        }
        for (name, lines, status, exited) in updates {
            changed |= !lines.is_empty() || exited;
            for line in lines {
                self.push_log(&name, line);
            }
            if let Some(server) = self.servers.iter_mut().find(|server| server.name == name) {
                changed |= server.status != status;
                server.status = status;
            }
            if exited {
                self.processes.remove(&name);
                if self.restarting.remove(&name) && status == ServerStatus::Stopped {
                    self.relaunch(&name);
                }
            }
        }
        if changed {
            cx.notify();
        }
    }

    fn relaunch(&mut self, name: &str) {
        match blocky_core::process::launch(&self.home, name, &self.java) {
            Ok(process) => {
                if let Some(server) = self.servers.iter_mut().find(|server| server.name == name) {
                    server.status = process.status();
                }
                self.processes.insert(name.to_string(), process);
            }
            Err(error) => self.push_log(name, format!("! {error}")),
        }
    }

    fn push_log(&mut self, name: &str, line: impl Into<SharedString>) {
        let log = self.logs.entry(name.to_string()).or_default();
        log.push_back(line.into());
        while log.len() > LOG_LINES {
            log.pop_front();
        }
    }

    pub fn is_running(&self, name: &str) -> bool {
        self.processes.contains_key(name)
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

    fn rail(&self, p: &Palette, dark: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let (text, bg, muted, track) = (p.text, p.bg, p.muted, p.track);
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
            .children(Page::ALL.map(|page| {
                let active = page == self.page;
                div()
                    .id(page.nav_id())
                    .role(Role::Button)
                    .test_support()
                    .aria_label(page.title())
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
                    .child(Icon::new(page.icon()).size(px(20.)))
                    .on_click(cx.listener(move |this, _, _, cx| this.go(page, cx)))
            }))
            .child(div().flex_1())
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
        let content = match self.page {
            Page::Settings => self.settings(&p, cx).into_any_element(),
            Page::Dashboard if self.look == Look::Bento => {
                dashboard::render(self, &p, cx).into_any_element()
            }
            Page::Dashboard => nest::dashboard(self, &p, cx).into_any_element(),
            Page::Servers => nest::servers_page(self, &p, cx).into_any_element(),
            Page::Create => create::render(self, &p, cx).into_any_element(),
            Page::Properties => properties::render(self, &p, cx),
            Page::Activity => activity::render(self, &p, cx),
            Page::Files => files::render(self, &p, cx),
            page => div()
                .p(px(28.))
                .text_size(px(30.))
                .font_weight(FontWeight::EXTRA_BOLD)
                .child(page.title())
                .into_any_element(),
        };
        let body = match self.look {
            Look::Bento => div()
                .flex_1()
                .min_h_0()
                .flex()
                .child(self.rail(&p, dark, cx))
                .child(content),
            Look::Nest => nest::shell(self, &p, dark, content, cx),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(p.bg)
            .text_color(p.text)
            .font_family(FONT)
            .child(TitleBar::new().bg(p.bg).border_color(p.bg))
            .child(body)
    }
}
