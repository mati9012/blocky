use std::future::Future;

use blocky_core::servers::{self, Difficulty, GameSettings, Gamemode, NewServer};
use blocky_core::{ServerType, java};
use gpui_kit::assets::IconName;
use gpui_kit::base::ObservedElement;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::select::{Select, SelectState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Icon, IndexPath};
use gpui_kit::{
    AnyElement, Context, Div, Entity, FontWeight, IntoElement, ParentElement, Role, SharedString,
    Stateful, Styled, TestSupportExt, Window, div, prelude::*, px, white,
};

use crate::{Blocky, Page, Palette};

const MEMORY_GB: [u32; 6] = [2, 4, 6, 8, 12, 16];
const TYPES: [(ServerType, &str); 6] = [
    (ServerType::Paper, "Paper"),
    (ServerType::Purpur, "Purpur"),
    (ServerType::Vanilla, "Vanilla"),
    (ServerType::Fabric, "Fabric"),
    (ServerType::Forge, "Forge"),
    (ServerType::NeoForge, "NeoForge"),
];
const GAMEMODES: [(Gamemode, &str); 4] = [
    (Gamemode::Survival, "Survival"),
    (Gamemode::Creative, "Creative"),
    (Gamemode::Adventure, "Adventure"),
    (Gamemode::Spectator, "Spectator"),
];
const DIFFICULTIES: [(Difficulty, &str); 4] = [
    (Difficulty::Peaceful, "Peaceful"),
    (Difficulty::Easy, "Easy"),
    (Difficulty::Normal, "Normal"),
    (Difficulty::Hard, "Hard"),
];

pub struct Wizard {
    name: Entity<InputState>,
    version: Entity<SelectState<Vec<SharedString>>>,
    pub server_type: ServerType,
    pub memory_gb: u32,
    pub settings: GameSettings,
    pub eula: bool,
    pub busy: bool,
    pub loading: bool,
    pub java: Option<u32>,
    pub error: Option<SharedString>,
}

impl Wizard {
    pub fn version(&self, cx: &gpui_kit::App) -> Option<SharedString> {
        self.version.read(cx).selected_value().cloned()
    }
}

pub(crate) fn block_on<F: Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("tokio runtime")
        .block_on(future)
}

impl Blocky {
    pub fn open_wizard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("survival"));
        let version = cx.new(|cx| SelectState::new(Vec::new(), None, window, cx));
        self.wizard = Some(Wizard {
            name,
            version,
            server_type: ServerType::Paper,
            memory_gb: 4,
            settings: GameSettings::default(),
            eula: false,
            busy: false,
            loading: false,
            java: None,
            error: None,
        });
        self.page = Page::Create;
        self.load_versions(window, cx);
        let found = cx
            .background_executor()
            .spawn(async { java::version(&java::find(None)).ok() });
        cx.spawn_in(window, async move |this, cx| {
            let found = found.await;
            this.update(cx, |this, cx| {
                if let Some(wizard) = this.wizard.as_mut() {
                    wizard.java = found;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn load_versions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(wizard) = self.wizard.as_mut() else {
            return;
        };
        wizard.loading = true;
        wizard.error = None;
        let kind = wizard.server_type;
        let sources = self.sources.clone();
        let task = cx
            .background_executor()
            .spawn(async move { block_on(servers::versions(&sources, kind)) });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            this.update_in(cx, |this, window, cx| {
                let Some(wizard) = this.wizard.as_mut().filter(|w| w.server_type == kind) else {
                    return;
                };
                wizard.loading = false;
                match result {
                    Ok(list) => {
                        let items: Vec<SharedString> = list.into_iter().map(Into::into).collect();
                        let first = (!items.is_empty()).then(|| IndexPath::new(0));
                        wizard.version.update(cx, |select, cx| {
                            select.set_items(items, window, cx);
                            select.set_selected_index(first, window, cx);
                        });
                    }
                    Err(error) => {
                        wizard.error = Some(format!("Could not load versions: {error}").into())
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn submit_wizard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(wizard) = self.wizard.as_mut() else {
            return;
        };
        if wizard.busy {
            return;
        }
        let Some(version) = wizard.version(cx) else {
            wizard.error = Some("Choose a Minecraft version".into());
            cx.notify();
            return;
        };
        if !wizard.eula {
            wizard.error = Some("Accept the Minecraft EULA to continue".into());
            cx.notify();
            return;
        }
        let new = NewServer {
            name: wizard.name.read(cx).value().trim().to_string(),
            version: version.to_string(),
            server_type: wizard.server_type,
            memory_mb: wizard.memory_gb * 1024,
            settings: wizard.settings,
            java: self.supervisor.java.clone(),
        };
        wizard.busy = true;
        wizard.error = None;
        let (home, sources) = (self.home.clone(), self.sources.clone());
        let task = cx
            .background_executor()
            .spawn(async move { block_on(servers::create(&home, &sources, new)) });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(server) => {
                        this.servers = servers::list(&this.home).unwrap_or_default();
                        this.wizard = None;
                        this.selected = Some(server.name);
                        this.page = Page::Overview;
                    }
                    Err(error) => {
                        if let Some(wizard) = this.wizard.as_mut() {
                            wizard.busy = false;
                            wizard.error = Some(error.to_string().into());
                        }
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }
}

pub fn card(id: &'static str, heading: &'static str, p: &Palette) -> Stateful<Div> {
    div()
        .id(id)
        .p(px(20.))
        .rounded(px(20.))
        .bg(p.tile)
        .border_1()
        .border_color(p.line)
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(
            div()
                .text_size(px(17.))
                .font_weight(FontWeight::BOLD)
                .child(heading),
        )
}

fn field(label: &'static str, p: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(div().text_size(px(13.)).text_color(p.muted).child(label))
}

fn choice(
    id: String,
    label: impl Into<SharedString>,
    on: bool,
    p: &Palette,
    cx: &mut Context<Blocky>,
    pick: impl Fn(&mut Blocky, &mut Window, &mut Context<Blocky>) + 'static,
) -> ObservedElement<Stateful<Div>> {
    let label = label.into();
    let (text, track) = (p.text, p.track);
    div()
        .id(SharedString::from(id))
        .role(Role::Button)
        .test_support()
        .aria_label(label.clone())
        .h(px(34.))
        .px(px(14.))
        .rounded(px(10.))
        .flex()
        .items_center()
        .cursor_pointer()
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .when(on, |d| d.bg(p.accent).text_color(white()))
        .when(!on, |d| {
            d.bg(track)
                .text_color(p.muted)
                .hover(move |s| s.text_color(text))
        })
        .child(label)
        .on_click(cx.listener(move |this, _, window, cx| {
            pick(this, window, cx);
            cx.notify();
        }))
}

pub fn toggle(
    id: &'static str,
    label: &'static str,
    checked: bool,
    cx: &mut Context<Blocky>,
    set: impl Fn(&mut Blocky, bool) + 'static,
) -> Div {
    let view = cx.entity();
    div()
        .flex()
        .items_center()
        .justify_between()
        .text_size(px(14.))
        .child(label)
        .child(
            Switch::new(id)
                .checked(checked)
                .accessibility_label(label)
                .on_click(move |value, _, cx| {
                    view.update(cx, |this, cx| {
                        set(this, *value);
                        cx.notify();
                    });
                }),
        )
}

fn stepper(
    id: &'static str,
    label: &'static str,
    value: u8,
    p: &Palette,
    cx: &mut Context<Blocky>,
    target: Target,
    set: fn(&mut GameSettings) -> &mut u8,
) -> Div {
    let step = |suffix: &str, glyph: IconName, delta: i8, cx: &mut Context<Blocky>| {
        div()
            .id(SharedString::from(format!("{id}-{suffix}")))
            .role(Role::Button)
            .test_support()
            .aria_label(format!("{label} {suffix}"))
            .size(px(30.))
            .rounded(px(8.))
            .bg(p.track)
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .child(Icon::new(glyph).size(px(14.)))
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(settings) = target(this) {
                    let slot = set(settings);
                    *slot = slot.saturating_add_signed(delta).clamp(3, 32);
                    cx.notify();
                }
            }))
    };
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .text_size(px(14.))
        .child(div().flex_1().child(label))
        .child(step("less", IconName::Minus, -1, cx))
        .child(
            div()
                .id(id)
                .test_support()
                .aria_label(value.to_string())
                .w(px(28.))
                .flex()
                .justify_center()
                .font_weight(FontWeight::BOLD)
                .child(value.to_string()),
        )
        .child(step("more", IconName::Plus, 1, cx))
}

pub type Target = fn(&mut Blocky) -> Option<&mut GameSettings>;

pub fn game_card(
    id: &'static str,
    settings: GameSettings,
    p: &Palette,
    cx: &mut Context<Blocky>,
    target: Target,
) -> Stateful<Div> {
    let row = || div().flex().flex_wrap().gap(px(8.));
    card(id, "Game", p)
        .flex_1()
        .child(
            field("Gamemode", p).child(row().children(GAMEMODES.map(|(mode, label)| {
                choice(
                    format!("gamemode-{}", label.to_lowercase()),
                    label,
                    settings.gamemode == mode,
                    p,
                    cx,
                    move |this, _, _| {
                        if let Some(settings) = target(this) {
                            settings.gamemode = mode;
                        }
                    },
                )
            }))),
        )
        .child(
            field("Difficulty", p).child(row().children(DIFFICULTIES.map(|(level, label)| {
                choice(
                    format!("difficulty-{}", label.to_lowercase()),
                    label,
                    settings.difficulty == level,
                    p,
                    cx,
                    move |this, _, _| {
                        if let Some(settings) = target(this) {
                            settings.difficulty = level;
                        }
                    },
                )
            }))),
        )
        .child(toggle("pvp", "PvP", settings.pvp, cx, move |this, on| {
            if let Some(settings) = target(this) {
                settings.pvp = on;
            }
        }))
        .child(toggle(
            "whitelist",
            "Whitelist",
            settings.whitelist,
            cx,
            move |this, on| {
                if let Some(settings) = target(this) {
                    settings.whitelist = on;
                }
            },
        ))
        .child(toggle(
            "online-mode",
            "Online mode",
            settings.online_mode,
            cx,
            move |this, on| {
                if let Some(settings) = target(this) {
                    settings.online_mode = on;
                }
            },
        ))
        .child(stepper(
            "view-distance",
            "View distance",
            settings.view_distance,
            p,
            cx,
            target,
            |s| &mut s.view_distance,
        ))
        .child(stepper(
            "simulation-distance",
            "Simulation distance",
            settings.simulation_distance,
            p,
            cx,
            target,
            |s| &mut s.simulation_distance,
        ))
}

pub fn render(view: &Blocky, p: &Palette, cx: &mut Context<Blocky>) -> AnyElement {
    let Some(wizard) = view.wizard.as_ref() else {
        return div().into_any_element();
    };
    let needed = wizard.version(cx).map(|version| java::required(&version));
    let java_line = match (needed, wizard.java) {
        (Some(needed), Some(found)) if found >= needed => {
            (format!("Java {needed} needed · Java {found} found"), p.ok)
        }
        (Some(needed), Some(found)) => (
            format!("Java {needed} needed · Java {found} found, too old"),
            p.warn,
        ),
        (Some(needed), None) => (format!("Java {needed} needed · Java not found"), p.warn),
        (None, _) => (String::new(), p.muted),
    };
    let row = || div().flex().flex_wrap().gap(px(8.));
    let server = card("create-server-card", "Server", p)
        .flex_1()
        .child(
            field("Name", p).child(
                div()
                    .id("create-name")
                    .test_support()
                    .child(Input::new(&wizard.name)),
            ),
        )
        .child(
            field("Software", p).child(row().children(TYPES.map(|(kind, label)| {
                choice(
                    format!("type-{}", label.to_lowercase()),
                    label,
                    wizard.server_type == kind,
                    p,
                    cx,
                    move |this, window, cx| {
                        if let Some(wizard) = this.wizard.as_mut()
                            && wizard.server_type != kind
                        {
                            wizard.server_type = kind;
                            this.load_versions(window, cx);
                        }
                    },
                )
            }))),
        )
        .child(
            field("Minecraft version", p).child(
                Select::new(&wizard.version)
                    .id("create-version")
                    .placeholder(if wizard.loading {
                        "Loading versions..."
                    } else {
                        "Choose a version"
                    })
                    .menu_max_h(px(280.)),
            ),
        )
        .child(
            div()
                .id("create-java")
                .test_support()
                .aria_label(java_line.0.clone())
                .text_size(px(13.))
                .text_color(java_line.1)
                .child(java_line.0),
        );
    let resources = card("create-resources", "Resources", p).child(field("Memory", p).child(
        row().children(MEMORY_GB.map(|gb| {
            choice(
                format!("memory-{gb}"),
                format!("{gb} GB"),
                wizard.memory_gb == gb,
                p,
                cx,
                move |this, _, _| {
                    if let Some(wizard) = this.wizard.as_mut() {
                        wizard.memory_gb = gb;
                    }
                },
            )
        })),
    ));
    let game = game_card("create-game", wizard.settings, p, cx, |this| {
        this.wizard.as_mut().map(|wizard| &mut wizard.settings)
    });
    let busy = wizard.busy;
    let submit = div()
        .id("create-submit")
        .role(Role::Button)
        .test_support()
        .aria_label(if busy {
            "Downloading..."
        } else {
            "Create server"
        })
        .h(px(44.))
        .px(px(22.))
        .rounded(px(12.))
        .flex()
        .items_center()
        .gap(px(10.))
        .bg(p.accent)
        .text_color(white())
        .font_weight(FontWeight::BOLD)
        .when(busy, |d| d.opacity(0.6))
        .when(!busy, |d| d.cursor_pointer().hover(|s| s.opacity(0.88)))
        .child(Icon::new(IconName::Plus).size(px(18.)))
        .child(if busy {
            "Downloading..."
        } else {
            "Create server"
        })
        .on_click(cx.listener(|this, _, window, cx| this.submit_wizard(window, cx)));
    div()
        .id("create-page")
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
                .text_size(px(30.))
                .font_weight(FontWeight::EXTRA_BOLD)
                .child("Create Server"),
        )
        .child(
            div()
                .flex()
                .gap(px(16.))
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap(px(16.))
                        .child(server)
                        .child(resources),
                )
                .child(game),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(16.))
                .child(div().flex_1().child(toggle(
                    "create-eula",
                    "I accept the Minecraft EULA (aka.ms/MinecraftEULA)",
                    wizard.eula,
                    cx,
                    |this, on| {
                        if let Some(wizard) = this.wizard.as_mut() {
                            wizard.eula = on;
                        }
                    },
                )))
                .children(wizard.error.clone().map(|error| {
                    div()
                        .id("create-error")
                        .test_support()
                        .aria_label(error.clone())
                        .text_size(px(13.))
                        .text_color(p.warn)
                        .child(error)
                }))
                .child(submit),
        )
        .into_any_element()
}
