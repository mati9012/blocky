mod common;

use common::{Panel, add_server, create_admin, home};
use serde_json::{Value, json};

async fn call(request: reqwest::RequestBuilder) -> (u16, Value) {
    let response = request.send().await.unwrap();
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}

#[tokio::test]
async fn creates_restores_and_deletes_backups() {
    let home = home("backups-api");
    add_server(&home, "survival");
    let level = home.join("servers/survival/server/level.dat");
    std::fs::write(&level, "before").unwrap();
    let panel = Panel::start(&home);
    let admin = create_admin(&panel).await;
    let url = |path: &str| panel.api(&format!("/servers/survival/backups{path}"));
    assert_eq!(call(admin.get(url(""))).await, (200, json!([])));
    let (status, created) = call(admin.post(url("")).json(&json!({}))).await;
    assert_eq!(status, 200);
    let first = created["name"].as_str().unwrap().to_string();
    assert!(first.ends_with(".zip"), "{first}");
    std::fs::write(&level, "after").unwrap();

    let (status, restored) = call(
        admin
            .post(url(&format!("/{first}/restore")))
            .json(&json!({})),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(std::fs::read_to_string(&level).unwrap(), "before");
    let safety = restored["safety"].as_str().unwrap().to_string();
    let (_, listing) = call(admin.get(url(""))).await;
    let names: Vec<&str> = listing
        .as_array()
        .unwrap()
        .iter()
        .map(|backup| backup["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, [safety.as_str(), first.as_str()]);

    assert_eq!(
        call(admin.delete(url(&format!("/{safety}")))).await,
        (200, json!({"name": safety}))
    );
    assert_eq!(
        call(admin.delete(url("/missing.zip"))).await,
        (
            404,
            json!({"error": "server survival has no backup missing.zip"})
        )
    );
    assert_eq!(
        call(
            admin
                .post(url("/..%2Fmetadata.json/restore"))
                .json(&json!({}))
        )
        .await
        .0,
        404
    );
    assert_eq!(call(reqwest::Client::new().get(url(""))).await.0, 401);
}

#[tokio::test]
async fn backs_up_a_running_server_on_schedule_and_keeps_the_newest() {
    let home = home("backups-schedule");
    add_server(&home, "survival");
    std::fs::write(
        home.join("servers/survival/server/server.properties"),
        "server-port=25761\n",
    )
    .unwrap();
    let folder = home.join("backups/survival");
    std::fs::create_dir_all(&folder).unwrap();
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(2 * 86_400);
    for name in [
        "2020-01-01_00-00-00.zip",
        "2020-01-01_00-00-00-auto.zip",
        "2020-01-02_00-00-00-auto.zip",
        "2020-01-03_00-00-00-auto.zip",
    ] {
        std::fs::File::create(folder.join(name))
            .unwrap()
            .set_modified(old)
            .unwrap();
    }
    let panel = Panel::start(&home);
    let admin = create_admin(&panel).await;
    let schedule = panel.api("/servers/survival/backup-schedule");
    assert_eq!(call(admin.get(&schedule)).await, (200, Value::Null));
    assert_eq!(
        call(
            admin
                .put(&schedule)
                .json(&json!({"every_hours": 5, "keep": 2}))
        )
        .await,
        (
            400,
            json!({"error": "back up every 1, 3, 6, 12 or 24 hours and keep at least 1 backup"})
        )
    );
    let every = json!({"every_hours": 6, "keep": 2});
    assert_eq!(
        call(admin.put(&schedule).json(&every)).await,
        (200, every.clone())
    );
    assert_eq!(call(admin.get(&schedule)).await, (200, every));

    let started = admin
        .post(panel.api("/servers/survival/start"))
        .send()
        .await;
    assert!(started.unwrap().status().is_success());
    let backups = panel.api("/servers/survival/backups");
    let mut listing = Value::Null;
    for _ in 0..150 {
        listing = call(admin.get(&backups)).await.1;
        let pruned = listing.as_array().is_some_and(|list| list.len() == 3);
        let fresh = listing[0]["name"]
            .as_str()
            .is_some_and(|name| !name.starts_with("2020"));
        if pruned && fresh {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    let rows: Vec<(&str, bool)> = listing
        .as_array()
        .unwrap()
        .iter()
        .map(|backup| {
            (
                backup["name"].as_str().unwrap(),
                backup["automatic"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(rows.len(), 3, "{rows:?}");
    assert!(rows[0].0.ends_with("-auto.zip") && rows[0].1, "{rows:?}");
    assert_eq!(
        rows[1..],
        [
            ("2020-01-03_00-00-00-auto.zip", true),
            ("2020-01-01_00-00-00.zip", false)
        ]
    );

    assert_eq!(
        call(admin.put(&schedule).json(&Value::Null)).await,
        (200, Value::Null)
    );
    assert_eq!(call(admin.get(&schedule)).await, (200, Value::Null));
    admin
        .post(panel.api("/servers/survival/stop"))
        .send()
        .await
        .unwrap();
}
