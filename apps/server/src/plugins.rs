use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use blocky_core::plugins;
use blocky_core::servers::Error;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::auth::{hex, random_bytes};
use crate::files::{UPLOAD_LIMIT, receive};
use crate::servers::{Operator, User};
use crate::{Failure, Shared, fail};

pub fn routes() -> Router<Shared> {
    Router::new()
        .route(
            "/api/v1/servers/{name}/plugins",
            get(list)
                .post(upload)
                .layer(DefaultBodyLimit::max(UPLOAD_LIMIT)),
        )
        .route(
            "/api/v1/servers/{name}/plugins/{plugin}",
            axum::routing::delete(remove),
        )
        .route(
            "/api/v1/servers/{name}/plugins/{plugin}/{action}",
            post(switch),
        )
}

fn refused(error: Error) -> Failure {
    let status = match error {
        Error::NotFound(_) | Error::PluginNotFound(..) => StatusCode::NOT_FOUND,
        Error::FileExists(_) => StatusCode::CONFLICT,
        Error::NotAPlugin(_) | Error::NoPlugins(_) => StatusCode::BAD_REQUEST,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    fail(status, &error.to_string())
}

fn done(app: &Shared, name: &str, text: String) -> Json<Value> {
    Json(json!({ "message": plugins::applied(&app.home, name, text) }))
}

async fn list(
    _: User,
    State(app): State<Shared>,
    Path(name): Path<String>,
) -> Result<Json<Value>, Failure> {
    let list = plugins::list(&app.home, &name).map_err(refused)?;
    Ok(Json(Value::Array(
        list.into_iter()
            .map(|plugin| json!({ "name": plugin.name, "enabled": plugin.enabled, "size": plugin.size }))
            .collect(),
    )))
}

async fn switch(
    _: Operator,
    State(app): State<Shared>,
    Path((name, plugin, action)): Path<(String, String, String)>,
) -> Result<Json<Value>, Failure> {
    let (enabled, verb) = match action.as_str() {
        "enable" => (true, "Enabled"),
        "disable" => (false, "Disabled"),
        _ => return Err(fail(StatusCode::NOT_FOUND, "Unknown action")),
    };
    plugins::set_enabled(&app.home, &name, &plugin, enabled).map_err(refused)?;
    Ok(done(&app, &name, format!("{verb} {plugin}")))
}

async fn remove(
    _: Operator,
    State(app): State<Shared>,
    Path((name, plugin)): Path<(String, String)>,
) -> Result<Json<Value>, Failure> {
    plugins::remove(&app.home, &name, &plugin).map_err(refused)?;
    Ok(done(&app, &name, format!("Deleted {plugin}")))
}

#[derive(Deserialize)]
struct Upload {
    file: String,
    #[serde(default)]
    overwrite: bool,
}

async fn upload(
    _: Operator,
    State(app): State<Shared>,
    Path(name): Path<String>,
    Query(upload): Query<Upload>,
    body: Body,
) -> Result<Json<Value>, Failure> {
    if upload.file.contains(['/', '\\']) || !upload.file.ends_with(".jar") {
        return Err(refused(Error::NotAPlugin(upload.file)));
    }
    let staging = app.home.join("uploads").join(hex(&random_bytes::<8>()));
    let local = staging.join(&upload.file);
    let result = receive(&staging, &local, body)
        .await
        .and_then(|()| plugins::add(&app.home, &name, &local, upload.overwrite).map_err(refused));
    let _ = tokio::fs::remove_dir_all(&staging).await;
    Ok(done(&app, &name, format!("Added {}", result?)))
}
