use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use blocky_core::backups::{self, Backup, Schedule};
use blocky_core::servers::Error;
use serde_json::{Value, json};

use crate::servers::{Operator, User};
use crate::{Failure, Shared, fail};

pub fn routes() -> Router<Shared> {
    Router::new()
        .route("/api/v1/servers/{name}/backups", get(list).post(create))
        .route(
            "/api/v1/servers/{name}/backups/{backup}",
            axum::routing::delete(remove),
        )
        .route(
            "/api/v1/servers/{name}/backups/{backup}/restore",
            post(restore),
        )
        .route(
            "/api/v1/servers/{name}/backup-schedule",
            get(schedule).put(set_schedule),
        )
}

fn refused(error: Error) -> Failure {
    let status = match error {
        Error::NotFound(_) | Error::BackupNotFound(..) => StatusCode::NOT_FOUND,
        Error::Running(_) => StatusCode::CONFLICT,
        Error::InvalidSchedule => StatusCode::BAD_REQUEST,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    fail(status, &error.to_string())
}

fn shown(backup: &Backup) -> Value {
    json!({ "name": backup.name, "size": backup.size, "automatic": backup.automatic })
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Result<T, Failure> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| fail(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string()))?
        .map_err(refused)
}

async fn list(
    _: User,
    State(app): State<Shared>,
    Path(name): Path<String>,
) -> Result<Json<Value>, Failure> {
    let list = backups::list(&app.home, &name).map_err(refused)?;
    Ok(Json(Value::Array(list.iter().map(shown).collect())))
}

async fn create(
    _: Operator,
    State(app): State<Shared>,
    Path(name): Path<String>,
) -> Result<Json<Value>, Failure> {
    let home = app.home.clone();
    let backup = blocking(move || backups::create(&home, &name)).await?;
    Ok(Json(shown(&backup)))
}

async fn restore(
    _: Operator,
    State(app): State<Shared>,
    Path((name, backup)): Path<(String, String)>,
) -> Result<Json<Value>, Failure> {
    let home = app.home.clone();
    let safety = blocking(move || backups::restore(&home, &name, &backup)).await?;
    Ok(Json(json!({ "safety": safety.name })))
}

async fn remove(
    _: Operator,
    State(app): State<Shared>,
    Path((name, backup)): Path<(String, String)>,
) -> Result<Json<Value>, Failure> {
    backups::remove(&app.home, &name, &backup).map_err(refused)?;
    Ok(Json(json!({ "name": backup })))
}

async fn schedule(
    _: User,
    State(app): State<Shared>,
    Path(name): Path<String>,
) -> Result<Json<Option<Schedule>>, Failure> {
    Ok(Json(backups::schedule(&app.home, &name).map_err(refused)?))
}

async fn set_schedule(
    _: Operator,
    State(app): State<Shared>,
    Path(name): Path<String>,
    Json(schedule): Json<Option<Schedule>>,
) -> Result<Json<Option<Schedule>>, Failure> {
    backups::set_schedule(&app.home, &name, schedule).map_err(refused)?;
    Ok(Json(schedule))
}
