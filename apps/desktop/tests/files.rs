use std::path::{Path, PathBuf};

use blocky_core::servers::Sources;
use blocky_desktop::{Blocky, Look};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext, ExternalPaths, FileDropEvent, TestAppContext, VisualTestContext, WindowHandle,
    base::Root, px, size,
};

fn home(test: &str) -> PathBuf {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("files-{test}"));
    let _ = std::fs::remove_dir_all(&home);
    let directory = home.join("servers").join("survival");
    let server = directory.join("server");
    std::fs::create_dir_all(server.join("plugins")).unwrap();
    std::fs::create_dir_all(server.join("world")).unwrap();
    std::fs::write(server.join("plugins/config.yml"), "motd: hi\n").unwrap();
    std::fs::write(server.join("plugins/Essentials.jar"), [0u8, 159, 146, 150]).unwrap();
    std::fs::write(server.join("eula.txt"), "eula=true\n").unwrap();
    let metadata = format!(
        r#"{{"id":"survival","name":"survival","version":"1.21.4","server_type":"paper","runtime":"local","status":"stopped","memory_mb":2048,"port":25565,"directory":{directory:?}}}"#
    );
    std::fs::write(directory.join("metadata.json"), metadata).unwrap();
    home
}

fn server(home: &Path) -> PathBuf {
    home.join("servers/survival/server")
}

fn open(cx: &mut TestAppContext, home: &Path) -> WindowHandle<Root> {
    cx.update(blocky_desktop::init);
    let offline = Sources {
        paper: "http://127.0.0.1:9".into(),
        mojang: "http://127.0.0.1:9".into(),
    };
    let window = cx.open_window(size(px(1440.), px(960.)), |window, cx| {
        let blocky = cx.new(|cx| {
            let mut blocky = Blocky::new(home, offline, window, cx);
            blocky.look = Look::Nest;
            blocky
        });
        Root::new(blocky, window, cx)
    });
    click(cx, window, "nest-server-0");
    click(cx, window, "nav-files");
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

fn replace_text(cx: &mut TestAppContext, window: WindowHandle<Root>, id: &'static str, text: &str) {
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click(id, cx);
        window.press("secondary-a", cx);
        window.input(text, cx);
    })
    .unwrap();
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

#[gpui_kit::test]
fn browses_folders_and_edits_text_files(cx: &mut TestAppContext) {
    let home = home("edit");
    let window = open(cx, &home);
    assert_eq!(label(cx, window, "file-0"), "plugins");
    assert_eq!(label(cx, window, "file-1"), "world");
    assert_eq!(label(cx, window, "file-2"), "eula.txt");
    click(cx, window, "file-0");
    assert_eq!(label(cx, window, "files-crumb-1"), "plugins");
    assert_eq!(label(cx, window, "file-0"), "Essentials.jar");
    click(cx, window, "file-0");
    assert!(label(cx, window, "files-message").contains("is binary or larger than 1 MB"));
    click(cx, window, "file-1");
    assert!(shown(cx, window, "files-editor"));
    replace_text(cx, window, "files-text", "motd: welcome\n");
    click(cx, window, "files-save");
    assert_eq!(label(cx, window, "files-message"), "Saved");
    assert_eq!(
        std::fs::read_to_string(server(&home).join("plugins/config.yml")).unwrap(),
        "motd: welcome\n"
    );
    click(cx, window, "files-back");
    click(cx, window, "files-crumb-0");
    assert_eq!(label(cx, window, "file-0"), "plugins");
}

#[gpui_kit::test]
fn creates_renames_and_moves_with_replace_prompt(cx: &mut TestAppContext) {
    let home = home("change");
    let root = server(&home);
    let window = open(cx, &home);
    click(cx, window, "files-new-folder");
    replace_text(cx, window, "files-ask-input", "old");
    click(cx, window, "files-ask-ok");
    assert_eq!(label(cx, window, "files-message"), "Created folder old");
    assert!(root.join("old").is_dir());
    assert_eq!(label(cx, window, "file-3"), "eula.txt");
    click(cx, window, "file-rename-3");
    replace_text(cx, window, "files-ask-input", "terms.txt");
    click(cx, window, "files-ask-ok");
    assert_eq!(
        label(cx, window, "files-message"),
        "Renamed eula.txt to terms.txt"
    );
    std::fs::write(root.join("world/terms.txt"), "older").unwrap();
    click(cx, window, "file-move-3");
    replace_text(cx, window, "files-ask-input", "world");
    click(cx, window, "files-ask-ok");
    assert!(cx.has_pending_prompt());
    cx.simulate_prompt_answer("Cancel");
    cx.run_until_parked();
    assert_eq!(label(cx, window, "files-message"), "Kept world/terms.txt");
    assert!(root.join("terms.txt").exists());
    click(cx, window, "file-copy-3");
    replace_text(cx, window, "files-ask-input", "world");
    click(cx, window, "files-ask-ok");
    cx.simulate_prompt_answer("Replace");
    cx.run_until_parked();
    assert_eq!(
        label(cx, window, "files-message"),
        "Copied terms.txt to world/terms.txt"
    );
    assert_eq!(
        std::fs::read_to_string(root.join("world/terms.txt")).unwrap(),
        "eula=true\n"
    );
    click(cx, window, "file-move-0");
    replace_text(cx, window, "files-ask-input", "old");
    click(cx, window, "files-ask-ok");
    assert_eq!(
        label(cx, window, "files-message"),
        "cannot put old at old/old, inside itself"
    );
}

#[gpui_kit::test]
fn delete_asks_before_removing(cx: &mut TestAppContext) {
    let home = home("delete");
    let root = server(&home);
    let window = open(cx, &home);
    click(cx, window, "file-delete-1");
    cx.simulate_prompt_answer("Cancel");
    cx.run_until_parked();
    assert!(root.join("world").exists());
    click(cx, window, "file-delete-1");
    cx.simulate_prompt_answer("Delete");
    cx.run_until_parked();
    assert_eq!(label(cx, window, "files-message"), "Deleted world");
    assert!(!root.join("world").exists());
}

#[gpui_kit::test]
fn uploads_from_dialog_and_drop_and_downloads_to_chosen_path(cx: &mut TestAppContext) {
    let home = home("transfer");
    let root = server(&home);
    let local = home.join("local");
    std::fs::create_dir_all(&local).unwrap();
    std::fs::write(local.join("LuckPerms.jar"), "jar").unwrap();
    std::fs::write(local.join("whitelist.json"), "[]").unwrap();
    let window = open(cx, &home);
    click(cx, window, "file-0");
    click(cx, window, "files-upload");
    let chosen = local.join("LuckPerms.jar");
    cx.simulate_path_prompt_response(move |_| Some(vec![chosen]));
    cx.run_until_parked();
    assert_eq!(
        label(cx, window, "files-message"),
        "Uploaded plugins/LuckPerms.jar"
    );
    assert_eq!(
        std::fs::read_to_string(root.join("plugins/LuckPerms.jar")).unwrap(),
        "jar"
    );
    click(cx, window, "files-crumb-0");
    let center = cx
        .update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            window.find("files-list").bounds().center()
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_event(FileDropEvent::Entered {
        position: center,
        paths: ExternalPaths(vec![local.join("whitelist.json")].into()),
    });
    visual.simulate_event(FileDropEvent::Submit { position: center });
    visual.run_until_parked();
    assert_eq!(
        label(cx, window, "files-message"),
        "Uploaded whitelist.json"
    );
    assert!(root.join("whitelist.json").exists());
    assert_eq!(label(cx, window, "file-2"), "eula.txt");
    click(cx, window, "file-download-2");
    let target = local.join("eula-copy.txt");
    let picked = target.clone();
    cx.simulate_new_path_selection(move |_| Some(picked));
    cx.run_until_parked();
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "eula=true\n");
}
