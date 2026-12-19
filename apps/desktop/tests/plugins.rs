use std::path::{Path, PathBuf};
use std::time::Duration;

mod api;

use blocky_core::servers::Sources;
use blocky_desktop::{Blocky, Look};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext, ExternalPaths, FileDropEvent, TestAppContext, VisualTestContext, WindowHandle,
    base::Root, px, size,
};

fn home(test: &str, kind: &str) -> PathBuf {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("desktop-plugins-{test}"));
    let _ = std::fs::remove_dir_all(&home);
    let directory = home.join("servers").join("survival");
    std::fs::create_dir_all(directory.join("server/plugins")).unwrap();
    std::fs::write(directory.join("server/plugins/Essentials.jar"), [1u8; 10]).unwrap();
    let metadata = format!(
        r#"{{"id":"survival","name":"survival","version":"1.21.4","server_type":"{kind}","runtime":"local","status":"stopped","memory_mb":2048,"port":25565,"directory":{directory:?}}}"#
    );
    std::fs::write(directory.join("metadata.json"), metadata).unwrap();
    home
}

fn folder(home: &Path) -> PathBuf {
    home.join("servers/survival/server/plugins")
}

fn open(cx: &mut TestAppContext, home: &Path) -> WindowHandle<Root> {
    open_with(cx, home, Sources::at("http://127.0.0.1:9"))
}

fn open_with(cx: &mut TestAppContext, home: &Path, sources: Sources) -> WindowHandle<Root> {
    cx.update(blocky_desktop::init);
    let window = cx.open_window(size(px(1440.), px(960.)), |window, cx| {
        let blocky = cx.new(|cx| {
            let mut blocky = Blocky::new(home, sources, window, cx);
            blocky.look = Look::Nest;
            blocky
        });
        Root::new(blocky, window, cx)
    });
    click(cx, window, "nest-server-0");
    window
}

fn click(cx: &mut TestAppContext, window: WindowHandle<Root>, id: &'static str) {
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click(id, cx);
    })
    .unwrap();
    cx.run_until_parked();
}

fn label(cx: &mut TestAppContext, window: WindowHandle<Root>, id: &'static str) -> String {
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.find(id).label().unwrap_or_default().to_string()
    })
    .unwrap()
}

fn shown(cx: &mut TestAppContext, window: WindowHandle<Root>, id: &'static str) -> bool {
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.try_find(id).is_some()
    })
    .unwrap()
}

fn drop_file(cx: &mut TestAppContext, window: WindowHandle<Root>, path: PathBuf) {
    let center = cx
        .update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            window.find("plugin-list").bounds().center()
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_event(FileDropEvent::Entered {
        position: center,
        paths: ExternalPaths(vec![path].into()),
    });
    visual.simulate_event(FileDropEvent::Submit { position: center });
    visual.run_until_parked();
}

#[gpui_kit::test]
fn switches_adds_and_deletes_plugins(cx: &mut TestAppContext) {
    let home = home("manage", "paper");
    let window = open(cx, &home);
    click(cx, window, "nav-plugins");
    assert_eq!(label(cx, window, "plugin-0"), "Essentials.jar");
    assert_eq!(label(cx, window, "plugin-0-state"), "Enabled");
    click(cx, window, "plugin-0-switch");
    assert_eq!(
        label(cx, window, "plugins-message"),
        "Disabled Essentials.jar"
    );
    assert_eq!(label(cx, window, "plugin-0-state"), "Disabled");
    assert!(folder(&home).join("Essentials.jar.disabled").is_file());
    click(cx, window, "plugin-0-switch");
    assert_eq!(label(cx, window, "plugin-0-state"), "Enabled");

    let local = home.join("local");
    std::fs::create_dir_all(&local).unwrap();
    std::fs::write(local.join("LuckPerms.jar"), [2u8; 4]).unwrap();
    std::fs::write(local.join("readme.txt"), "no").unwrap();
    drop_file(cx, window, local.join("LuckPerms.jar"));
    assert_eq!(label(cx, window, "plugins-message"), "Added LuckPerms.jar");
    assert_eq!(label(cx, window, "plugin-1"), "LuckPerms.jar");
    drop_file(cx, window, local.join("readme.txt"));
    assert_eq!(
        label(cx, window, "plugins-message"),
        "readme.txt is not a plugin .jar file"
    );
    std::fs::write(local.join("LuckPerms.jar"), [3u8; 6]).unwrap();
    drop_file(cx, window, local.join("LuckPerms.jar"));
    cx.simulate_prompt_answer("Replace");
    cx.run_until_parked();
    assert_eq!(
        std::fs::read(folder(&home).join("LuckPerms.jar")).unwrap(),
        [3u8; 6]
    );

    click(cx, window, "plugin-1-delete");
    cx.simulate_prompt_answer("Cancel");
    cx.run_until_parked();
    assert!(folder(&home).join("LuckPerms.jar").exists());
    click(cx, window, "plugin-1-delete");
    cx.simulate_prompt_answer("Delete");
    cx.run_until_parked();
    assert_eq!(
        label(cx, window, "plugins-message"),
        "Deleted LuckPerms.jar"
    );
    assert!(!shown(cx, window, "plugin-1"));
}

#[gpui_kit::test]
fn modrinth_errors_stay_in_the_search_card(cx: &mut TestAppContext) {
    let home = home("offline", "paper");
    let window = open(cx, &home);
    click(cx, window, "nav-plugins");
    assert!(!shown(cx, window, "plugins-message"));
    assert!(label(cx, window, "modrinth-message").starts_with("error sending request"));
    assert_eq!(label(cx, window, "plugin-0"), "Essentials.jar");
}

#[gpui_kit::test]
fn vanilla_servers_have_no_plugins_page(cx: &mut TestAppContext) {
    let home = home("vanilla", "vanilla");
    let window = open(cx, &home);
    assert!(shown(cx, window, "nav-players"));
    assert!(!shown(cx, window, "nav-plugins"));
}

#[gpui_kit::test]
fn installs_and_updates_plugins_from_modrinth(cx: &mut TestAppContext) {
    let home = home("modrinth", "paper");
    std::fs::remove_file(folder(&home).join("Essentials.jar")).unwrap();
    let window = open_with(cx, &home, Sources::at(&api::modrinth()));
    click(cx, window, "nav-plugins");
    assert_eq!(label(cx, window, "modrinth-heading"), "Most popular");
    assert_eq!(label(cx, window, "found-0"), "EssentialsX");
    assert_eq!(label(cx, window, "found-0-icon"), "Icon");
    assert_eq!(label(cx, window, "found-1"), "Old Plugin");
    assert_eq!(label(cx, window, "found-1-icon"), "O");
    assert_eq!(label(cx, window, "found-1-install"), "Not for this version");
    assert!(shown(cx, window, "page-3"));
    assert!(!shown(cx, window, "page-previous"));
    click(cx, window, "page-2");
    assert_eq!(label(cx, window, "found-0"), "Page Two Plugin");
    assert!(shown(cx, window, "page-previous"));
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("modrinth-query", cx);
        window.input("essentials", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(label(cx, window, "modrinth-heading"), "Most popular");
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    assert_eq!(
        label(cx, window, "modrinth-heading"),
        "Results for essentials"
    );
    assert_eq!(label(cx, window, "found-0"), "EssentialsX");
    click(cx, window, "found-0-install");
    assert_eq!(
        label(cx, window, "plugins-message"),
        "Installed EssentialsX-2.21.0.jar, Vault.jar"
    );
    assert_eq!(label(cx, window, "plugin-1"), "Vault.jar");
    assert_eq!(label(cx, window, "plugin-0-icon"), "Icon");
    assert_eq!(label(cx, window, "plugin-1-icon"), "V");
    assert!(!shown(cx, window, "plugin-0-update"));
    assert_eq!(
        std::fs::read(folder(&home).join("Vault.jar")).unwrap(),
        b"vault"
    );

    rusqlite::Connection::open(home.join("blocky.db"))
        .unwrap()
        .execute(
            "UPDATE downloads SET version = 'ess1' WHERE project = 'P_ESS'",
            [],
        )
        .unwrap();
    click(cx, window, "nav-overview");
    click(cx, window, "nav-plugins");
    assert_eq!(label(cx, window, "plugin-0-version"), "2.21.0");
    click(cx, window, "plugin-0-update");
    assert_eq!(
        label(cx, window, "plugins-message"),
        "Updated EssentialsX-2.21.0.jar to 2.21.0"
    );
    assert!(!shown(cx, window, "plugin-0-update"));
}

#[gpui_kit::test]
fn fabric_servers_manage_mods(cx: &mut TestAppContext) {
    let home = home("mods", "fabric");
    let api = api::fake_api(|base| {
        vec![
            (
                "/v2/search".into(),
                br#"{"total_hits":2,"hits":[{"slug":"sodium","title":"Sodium","description":"Fast rendering","downloads":9000,"versions":["1.21.4"]}]}"#.to_vec(),
            ),
            (
                "/v2/project/sodium/version?loaders=%5B%22fabric%22%5D&game_versions=%5B%221.21.4%22%5D".into(),
                format!(r#"[{{"id":"s1","project_id":"P_SODIUM","version_number":"1.0","files":[{{"url":"{base}/sodium.jar","filename":"sodium.jar","primary":true}}],"dependencies":[]}}]"#).into_bytes(),
            ),
            ("/sodium.jar".into(), b"sodium".to_vec()),
        ]
    });
    let window = open_with(cx, &home, Sources::at(&api));
    assert_eq!(label(cx, window, "nav-plugins"), "Mods");
    click(cx, window, "nav-plugins");
    assert_eq!(label(cx, window, "plugin-add"), "Add mod");
    assert!(!shown(cx, window, "plugin-0"));
    assert_eq!(label(cx, window, "found-0"), "Sodium");
    click(cx, window, "found-0-install");
    assert_eq!(label(cx, window, "plugins-message"), "Installed sodium.jar");
    assert_eq!(label(cx, window, "plugin-0"), "sodium.jar");
    assert_eq!(
        std::fs::read(home.join("servers/survival/server/mods/sodium.jar")).unwrap(),
        b"sodium"
    );
}
