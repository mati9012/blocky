use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use blocky_core::players::{self, Action};
use blocky_core::stats;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::servers::{Operator, User};
use crate::{Failure, Shared, fail};

pub fn routes() -> Router<Shared> {
    Router::new()
        .route("/api/v1/resources", get(resources))
        .route("/api/v1/servers/{name}/stats", get(server_stats))
        .route("/api/v1/servers/{name}/players", get(online))
        .route(
            "/api/v1/servers/{name}/players/{player}/{action}",
            post(act),
        )
}

async fn resources(_: User, State(app): State<Shared>) -> Json<Value> {
    Json(json!(stats::resources(&app.home)))
}

#[derive(Deserialize)]
struct Range {
    hours: Option<i64>,
}

async fn server_stats(
    _: User,
    State(app): State<Shared>,
    Path(name): Path<String>,
    Query(range): Query<Range>,
) -> Result<Json<Value>, Failure> {
    let hours = range.hours.unwrap_or(1).clamp(1, 7 * 24);
    let history = stats::history(&app.home, &name, hours * 3600, 120)?;
    let supervisor = app.supervisor.lock().expect("supervisor lock");
    let live = supervisor.live(&name).map(|live| {
        json!({
            "cpu": live.usage.cpu,
            "memory_mb": live.usage.memory_mb,
            "uptime": live.started.elapsed().as_secs(),
            "players": live.players,
        })
    });
    Ok(Json(json!({ "live": live, "history": history })))
}

async fn online(
    _: User,
    State(app): State<Shared>,
    Path(name): Path<String>,
) -> Result<Json<Value>, Failure> {
    let whitelist = players::whitelist(&app.home, &name)?;
    let supervisor = app.supervisor.lock().expect("supervisor lock");
    let live = supervisor.live(&name);
    Ok(Json(json!({
        "running": live.is_some(),
        "players": live.and_then(|live| live.players.clone()),
        "whitelist": whitelist,
    })))
}

async fn act(
    _: Operator,
    State(app): State<Shared>,
    Path((name, player, action)): Path<(String, String, String)>,
) -> Result<Json<Value>, Failure> {
    let action =
        Action::parse(&action).ok_or_else(|| fail(StatusCode::NOT_FOUND, "Unknown action"))?;
    let command = action
        .command(&player)
        .map_err(|error| fail(StatusCode::BAD_REQUEST, &error.to_string()))?;
    let mut supervisor = app.supervisor.lock().expect("supervisor lock");
    if !supervisor.is_running(&name) {
        return Err(fail(
            StatusCode::CONFLICT,
            &format!("Start {name} to manage players"),
        ));
    }
    supervisor.send(&name, &command);
    for event in supervisor.poll() {
        let _ = app.events.send(event);
    }
    Ok(Json(json!({ "message": format!("Sent: {command}") })))
}
