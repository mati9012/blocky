use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use blocky_core::ServerStatus;
use blocky_core::properties;
use blocky_core::servers::{self, Error};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::servers::User;
use crate::{Failure, Shared, fail};

pub fn routes() -> Router<Shared> {
    Router::new().route("/api/v1/servers/{name}/properties", get(read).put(write))
}

fn invalid(error: Error) -> Failure {
    match error {
        Error::NotFound(_) => fail(StatusCode::NOT_FOUND, &error.to_string()),
        Error::InvalidProperty { .. } => fail(StatusCode::BAD_REQUEST, &error.to_string()),
        error => error.into(),
    }
}

async fn read(
    _: User,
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
    _: User,
    State(app): State<Shared>,
    Path(name): Path<String>,
    Json(body): Json<Changes>,
) -> Result<Json<Value>, Failure> {
    properties::write(&app.home, &name, &body.changes).map_err(invalid)?;
    let running = app
        .supervisor
        .lock()
        .expect("supervisor lock")
        .is_running(&name)
        || servers::list(&app.home)?.iter().any(|server| {
            server.name == name
                && matches!(
                    server.status,
                    ServerStatus::Running | ServerStatus::Starting
                )
        });
    let message = if running {
        format!("Saved. Restart {name} to apply the changes")
    } else {
        "Saved".to_string()
    };
    Ok(Json(json!({ "message": message })))
}
