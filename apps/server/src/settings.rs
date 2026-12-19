use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::http::header::CONTENT_TYPE;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use blocky_core::ServerStatus;
use blocky_core::servers::{self, Error};
use blocky_core::{logs, properties};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::servers::{Operator, User};
use crate::{Failure, Shared, fail};

pub fn routes() -> Router<Shared> {
    Router::new()
        .route("/api/v1/servers/{name}/properties", get(read).put(write))
        .route("/api/v1/servers/{name}/logs", get(log_files))
        .route("/api/v1/servers/{name}/logs/{file}", get(log_file))
}

async fn log_files(
    _: User,
    State(app): State<Shared>,
    Path(name): Path<String>,
) -> Result<Json<Value>, Failure> {
    Ok(Json(json!(logs::list(&app.home, &name).map_err(invalid)?)))
}

async fn log_file(
    _: User,
    State(app): State<Shared>,
    Path((name, file)): Path<(String, String)>,
) -> Result<Response, Failure> {
    let text = logs::read(&app.home, &name, &file).map_err(invalid)?;
    Ok(([(CONTENT_TYPE, "text/plain; charset=utf-8")], text).into_response())
}

fn invalid(error: Error) -> Failure {
    match error {
        Error::NotFound(_) | Error::LogNotFound(..) => {
            fail(StatusCode::NOT_FOUND, &error.to_string())
        }
        Error::InvalidProperty { .. } => fail(StatusCode::BAD_REQUEST, &error.to_string()),
        error => error.into(),
    }
}

async fn read(
    _: Operator,
    State(app): State<Shared>,
    Path(name): Path<String>,
) -> Result<Json<Value>, Failure> {
    Ok(Json(json!(
        properties::read(&app.home, &name).map_err(invalid)?
    )))
}

#[derive(Deserialize)]
struct Changes {
    changes: Vec<(String, String)>,
}

async fn write(
    _: Operator,
    State(app): State<Shared>,
    Path(name): Path<String>,
    Json(body): Json<Changes>,
) -> Result<Json<Value>, Failure> {
    properties::write(&app.home, &name, &body.changes).map_err(invalid)?;
    let message = saved(&app, &name)?;
    Ok(Json(json!({ "message": message })))
}

pub fn saved(app: &Shared, name: &str) -> Result<String, Failure> {
    let running = app
        .supervisor
        .lock()
        .expect("supervisor lock")
        .is_running(name)
        || servers::list(&app.home)?.iter().any(|server| {
            server.name == name
                && matches!(
                    server.status,
                    ServerStatus::Running | ServerStatus::Starting
                )
        });
    Ok(if running {
        format!("Saved. Restart {name} to apply the changes")
    } else {
        "Saved".to_string()
    })
}
