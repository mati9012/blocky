use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use blocky_core::network::{self, Addresses};
use blocky_core::servers::Error;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::servers::{Operator, User};
use crate::{Failure, Shared, fail};

pub fn routes() -> Router<Shared> {
    Router::new()
        .route("/api/v1/servers/{name}/network", get(addresses).put(change))
        .route("/api/v1/servers/{name}/network/public", get(public))
}

fn refused(error: Error) -> Failure {
    let status = match error {
        Error::NotFound(_) => StatusCode::NOT_FOUND,
        Error::Running(_) | Error::PortTaken(..) | Error::PortBusy(_) => StatusCode::CONFLICT,
        Error::InvalidProperty { .. } => StatusCode::BAD_REQUEST,
        Error::Http(_) => StatusCode::BAD_GATEWAY,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    fail(status, &error.to_string())
}

async fn addresses(
    _: User,
    State(app): State<Shared>,
    Path(name): Path<String>,
) -> Result<Json<Addresses>, Failure> {
    Ok(Json(network::addresses(&app.home, &name).map_err(refused)?))
}

async fn public(
    _: User,
    State(app): State<Shared>,
    Path(name): Path<String>,
) -> Result<Json<Value>, Failure> {
    let address = network::public_address(&app.home, &app.sources, &name)
        .await
        .map_err(refused)?;
    Ok(Json(json!({ "address": address })))
}

#[derive(Deserialize)]
struct Change {
    port: u16,
}

async fn change(
    _: Operator,
    State(app): State<Shared>,
    Path(name): Path<String>,
    Json(change): Json<Change>,
) -> Result<Json<Value>, Failure> {
    network::set_port(&app.home, &name, change.port).map_err(refused)?;
    Ok(Json(
        json!({ "message": format!("Port changed to {}", change.port) }),
    ))
}
