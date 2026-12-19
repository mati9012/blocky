use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::auth::{self, Account, Role};
use crate::servers::{Admin, User};
use crate::{Failure, Shared, check_password, check_username, fail, session_token};

pub fn routes() -> Router<Shared> {
    Router::new()
        .route("/api/v1/users", get(list).post(add))
        .route("/api/v1/users/{id}", put(change).delete(remove))
        .route("/api/v1/account/password", put(own_password))
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, blocky_core::servers::Error> + Send + 'static,
) -> Result<T, Failure> {
    Ok(tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| fail(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string()))??)
}

fn last_admin(app: &Shared, target: &Account) -> Result<(), Failure> {
    if target.role == Role::Admin && auth::admins(&app.home)? <= 1 {
        return Err(fail(StatusCode::CONFLICT, "Keep at least one admin"));
    }
    Ok(())
}

fn existing(app: &Shared, id: i64) -> Result<Account, Failure> {
    auth::user(&app.home, id)?.ok_or_else(|| fail(StatusCode::NOT_FOUND, "User not found"))
}

async fn list(_: Admin, State(app): State<Shared>) -> Result<Json<Vec<Account>>, Failure> {
    Ok(Json(auth::users(&app.home)?))
}

#[derive(Deserialize)]
struct NewUser {
    username: String,
    password: String,
    role: Role,
}

async fn add(
    _: Admin,
    State(app): State<Shared>,
    Json(form): Json<NewUser>,
) -> Result<Json<Value>, Failure> {
    let username = form.username.trim().to_string();
    check_username(&username)?;
    check_password(&form.password)?;
    if auth::taken(&app.home, &username)? {
        return Err(fail(
            StatusCode::CONFLICT,
            &format!("Username {username} is taken"),
        ));
    }
    let home = app.home.clone();
    let name = username.clone();
    blocking(move || auth::create_user(&home, &name, &form.password, form.role)).await?;
    Ok(Json(json!({ "message": format!("Added {username}") })))
}

#[derive(Deserialize)]
struct Change {
    role: Option<Role>,
    password: Option<String>,
}

async fn change(
    Admin(me): Admin,
    State(app): State<Shared>,
    Path(id): Path<i64>,
    headers: HeaderMap,
    Json(form): Json<Change>,
) -> Result<Json<Value>, Failure> {
    let target = existing(&app, id)?;
    if let Some(role) = form.role {
        if role != Role::Admin {
            last_admin(&app, &target)?;
        }
        auth::set_role(&app.home, id, role)?;
    }
    if let Some(password) = form.password {
        check_password(&password)?;
        let keep = (me.id == id).then(|| session_token(&headers)).flatten();
        let home = app.home.clone();
        blocking(move || auth::set_password(&home, id, &password, keep.as_deref())).await?;
    }
    Ok(Json(json!({ "message": format!("Saved {}", target.name) })))
}

async fn remove(
    _: Admin,
    State(app): State<Shared>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, Failure> {
    let target = existing(&app, id)?;
    last_admin(&app, &target)?;
    auth::remove_user(&app.home, id)?;
    Ok(Json(
        json!({ "message": format!("Deleted {}", target.name) }),
    ))
}

#[derive(Deserialize)]
struct Password {
    current: String,
    password: String,
}

async fn own_password(
    User(me): User,
    State(app): State<Shared>,
    headers: HeaderMap,
    Json(form): Json<Password>,
) -> Result<Json<Value>, Failure> {
    check_password(&form.password)?;
    let home = app.home.clone();
    let name = me.name.clone();
    let current = form.current;
    if blocking(move || auth::verify(&home, &name, &current))
        .await?
        .is_none()
    {
        return Err(fail(StatusCode::FORBIDDEN, "Current password is wrong"));
    }
    let home = app.home.clone();
    let keep = session_token(&headers);
    blocking(move || auth::set_password(&home, me.id, &form.password, keep.as_deref())).await?;
    Ok(Json(json!({ "message": "Password changed" })))
}
