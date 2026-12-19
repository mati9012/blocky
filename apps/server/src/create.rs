use std::collections::HashMap;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use blocky_core::ServerType;
use blocky_core::servers::{self, Error, GameSettings, NewServer};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::servers::{Admin, User};
use crate::{Failure, Shared, fail};

pub fn routes() -> Router<Shared> {
    Router::new()
        .route("/api/v1/versions", get(versions))
        .route("/api/v1/java", get(java))
}

#[derive(Deserialize)]
struct Kind {
    #[serde(rename = "type")]
    server_type: ServerType,
}

async fn versions(
    _: User,
    State(app): State<Shared>,
    Query(kind): Query<Kind>,
) -> Result<Json<Value>, Failure> {
    let list = servers::versions(&app.sources, kind.server_type)
        .await
        .map_err(|error| {
            fail(
                StatusCode::BAD_GATEWAY,
                &format!("Could not load versions: {error}"),
            )
        })?;
    Ok(Json(json!(list)))
}

#[derive(Deserialize)]
struct Minecraft {
    minecraft: String,
}

async fn java(_: User, State(app): State<Shared>, Query(query): Query<Minecraft>) -> Json<Value> {
    let java = app.supervisor.lock().expect("supervisor lock").java.clone();
    let found = tokio::task::spawn_blocking(move || blocky_core::java::version(&java).ok())
        .await
        .ok()
        .flatten();
    Json(json!({
        "found": found,
        "needed": blocky_core::java::required(&query.minecraft),
    }))
}

#[derive(Deserialize)]
pub struct Form {
    name: String,
    version: String,
    #[serde(rename = "type")]
    server_type: ServerType,
    memory_mb: u32,
    #[serde(default)]
    settings: GameSettings,
    #[serde(default)]
    eula: bool,
}

pub fn pending(app: &Shared) -> HashMap<String, Option<String>> {
    app.pending.lock().expect("pending lock").clone()
}

pub async fn create(
    _: Admin,
    State(app): State<Shared>,
    Json(form): Json<Form>,
) -> Result<Response, Failure> {
    let name = form.name.trim().to_string();
    let bad = |message: &str| Err(fail(StatusCode::BAD_REQUEST, message));
    if !servers::valid_name(&name) {
        return bad(&Error::InvalidName.to_string());
    }
    if form.version.trim().is_empty() {
        return bad("Choose a Minecraft version");
    }
    if !form.eula {
        return bad("Accept the Minecraft EULA to continue");
    }
    if !(512..=65536).contains(&form.memory_mb) {
        return bad("Memory must be between 512 MB and 64 GB");
    }
    let distances = [
        form.settings.view_distance,
        form.settings.simulation_distance,
    ];
    if distances
        .iter()
        .any(|distance| !(3..=32).contains(distance))
    {
        return bad("View and simulation distance must be between 3 and 32");
    }
    let exists = servers::list(&app.home)?
        .iter()
        .any(|server| server.name == name);
    {
        let mut pending = app.pending.lock().expect("pending lock");
        if exists || pending.get(&name).is_some_and(Option::is_none) {
            return Err(fail(
                StatusCode::CONFLICT,
                &Error::AlreadyExists(name).to_string(),
            ));
        }
        pending.insert(name.clone(), None);
    }
    let new = NewServer {
        name: name.clone(),
        version: form.version.trim().to_string(),
        server_type: form.server_type,
        memory_mb: form.memory_mb,
        settings: form.settings,
        java: app.supervisor.lock().expect("supervisor lock").java.clone(),
    };
    let task = app.clone();
    tokio::spawn(async move {
        let result = servers::create(&task.home, &task.sources, new).await;
        let mut pending = task.pending.lock().expect("pending lock");
        match result {
            Ok(_) => pending.remove(&name),
            Err(error) => pending.insert(name, Some(error.to_string())),
        };
    });
    Ok((StatusCode::ACCEPTED, Json(json!({ "status": "creating" }))).into_response())
}
