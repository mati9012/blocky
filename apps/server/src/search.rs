use axum::extract::{Query, State};
use axum::routing::get;
use axum::{Json, Router};
use blocky_core::search::{self, Hit};
use serde::Deserialize;

use crate::servers::User;
use crate::{Failure, Shared};

pub fn routes() -> Router<Shared> {
    Router::new().route("/api/v1/search", get(find))
}

#[derive(Deserialize)]
struct Text {
    q: String,
}

async fn find(
    _: User,
    State(app): State<Shared>,
    Query(text): Query<Text>,
) -> Result<Json<Vec<Hit>>, Failure> {
    Ok(Json(search::find(&app.home, &text.q)?))
}
