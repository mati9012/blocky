mod common;

use common::{Panel, add_server, create_admin, home};
use serde_json::{Value, json};

async fn call(request: reqwest::RequestBuilder) -> (u16, Value) {
    let response = request.send().await.unwrap();
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}

#[tokio::test]
async fn lists_switches_uploads_and_deletes_plugins() {
    let home = home("plugins-api");
    add_server(&home, "survival");
    let folder = home.join("servers/survival/server/plugins");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("Essentials.jar"), [1u8; 10]).unwrap();
    let panel = Panel::start(&home);
    let admin = create_admin(&panel).await;
    let url = |path: &str| panel.api(&format!("/servers/survival/plugins{path}"));
    assert_eq!(
        call(admin.get(url(""))).await,
        (
            200,
            json!([{"name": "Essentials.jar", "enabled": true, "size": 10, "icon": null}])
        )
    );
    assert_eq!(
        call(admin.post(url("/Essentials.jar/disable"))).await,
        (200, json!({"message": "Disabled Essentials.jar"}))
    );
    assert!(folder.join("Essentials.jar.disabled").is_file());
    assert_eq!(
        call(admin.post(url("/Essentials.jar/enable"))).await,
        (200, json!({"message": "Enabled Essentials.jar"}))
    );
    assert_eq!(
        call(admin.post(url("?file=LuckPerms.jar")).body(vec![7u8; 5])).await,
        (200, json!({"message": "Added LuckPerms.jar"}))
    );
    assert_eq!(
        std::fs::read(folder.join("LuckPerms.jar")).unwrap(),
        [7u8; 5]
    );
    assert_eq!(
        call(admin.post(url("?file=LuckPerms.jar")).body(vec![8u8; 2])).await,
        (409, json!({"error": "LuckPerms.jar already exists"}))
    );
    assert_eq!(
        call(
            admin
                .post(url("?file=LuckPerms.jar&overwrite=true"))
                .body(vec![8u8; 2])
        )
        .await
        .0,
        200
    );
    assert_eq!(
        call(admin.post(url("?file=evil.sh")).body("echo")).await,
        (400, json!({"error": "evil.sh is not a plugin .jar file"}))
    );
    assert_eq!(
        call(admin.delete(url("/LuckPerms.jar"))).await,
        (200, json!({"message": "Deleted LuckPerms.jar"}))
    );
    assert_eq!(
        call(admin.delete(url("/LuckPerms.jar"))).await,
        (
            404,
            json!({"error": "LuckPerms.jar is not installed on server survival"})
        )
    );
    assert_eq!(call(reqwest::Client::new().get(url(""))).await.0, 401);
}

#[tokio::test]
async fn finds_installs_and_updates_plugins_from_modrinth() {
    let home = home("plugins-modrinth");
    add_server(&home, "survival");
    let panel = Panel::start_with(&home, &common::modrinth_api());
    let admin = create_admin(&panel).await;
    let url = |path: &str| panel.api(&format!("/servers/survival{path}"));
    let (status, found) = call(admin.get(url("/modrinth?query=essentials"))).await;
    assert_eq!(status, 200);
    assert_eq!(found["pages"], 3);
    let projects = &found["projects"];
    assert_eq!(projects[0]["slug"], "essentialsx");
    assert_eq!(projects[0]["compatible"], true);
    assert!(
        projects[0]["icon"]
            .as_str()
            .unwrap()
            .ends_with("/icons/essentials.png")
    );
    assert_eq!(projects[1]["slug"], "oldplugin");
    assert_eq!(projects[1]["compatible"], false);
    assert_eq!(projects[1]["icon"], Value::Null);
    let (status, popular) = call(admin.get(url("/modrinth?page=2"))).await;
    assert_eq!(status, 200);
    assert_eq!(popular["projects"][0]["slug"], "pagetwo");
    assert_eq!(
        call(admin.post(url("/modrinth/oldplugin"))).await,
        (
            409,
            json!({"error": "oldplugin has no version for Paper 1.21.4"})
        )
    );
    assert_eq!(
        call(admin.post(url("/modrinth/essentialsx"))).await,
        (
            200,
            json!({"message": "Installed EssentialsX-2.21.0.jar, Vault.jar"})
        )
    );
    let (_, installed) = call(admin.get(url("/plugins"))).await;
    assert!(
        installed[0]["icon"]
            .as_str()
            .unwrap()
            .ends_with("/icons/essentials.png")
    );
    assert_eq!(installed[1]["name"], "Vault.jar");
    assert_eq!(installed[1]["icon"], Value::Null);
    assert_eq!(
        call(admin.get(url("/modrinth-updates"))).await,
        (200, json!([]))
    );
    rusqlite::Connection::open(home.join("blocky.db"))
        .unwrap()
        .execute(
            "UPDATE downloads SET version = 'ess1' WHERE project = 'P_ESS'",
            [],
        )
        .unwrap();
    assert_eq!(
        call(admin.get(url("/modrinth-updates"))).await,
        (
            200,
            json!([{"file": "EssentialsX-2.21.0.jar", "version": "2.21.0"}])
        )
    );
    assert_eq!(
        call(admin.post(url("/plugins/EssentialsX-2.21.0.jar/update"))).await,
        (
            200,
            json!({"message": "Updated EssentialsX-2.21.0.jar to 2.21.0"})
        )
    );
    assert_eq!(
        std::fs::read_dir(home.join("backups/survival"))
            .unwrap()
            .count(),
        1
    );
    assert_eq!(
        call(admin.get(url("/modrinth-updates"))).await,
        (200, json!([]))
    );
}
