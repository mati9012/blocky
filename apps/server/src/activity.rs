use axum::extract::{Query, State};
use axum::routing::get;
use axum::{Json, Router};
use blocky_core::activity::{self, Entry};
use serde::Deserialize;

use crate::servers::User;
use crate::{Failure, Shared};

pub fn routes() -> Router<Shared> {
    Router::new().route("/api/v1/activity", get(list))
}

#[derive(Deserialize)]
struct Filter {
    server: Option<String>,
    #[serde(default)]
    important: bool,
    limit: Option<u32>,
}

async fn list(
    _: User,
    State(app): State<Shared>,
    Query(filter): Query<Filter>,
) -> Result<Json<Vec<Entry>>, Failure> {
    let limit = filter.limit.unwrap_or(200).clamp(1, 500);
    Ok(Json(activity::list(
        &app.home,
        filter.server.as_deref().filter(|server| !server.is_empty()),
        filter.important,
        limit,
    )?))
}
