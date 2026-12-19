mod common;

use std::time::Duration;

use chromiumoxide::{Browser, BrowserConfig, Page};
use common::{PASSWORD, Panel, add_server, create_admin, fake_api, home};
use futures_util::StreamExt;

async fn browser(home: &std::path::Path) -> Browser {
    let config = BrowserConfig::builder()
        .user_data_dir(home.join("chrome"))
        .launch_timeout(Duration::from_secs(90))
        .args(["--disable-dev-shm-usage", "--disable-gpu"])
        .no_sandbox()
        .new_headless_mode()
        .build()
        .unwrap();
    let (browser, mut handler) = Browser::launch(config).await.unwrap();
    tokio::spawn(async move { while handler.next().await.is_some() {} });
    browser
}

async fn text(page: &Page, selector: &str) -> String {
    for _ in 0..100 {
        if let Ok(element) = page.find_element(selector).await
            && let Ok(Some(text)) = element.inner_text().await
            && !text.is_empty()
        {
            return text;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("{selector} never showed text");
}

async fn clicked(page: &Page, selector: &str) -> chromiumoxide::Element {
    for _ in 0..100 {
        if let Ok(element) = page.find_element(selector).await
            && element.click().await.is_ok()
        {
            return element;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("{selector} never became clickable");
}

async fn fill(page: &Page, selector: &str, value: &str) {
    clicked(page, selector).await.type_str(value).await.unwrap();
}

async fn click(page: &Page, selector: &str) {
    clicked(page, selector).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn administrator_sets_up_signs_out_and_signs_in() {
    let home = home("browser");
    let panel = Panel::start(&home);
    let mut chrome = browser(&home).await;
    let page = chrome.new_page(panel.url.as_str()).await.unwrap();
    assert_eq!(text(&page, "#setup-form h1").await, "Create administrator");
    fill(&page, "#setup-code", "WRNG-CODE").await;
    fill(&page, "#setup-username", "admin").await;
    fill(&page, "#setup-password", PASSWORD).await;
    click(&page, "#setup-submit").await;
    assert_eq!(text(&page, "#form-error").await, "Wrong setup code");
    page.evaluate("document.getElementById('setup-code').value = ''")
        .await
        .unwrap();
    fill(&page, "#setup-code", panel.code.as_deref().unwrap()).await;
    click(&page, "#setup-submit").await;
    assert_eq!(text(&page, "#user-name").await, "admin");
    assert_eq!(text(&page, ".content h1").await, "Home");
    let theme = "document.documentElement.dataset.theme";
    assert_eq!(
        page.evaluate(theme)
            .await
            .unwrap()
            .into_value::<String>()
            .unwrap(),
        "dark"
    );
    click(&page, "#theme").await;
    assert_eq!(
        page.evaluate(theme)
            .await
            .unwrap()
            .into_value::<String>()
            .unwrap(),
        "light"
    );
    page.reload().await.unwrap();
    assert_eq!(text(&page, "#user-name").await, "admin");
    assert_eq!(
        page.evaluate(theme)
            .await
            .unwrap()
            .into_value::<String>()
            .unwrap(),
        "light"
    );
    click(&page, "#logout").await;
    assert_eq!(text(&page, "#login-form h1").await, "Sign in");
    fill(&page, "#login-username", "admin").await;
    fill(&page, "#login-password", "wrong-password").await;
    click(&page, "#login-submit").await;
    assert_eq!(
        text(&page, "#form-error").await,
        "Wrong username or password"
    );
    page.evaluate("document.getElementById('login-password').value = ''")
        .await
        .unwrap();
    fill(&page, "#login-password", PASSWORD).await;
    click(&page, "#login-submit").await;
    assert_eq!(text(&page, "#user-name").await, "admin");
    page.reload().await.unwrap();
    assert_eq!(text(&page, "#user-name").await, "admin");
    chrome.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn administrator_runs_a_server_from_the_console_page() {
    let home = home("browser-console");
    add_server(&home, "survival");
    let panel = Panel::start(&home);
    create_admin(&panel).await;
    let mut chrome = browser(&home).await;
    let page = chrome.new_page(panel.url.as_str()).await.unwrap();
    fill(&page, "#login-username", "admin").await;
    fill(&page, "#login-password", PASSWORD).await;
    click(&page, "#login-submit").await;
    assert_eq!(text(&page, "#server-survival .name").await, "survival");
    assert_eq!(text(&page, "#server-survival .pill").await, "Offline");
    wait_for_text(&page, "#summary-servers", "1").await;
    click(&page, "#power-survival").await;
    wait_for_text(&page, "#server-survival .pill", "Online").await;
    wait_for_text(&page, "#summary-online", "1").await;
    click(&page, "#server-survival").await;
    assert_eq!(text(&page, "#server-name").await, "survival");
    wait_for_text(&page, "#server-status", "Online").await;
    wait_for_text(&page, "#sidebar-server", "Paper").await;
    click(&page, "#nav-console").await;
    wait_for_text(&page, "#page-title", "Console").await;
    wait_for_text(&page, "#console-log", "Done (").await;
    fill(&page, "#console-input", "say hi").await;
    click(&page, "#console-send").await;
    wait_for_text(&page, "#console-log", "command: say hi").await;
    js(&page, "socket.close(); 'closed'").await;
    for _ in 0..100 {
        if js(
            &page,
            "String(socket.readyState === WebSocket.OPEN && socket.url.endsWith('/survival'))",
        )
        .await
            == "true"
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    fill(&page, "#console-input", "say again").await;
    click(&page, "#console-send").await;
    wait_for_text(&page, "#console-log", "command: say again").await;
    assert_eq!(
        js(&page, "String([...document.querySelectorAll('#console-log div')].filter(line => line.textContent.includes('Done (')).length)").await,
        "1"
    );
    let scrolled = |script: &str| {
        format!(
            "(() => {{ const log = document.getElementById('console-log'); {script}; return String(log.scrollHeight - log.scrollTop - log.clientHeight < 2); }})()"
        )
    };
    assert_eq!(
        js(
            &page,
            &scrolled("for (let i = 0; i < 200; i++) logLine('line ' + i)")
        )
        .await,
        "true"
    );
    assert_eq!(
        js(
            &page,
            &scrolled("log.scrollTop = 0; logLine('while reading')")
        )
        .await,
        "false"
    );
    assert_eq!(
        js(
            &page,
            "String(document.getElementById('console-log').scrollTop)"
        )
        .await,
        "0"
    );
    assert_eq!(
        js(
            &page,
            &scrolled("log.scrollTop = log.scrollHeight; logLine('back at the end')")
        )
        .await,
        "true"
    );
    click(&page, "#action-stop").await;
    wait_for_text(&page, "#server-status", "Offline").await;
    assert!(text(&page, "#action-start").await.contains("Start"));
    chrome.close().await.unwrap();
}

async fn wait_for_value(page: &Page, id: &str, expected: &str) {
    let script = format!("document.getElementById('{id}').value");
    for _ in 0..300 {
        let value = page
            .evaluate(script.as_str())
            .await
            .unwrap()
            .into_value::<String>();
        if value.is_ok_and(|value| value == expected) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("#{id} never had value {expected:?}");
}

async fn wait_for_text(page: &Page, selector: &str, expected: &str) {
    let mut current = None;
    for _ in 0..300 {
        current = match page.find_element(selector).await {
            Ok(element) => element.inner_text().await.ok().flatten(),
            Err(_) => None,
        };
        if current
            .as_deref()
            .is_some_and(|text| text.contains(expected))
        {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("{selector} never contained {expected}, has {current:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn administrator_creates_a_server_with_the_wizard() {
    let home = home("browser-create");
    let panel = Panel::start_with(&home, &fake_api());
    create_admin(&panel).await;
    let mut chrome = browser(&home).await;
    let page = chrome.new_page(panel.url.as_str()).await.unwrap();
    fill(&page, "#login-username", "admin").await;
    fill(&page, "#login-password", PASSWORD).await;
    click(&page, "#login-submit").await;
    assert_eq!(text(&page, "#server-list .empty").await, "No servers yet");
    click(&page, "#new-server").await;
    wait_for_text(
        &page,
        "#create-java",
        "Java 21 found, but Minecraft 26.1.2 needs Java 25",
    )
    .await;
    fill(&page, "#create-name", "smp").await;
    click(&page, "#create-submit").await;
    assert_eq!(
        text(&page, "#create-error").await,
        "Accept the Minecraft EULA to continue"
    );
    page.evaluate("document.getElementById('create-version').value = '1.21.4'")
        .await
        .unwrap();
    click(&page, "#create-eula").await;
    click(&page, "#create-submit").await;
    wait_for_text(&page, "#server-smp .pill", "Offline").await;
    assert!(home.join("servers/smp/server/server.jar").exists());
    chrome.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn administrator_edits_server_properties() {
    let home = home("browser-settings");
    add_server(&home, "survival");
    let file = home.join("servers/survival/server/server.properties");
    std::fs::write(
        &file,
        "gamemode=survival\npvp=true\nmotd=Hello\nspawn-protection=16\n",
    )
    .unwrap();
    let panel = Panel::start(&home);
    create_admin(&panel).await;
    let mut chrome = browser(&home).await;
    let page = chrome.new_page(panel.url.as_str()).await.unwrap();
    fill(&page, "#login-username", "admin").await;
    fill(&page, "#login-password", PASSWORD).await;
    click(&page, "#login-submit").await;
    click(&page, "#server-survival").await;
    assert_eq!(text(&page, "#server-name").await, "survival");
    click(&page, "#nav-settings").await;
    click(&page, "#prop-pvp").await;
    page.evaluate("document.getElementById('prop-motd').value = ''")
        .await
        .unwrap();
    fill(&page, "#prop-motd", "Welcome").await;
    page.evaluate("document.getElementById('prop-spawn-protection').value = ''")
        .await
        .unwrap();
    fill(&page, "#prop-spawn-protection", "8").await;
    click(&page, "#settings-save").await;
    wait_for_text(&page, "#settings-message", "Saved").await;
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "gamemode=survival\npvp=false\nmotd=Welcome\nspawn-protection=16\nmax-players=20\nserver-port=25565\n"
            .replace("spawn-protection=16", "spawn-protection=8")
    );
    page.evaluate("document.getElementById('prop-spawn-protection').value = ''")
        .await
        .unwrap();
    fill(&page, "#prop-spawn-protection", "-1").await;
    click(&page, "#settings-save").await;
    wait_for_text(&page, "#settings-message", "spawn-protection=-1 is invalid").await;
    chrome.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn administrator_reads_logs() {
    let home = home("browser-logs");
    add_server(&home, "survival");
    let logs = home.join("servers/survival/server/logs");
    std::fs::create_dir_all(&logs).unwrap();
    std::fs::write(logs.join("latest.log"), "[12:00:01] Done (1.0s)!\n").unwrap();
    std::fs::write(logs.join("debug.log"), "[11:00:00] Debugging\n").unwrap();
    let panel = Panel::start(&home);
    create_admin(&panel).await;
    let mut chrome = browser(&home).await;
    let page = chrome.new_page(panel.url.as_str()).await.unwrap();
    fill(&page, "#login-username", "admin").await;
    fill(&page, "#login-password", PASSWORD).await;
    click(&page, "#login-submit").await;
    click(&page, "#server-survival").await;
    assert_eq!(text(&page, "#server-name").await, "survival");
    click(&page, "#nav-logs").await;
    assert_eq!(text(&page, "#log-file-0").await, "latest.log");
    wait_for_text(&page, "#log-text", "Done (1.0s)!").await;
    click(&page, "#log-file-1").await;
    wait_for_text(&page, "#log-text", "Debugging").await;
    chrome.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn administrator_manages_files() {
    let home = home("browser-files");
    add_server(&home, "survival");
    let root = home.join("servers/survival/server");
    std::fs::create_dir_all(root.join("plugins/Essentials")).unwrap();
    std::fs::write(root.join("plugins/Essentials/config.yml"), "motd: hi\n").unwrap();
    let panel = Panel::start(&home);
    create_admin(&panel).await;
    let mut chrome = browser(&home).await;
    let page = chrome.new_page(panel.url.as_str()).await.unwrap();
    fill(&page, "#login-username", "admin").await;
    fill(&page, "#login-password", PASSWORD).await;
    click(&page, "#login-submit").await;
    click(&page, "#server-survival").await;
    assert_eq!(text(&page, "#server-name").await, "survival");
    click(&page, "#nav-files").await;
    wait_for_text(&page, "#entry-0 .name", "plugins").await;
    click(&page, "#entry-0 .name").await;
    wait_for_text(&page, "#files-path", "plugins").await;
    click(&page, "#entry-0 .name").await;
    wait_for_text(&page, "#files-path", "Essentials").await;
    click(&page, "#entry-0 .name").await;
    wait_for_text(&page, "#editor-path", "config.yml").await;
    wait_for_value(&page, "editor-text", "motd: hi\n").await;
    page.evaluate("document.getElementById('editor-text').value = 'motd: hello\\n'")
        .await
        .unwrap();
    click(&page, "#editor-save").await;
    wait_for_text(&page, "#editor-message", "Saved").await;
    assert_eq!(
        std::fs::read_to_string(root.join("plugins/Essentials/config.yml")).unwrap(),
        "motd: hello\n"
    );

    page.evaluate("history.back()").await.unwrap();
    wait_for_text(&page, "#entry-0 .name", "config.yml").await;
    click(&page, "#entry-0-rename").await;
    page.evaluate("document.getElementById('ask-input').value = ''")
        .await
        .unwrap();
    fill(&page, "#ask-input", "settings.yml").await;
    click(&page, "#ask-submit").await;
    wait_for_text(&page, "#entry-0 .name", "settings.yml").await;
    assert!(root.join("plugins/Essentials/settings.yml").exists());

    let drop = "const list = document.getElementById('file-list'); const data = new DataTransfer(); data.items.add(new File(['abc'], 'settings.yml')); list.dispatchEvent(new DragEvent('drop', { dataTransfer: data, bubbles: true, cancelable: true }));";
    page.evaluate(drop).await.unwrap();
    wait_for_text(&page, "#ask-message", "already exists. Replace it?").await;
    click(&page, "#ask-submit").await;
    wait_for_text(&page, "#entry-0 .size", "3 B").await;
    assert_eq!(
        std::fs::read_to_string(root.join("plugins/Essentials/settings.yml")).unwrap(),
        "abc"
    );

    click(&page, "#entry-0-delete").await;
    wait_for_text(&page, "#ask-message", "This cannot be undone").await;
    click(&page, "#ask-submit").await;
    wait_for_text(&page, "#file-list", "This folder is empty").await;
    assert!(!root.join("plugins/Essentials/settings.yml").exists());
    chrome.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn administrator_backs_up_and_restores() {
    let home = home("browser-backups");
    add_server(&home, "survival");
    let level = home.join("servers/survival/server/level.dat");
    std::fs::write(&level, "before").unwrap();
    let panel = Panel::start(&home);
    create_admin(&panel).await;
    let mut chrome = browser(&home).await;
    let page = chrome.new_page(panel.url.as_str()).await.unwrap();
    fill(&page, "#login-username", "admin").await;
    fill(&page, "#login-password", PASSWORD).await;
    click(&page, "#login-submit").await;
    click(&page, "#server-survival").await;
    assert_eq!(text(&page, "#server-name").await, "survival");
    click(&page, "#nav-backups").await;
    wait_for_text(&page, "#backup-list", "No backups yet").await;
    click(&page, "#backup-create").await;
    wait_for_text(&page, "#backups-message", "Created backup").await;
    wait_for_text(&page, "#backup-0 .name", ".zip").await;
    std::fs::write(&level, "after").unwrap();
    click(&page, "#backup-0-restore").await;
    wait_for_text(&page, "#ask-message", "saved as a new backup first").await;
    click(&page, "#ask-submit").await;
    wait_for_text(&page, "#backups-message", "The previous state is backup").await;
    assert_eq!(std::fs::read_to_string(&level).unwrap(), "before");
    wait_for_text(&page, "#backup-1 .name", ".zip").await;
    click(&page, "#backup-0-delete").await;
    wait_for_text(&page, "#ask-message", "This cannot be undone").await;
    click(&page, "#ask-submit").await;
    wait_for_text(&page, "#backups-message", "Deleted").await;
    assert_eq!(
        std::fs::read_dir(home.join("backups/survival"))
            .unwrap()
            .count(),
        1
    );
    page.evaluate("document.getElementById('auto-every').value = '6'")
        .await
        .unwrap();
    page.evaluate("document.getElementById('auto-keep').value = ''")
        .await
        .unwrap();
    fill(&page, "#auto-keep", "3").await;
    click(&page, "#auto-save").await;
    wait_for_text(
        &page,
        "#backups-message",
        "Automatic backups every 6 h, keeping 3",
    )
    .await;
    std::fs::write(
        home.join("backups/survival/2020-01-01_00-00-00-auto.zip"),
        "z",
    )
    .unwrap();
    click(&page, "#nav-console").await;
    click(&page, "#nav-backups").await;
    wait_for_text(&page, "#backup-1", "Automatic").await;
    wait_for_value(&page, "auto-every", "6").await;
    wait_for_value(&page, "auto-keep", "3").await;
    chrome.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn administrator_sees_stats_and_manages_players() {
    let home = home("browser-players");
    add_server(&home, "survival");
    std::fs::write(
        home.join("servers/survival/server/server.properties"),
        "server-port=25731\nmax-players=4\n",
    )
    .unwrap();
    let panel = Panel::start(&home);
    create_admin(&panel).await;
    let mut chrome = browser(&home).await;
    let page = chrome.new_page(panel.url.as_str()).await.unwrap();
    fill(&page, "#login-username", "admin").await;
    fill(&page, "#login-password", PASSWORD).await;
    click(&page, "#login-submit").await;
    wait_for_text(&page, "#free-memory", " GB free of ").await;
    wait_for_text(&page, "#free-disk", " GB free of ").await;
    click(&page, "#server-survival").await;
    assert_eq!(text(&page, "#stat-cpu").await, "Offline");
    wait_for_text(&page, "#server-address", "127.0.0.1:25565").await;
    click(&page, "#action-start").await;
    wait_for_text(&page, "#stat-memory", " MB").await;
    click(&page, "#nav-console").await;
    wait_for_text(&page, "#console-log", "Done (").await;
    fill(&page, "#console-input", "join Alex").await;
    click(&page, "#console-send").await;
    wait_for_text(&page, "#console-log", "Alex joined the game").await;
    click(&page, "#nav-overview").await;
    wait_for_text(&page, "#stat-players", "1 / 4").await;
    click(&page, "#nav-back").await;
    wait_for_text(&page, "#summary-players", "1").await;
    click(&page, "#server-survival").await;
    click(&page, "#nav-players").await;
    wait_for_text(&page, "#player-0 .name", "Alex").await;
    assert_eq!(text(&page, "#players-heading").await, "Online 1 / 4");
    click(&page, "#player-0-kick").await;
    wait_for_text(&page, "#players-message", "Sent: kick Alex").await;
    fill(&page, "#whitelist-input", "Steve").await;
    click(&page, "#whitelist-add").await;
    wait_for_text(&page, "#players-message", "Sent: whitelist add Steve").await;
    click(&page, "#action-stop").await;
    wait_for_text(&page, "#server-status", "Offline").await;
    chrome.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn administrator_manages_plugins() {
    let home = home("browser-plugins");
    add_server(&home, "survival");
    let folder = home.join("servers/survival/server/plugins");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("Essentials.jar"), [1u8; 10]).unwrap();
    let panel = Panel::start(&home);
    create_admin(&panel).await;
    let mut chrome = browser(&home).await;
    let page = chrome.new_page(panel.url.as_str()).await.unwrap();
    fill(&page, "#login-username", "admin").await;
    fill(&page, "#login-password", PASSWORD).await;
    click(&page, "#login-submit").await;
    click(&page, "#server-survival").await;
    assert_eq!(text(&page, "#server-name").await, "survival");
    click(&page, "#nav-plugins").await;
    wait_for_text(&page, "#plugin-0 .name", "Essentials.jar").await;
    click(&page, "#plugin-0-disable").await;
    wait_for_text(&page, "#plugins-message", "Disabled Essentials.jar").await;
    wait_for_text(&page, "#plugin-0", "Disabled").await;
    assert!(folder.join("Essentials.jar.disabled").is_file());
    click(&page, "#plugin-0-enable").await;
    wait_for_text(&page, "#plugins-message", "Enabled Essentials.jar").await;
    let upload = "const input = document.getElementById('plugin-input'); const data = new DataTransfer(); data.items.add(new File(['abc'], 'Essentials.jar')); input.files = data.files; input.dispatchEvent(new Event('change'));";
    page.evaluate(upload).await.unwrap();
    wait_for_text(&page, "#ask-message", "already exists. Replace it?").await;
    click(&page, "#ask-submit").await;
    wait_for_text(&page, "#plugins-message", "Added Essentials.jar").await;
    assert_eq!(
        std::fs::read(folder.join("Essentials.jar")).unwrap(),
        b"abc"
    );
    click(&page, "#plugin-0-delete").await;
    wait_for_text(&page, "#ask-message", "This cannot be undone").await;
    click(&page, "#ask-submit").await;
    wait_for_text(&page, "#plugin-list", "No plugins yet").await;
    chrome.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn administrator_sees_activity_and_crash_notifications() {
    let home = home("browser-activity");
    add_server(&home, "survival");
    add_server(&home, "creative");
    let panel = Panel::start(&home);
    create_admin(&panel).await;
    let mut chrome = browser(&home).await;
    let page = chrome.new_page(panel.url.as_str()).await.unwrap();
    fill(&page, "#login-username", "admin").await;
    fill(&page, "#login-password", PASSWORD).await;
    click(&page, "#login-submit").await;
    click(&page, "#nav-activity").await;
    wait_for_text(&page, "#activity-list", "Nothing happened yet").await;
    click(&page, "#nav-home").await;
    click(&page, "#server-survival").await;
    click(&page, "#action-start").await;
    click(&page, "#nav-console").await;
    wait_for_text(&page, "#console-log", "Done (").await;
    fill(&page, "#console-input", "crash").await;
    click(&page, "#console-send").await;
    wait_for_text(&page, "#server-status", "Crashed").await;
    wait_for_text(&page, "#bell-count", "1").await;
    click(&page, "#bell").await;
    wait_for_text(&page, "#notification-0", "Crashed with exit code 3").await;
    let unread = "document.getElementById('bell-count').hidden";
    assert!(
        page.evaluate(unread)
            .await
            .unwrap()
            .into_value::<bool>()
            .unwrap()
    );
    click(&page, "#bell-all").await;
    wait_for_text(&page, "#event-0", "survival").await;
    wait_for_text(&page, "#event-0", "Crashed with exit code 3").await;
    wait_for_text(&page, "#event-1", "Started").await;
    page.evaluate(
        "const filter = document.getElementById('activity-server'); filter.value = 'creative'; filter.dispatchEvent(new Event('change'))",
    )
    .await
    .unwrap();
    wait_for_text(&page, "#activity-list", "Nothing happened yet").await;
    page.reload().await.unwrap();
    wait_for_text(&page, "#bell-list", "Crashed with exit code 3").await;
    assert!(
        page.evaluate(unread)
            .await
            .unwrap()
            .into_value::<bool>()
            .unwrap()
    );
    chrome.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn administrator_finds_plugins_and_files_with_ctrl_k() {
    let home = home("browser-search");
    add_server(&home, "survival");
    let server = home.join("servers/survival/server");
    std::fs::create_dir_all(server.join("plugins")).unwrap();
    std::fs::write(server.join("plugins/Essentials.jar"), "jar").unwrap();
    std::fs::write(server.join("notes.txt"), "remember the spawn").unwrap();
    let panel = Panel::start(&home);
    create_admin(&panel).await;
    let mut chrome = browser(&home).await;
    let page = chrome.new_page(panel.url.as_str()).await.unwrap();
    fill(&page, "#login-username", "admin").await;
    fill(&page, "#login-password", PASSWORD).await;
    click(&page, "#login-submit").await;
    wait_for_text(&page, "#search-open", "Search").await;
    page.evaluate(
        "document.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', ctrlKey: true }))",
    )
    .await
    .unwrap();
    fill(&page, "#search-input", "essen").await;
    wait_for_text(&page, "#hit-0", "Essentials.jar").await;
    wait_for_text(&page, "#hit-0", "Plugin · survival").await;
    click(&page, "#hit-0").await;
    wait_for_text(&page, "#plugin-list", "Essentials.jar").await;
    click(&page, "#search-open").await;
    fill(&page, "#search-input", "zzz").await;
    wait_for_text(&page, "#search-results", "Nothing found").await;
    page.evaluate("document.getElementById('search-input').value = ''")
        .await
        .unwrap();
    fill(&page, "#search-input", "notes").await;
    wait_for_text(&page, "#hit-0", "File · survival").await;
    page.find_element("#search-input")
        .await
        .unwrap()
        .press_key("Enter")
        .await
        .unwrap();
    wait_for_text(&page, "#editor-path", "notes.txt").await;
    chrome.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn administrator_deletes_a_server_after_typing_its_name() {
    let home = home("browser-remove");
    add_server(&home, "survival");
    add_server(&home, "creative");
    let panel = Panel::start(&home);
    create_admin(&panel).await;
    let mut chrome = browser(&home).await;
    let page = chrome.new_page(panel.url.as_str()).await.unwrap();
    fill(&page, "#login-username", "admin").await;
    fill(&page, "#login-password", PASSWORD).await;
    click(&page, "#login-submit").await;
    click(&page, "#server-creative").await;
    click(&page, "#nav-settings").await;
    let disabled = "document.getElementById('delete-submit').disabled";
    fill(&page, "#delete-name", "creativ").await;
    assert!(
        page.evaluate(disabled)
            .await
            .unwrap()
            .into_value::<bool>()
            .unwrap()
    );
    fill(&page, "#delete-name", "e").await;
    assert!(
        !page
            .evaluate(disabled)
            .await
            .unwrap()
            .into_value::<bool>()
            .unwrap()
    );
    click(&page, "#delete-submit").await;
    wait_for_text(&page, "h1", "Home").await;
    wait_for_text(&page, "#summary-servers", "1").await;
    assert!(page.find_element("#server-creative").await.is_err());
    assert!(!home.join("servers/creative").exists());
    chrome.close().await.unwrap();
}

async fn js(page: &Page, script: &str) -> String {
    let value: serde_json::Value = page.evaluate(script).await.unwrap().into_value().unwrap();
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_string)
}

async fn hidden(page: &Page, selector: &str) -> bool {
    let script = format!(
        "(() => {{ const node = document.querySelector('{selector}'); return !node || node.offsetParent === null; }})()"
    );
    page.evaluate(script.as_str())
        .await
        .unwrap()
        .into_value::<bool>()
        .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn administrator_adds_a_viewer_who_only_sees_what_the_role_allows() {
    let home = home("browser-users");
    add_server(&home, "survival");
    let panel = Panel::start(&home);
    create_admin(&panel).await;
    let mut chrome = browser(&home).await;
    let page = chrome.new_page(panel.url.as_str()).await.unwrap();
    fill(&page, "#login-username", "admin").await;
    fill(&page, "#login-password", PASSWORD).await;
    click(&page, "#login-submit").await;
    click(&page, "#nav-users").await;
    wait_for_text(&page, "#user-list", "admin").await;
    fill(&page, "#new-username", "vera").await;
    fill(&page, "#new-password", PASSWORD).await;
    page.evaluate("document.getElementById('new-role').value = 'viewer'")
        .await
        .unwrap();
    click(&page, "#user-add").await;
    wait_for_text(&page, "#users-message", "Added vera").await;
    wait_for_text(&page, "#user-vera", "vera").await;
    page.evaluate(
        "const select = document.getElementById('role-admin'); select.value = 'viewer'; select.dispatchEvent(new Event('change'))",
    )
    .await
    .unwrap();
    wait_for_text(&page, "#users-message", "Keep at least one admin").await;
    click(&page, "#reset-vera").await;
    fill(&page, "#ask-input", "vera-reset-pass").await;
    click(&page, "#ask-submit").await;
    wait_for_text(&page, "#users-message", "Saved vera").await;
    click(&page, "#logout").await;
    fill(&page, "#login-username", "vera").await;
    fill(&page, "#login-password", "vera-reset-pass").await;
    click(&page, "#login-submit").await;
    wait_for_text(&page, "#server-list", "survival").await;
    assert!(page.find_element("#nav-users").await.is_err());
    assert!(hidden(&page, "#new-server").await);
    assert!(hidden(&page, "#power-survival").await);
    click(&page, "#server-survival").await;
    wait_for_text(&page, "#server-name", "survival").await;
    assert!(page.find_element("#nav-console").await.is_ok());
    assert!(page.find_element("#nav-files").await.is_err());
    assert!(page.find_element("#nav-settings").await.is_err());
    assert!(hidden(&page, "#server-actions").await);
    click(&page, "#user-name").await;
    fill(&page, "#current-password", "vera-reset-pass").await;
    fill(&page, "#new-own-password", "vera-own-pass").await;
    click(&page, "#password-submit").await;
    wait_for_text(&page, "#password-message", "Password changed").await;
    chrome.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn administrator_installs_and_updates_a_plugin_from_modrinth() {
    let home = home("browser-modrinth");
    add_server(&home, "survival");
    let panel = Panel::start_with(&home, &common::modrinth_api());
    create_admin(&panel).await;
    let mut chrome = browser(&home).await;
    let page = chrome.new_page(panel.url.as_str()).await.unwrap();
    fill(&page, "#login-username", "admin").await;
    fill(&page, "#login-password", PASSWORD).await;
    click(&page, "#login-submit").await;
    click(&page, "#server-survival").await;
    click(&page, "#nav-plugins").await;
    wait_for_text(&page, "#plugin-list", "No plugins yet").await;
    wait_for_text(&page, "#modrinth-heading", "Most popular").await;
    wait_for_text(&page, "#found-0", "EssentialsX").await;
    wait_for_text(&page, "#found-0", "The essential plugin").await;
    assert!(
        js(&page, "document.querySelector('#found-0 img.icon').src")
            .await
            .ends_with("/icons/essentials.png")
    );
    assert_eq!(text(&page, "#found-1 .name").await, "Old Plugin");
    assert_eq!(
        js(&page, "document.querySelector('#found-1').className").await,
        "addon off"
    );
    assert_eq!(text(&page, "#found-1 .icon").await, "O");
    assert_eq!(
        text(&page, "#found-1-install").await,
        "Not for this version"
    );
    assert_eq!(
        js(&page, "getComputedStyle(document.querySelector('#modrinth-results')).gridTemplateColumns.split(' ').length").await,
        "2"
    );
    assert_eq!(
        text(&page, "#modrinth-pages")
            .await
            .split_whitespace()
            .collect::<Vec<_>>(),
        ["1", "2", "3", "Next"]
    );
    click(&page, "#page-2").await;
    wait_for_text(&page, "#found-0", "Page Two Plugin").await;
    assert_eq!(
        js(
            &page,
            "document.querySelector('#page-2').getAttribute('aria-current')"
        )
        .await,
        "page"
    );
    assert_eq!(text(&page, "#page-previous").await, "Previous");
    fill(&page, "#modrinth-query", "essentials").await;
    wait_for_text(&page, "#modrinth-heading", "Results for essentials").await;
    wait_for_text(&page, "#found-0", "EssentialsX").await;
    click(&page, "#found-0-install").await;
    wait_for_text(
        &page,
        "#plugins-message",
        "Installed EssentialsX-2.21.0.jar, Vault.jar",
    )
    .await;
    wait_for_text(&page, "#plugin-1 .name", "Vault.jar").await;
    assert!(
        js(&page, "document.querySelector('#plugin-0 img.icon').src")
            .await
            .ends_with("/icons/essentials.png")
    );
    assert_eq!(text(&page, "#plugin-1 .icon").await, "V");
    rusqlite::Connection::open(home.join("blocky.db"))
        .unwrap()
        .execute(
            "UPDATE downloads SET version = 'ess1' WHERE project = 'P_ESS'",
            [],
        )
        .unwrap();
    click(&page, "#nav-console").await;
    click(&page, "#nav-plugins").await;
    wait_for_text(&page, "#plugin-0-update", "Update to 2.21.0").await;
    click(&page, "#plugin-0-update").await;
    wait_for_text(
        &page,
        "#plugins-message",
        "Updated EssentialsX-2.21.0.jar to 2.21.0",
    )
    .await;
    chrome.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn administrator_sees_join_addresses_and_changes_the_port() {
    let home = home("browser-network");
    add_server(&home, "survival");
    std::fs::write(
        home.join("servers/survival/server/server.properties"),
        "server-port=25795\n",
    )
    .unwrap();
    let api = common::serve_routes(|_| vec![("/".into(), b"203.0.113.7".to_vec())]);
    let panel = Panel::start_with(&home, &api);
    create_admin(&panel).await;
    let mut chrome = browser(&home).await;
    let page = chrome.new_page(panel.url.as_str()).await.unwrap();
    fill(&page, "#login-username", "admin").await;
    fill(&page, "#login-password", PASSWORD).await;
    click(&page, "#login-submit").await;
    click(&page, "#server-survival").await;
    click(&page, "#nav-network").await;
    wait_for_text(&page, "#address-local", "127.0.0.1:25795").await;
    assert_eq!(text(&page, "#forward-port").await, "25795");
    click(&page, "#public-show").await;
    wait_for_text(&page, "#address-public", "203.0.113.7:25795").await;
    page.evaluate("document.getElementById('port-input').value = ''")
        .await
        .unwrap();
    fill(&page, "#port-input", "25796").await;
    click(&page, "#port-save").await;
    wait_for_text(&page, "#network-message", "Port changed to 25796").await;
    wait_for_text(&page, "#address-local", "127.0.0.1:25796").await;
    assert!(!hidden(&page, "#public-show").await);
    assert!(hidden(&page, "#copy-public").await);
    chrome.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn fabric_servers_show_mods_from_modrinth() {
    let home = home("browser-mods");
    add_server(&home, "modded");
    let metadata = home.join("servers/modded/metadata.json");
    let text_before = std::fs::read_to_string(&metadata).unwrap();
    std::fs::write(&metadata, text_before.replace("\"paper\"", "\"fabric\"")).unwrap();
    let api = common::serve_routes(|base| {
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
    let panel = Panel::start_with(&home, &api);
    create_admin(&panel).await;
    let mut chrome = browser(&home).await;
    let page = chrome.new_page(panel.url.as_str()).await.unwrap();
    fill(&page, "#login-username", "admin").await;
    fill(&page, "#login-password", PASSWORD).await;
    click(&page, "#login-submit").await;
    click(&page, "#server-modded").await;
    wait_for_text(&page, "#nav-plugins", "Mods").await;
    click(&page, "#nav-plugins").await;
    wait_for_text(&page, "#plugin-list", "No mods yet").await;
    assert_eq!(text(&page, "#page-title").await, "Mods");
    assert_eq!(
        text(&page, "#modrinth-title").await,
        "Find mods on Modrinth"
    );
    wait_for_text(&page, "#found-0", "Sodium").await;
    click(&page, "#found-0-install").await;
    wait_for_text(&page, "#plugins-message", "Installed sodium.jar").await;
    assert_eq!(
        std::fs::read(home.join("servers/modded/server/mods/sodium.jar")).unwrap(),
        b"sodium"
    );
    chrome.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn turning_on_two_factor_adds_a_code_step_to_sign_in() {
    let home = home("browser-two-factor");
    let panel = Panel::start(&home);
    create_admin(&panel).await;
    let mut chrome = browser(&home).await;
    let page = chrome.new_page(panel.url.as_str()).await.unwrap();
    fill(&page, "#login-username", "admin").await;
    fill(&page, "#login-password", PASSWORD).await;
    click(&page, "#login-submit").await;
    wait_for_text(&page, "#user-name", "admin").await;
    click(&page, "#user-name").await;
    wait_for_text(
        &page,
        "#two-factor-state",
        "Off: signing in needs only your password.",
    )
    .await;
    click(&page, "#two-factor-start").await;
    let secret = text(&page, "#two-factor-secret").await;
    assert!(page.find_element("#two-factor-qr svg").await.is_ok());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    fill(
        &page,
        "#two-factor-code",
        &blocky_server::totp::code(&secret, now).unwrap(),
    )
    .await;
    click(&page, "#two-factor-confirm").await;
    wait_for_text(&page, "#two-factor-message", "Two-factor sign-in is on").await;
    wait_for_text(
        &page,
        "#two-factor-state",
        "On: signing in asks for a code from your authenticator app.",
    )
    .await;
    assert!(hidden(&page, "#two-factor-start").await);
    click(&page, "#logout").await;
    fill(&page, "#login-username", "admin").await;
    fill(&page, "#login-password", PASSWORD).await;
    assert!(hidden(&page, "#login-code").await);
    click(&page, "#login-submit").await;
    wait_for_text(
        &page,
        "#form-error",
        "Enter the 6-digit code from your authenticator app",
    )
    .await;
    assert!(!hidden(&page, "#login-code").await);
    fill(
        &page,
        "#login-code",
        &blocky_server::totp::code(&secret, now).unwrap(),
    )
    .await;
    click(&page, "#login-submit").await;
    wait_for_text(&page, "#user-name", "admin").await;
    chrome.close().await.unwrap();
}
