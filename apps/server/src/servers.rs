use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use std::net::SocketAddr;
use std::time::Duration;

use axum::extract::{ConnectInfo, FromRequestParts, Path, State};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use blocky_core::servers::{self, Error};
use blocky_core::supervisor::{Event, Supervisor};
use blocky_core::{MinecraftServer, ServerStatus};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::auth::{Account, Role};
use crate::{Failure, Shared, current_user, fail, same_site, session_token};

const KEEP_ALIVE: Duration = Duration::from_secs(30);

pub struct User(pub Account);
pub struct Operator;
pub struct Admin(pub Account);

fn signed_in(parts: &Parts, app: &Shared, least: Role) -> Result<Account, Failure> {
    let Some(account) = current_user(app, &parts.headers)? else {
        return Err(fail(StatusCode::UNAUTHORIZED, "Sign in first"));
    };
    if account.role < least {
        return Err(fail(StatusCode::FORBIDDEN, "Your role does not allow this"));
    }
    Ok(account)
}

impl FromRequestParts<Shared> for User {
    type Rejection = Failure;

    async fn from_request_parts(parts: &mut Parts, app: &Shared) -> Result<Self, Failure> {
        signed_in(parts, app, Role::Viewer).map(User)
    }
}

impl FromRequestParts<Shared> for Operator {
    type Rejection = Failure;

    async fn from_request_parts(parts: &mut Parts, app: &Shared) -> Result<Self, Failure> {
        signed_in(parts, app, Role::Operator).map(|_| Operator)
    }
}

impl FromRequestParts<Shared> for Admin {
    type Rejection = Failure;

    async fn from_request_parts(parts: &mut Parts, app: &Shared) -> Result<Self, Failure> {
        signed_in(parts, app, Role::Admin).map(Admin)
    }
}

pub fn routes() -> Router<Shared> {
    Router::new()
        .route("/api/v1/servers", get(list).post(crate::create::create))
        .route("/api/v1/servers/{name}", get(one).delete(remove))
        .route("/api/v1/servers/{name}/{action}", post(act))
        .route("/ws/servers/{name}", get(console))
}

fn view(server: &MinecraftServer, supervisor: &Supervisor) -> Value {
    json!({
        "name": server.name,
        "version": server.version,
        "type": server.server_type,
        "status": supervisor.status(&server.name).unwrap_or(server.status),
        "memory_mb": server.memory_mb,
        "port": server.port,
    })
}

fn find(app: &Shared, name: &str) -> Result<MinecraftServer, Failure> {
    servers::list(&app.home)?
        .into_iter()
        .find(|server| server.name == name)
        .ok_or_else(|| fail(StatusCode::NOT_FOUND, &format!("server {name} not found")))
}

async fn list(_: User, State(app): State<Shared>) -> Result<Json<Value>, Failure> {
    let servers = servers::list(&app.home)?;
    let mut pending: Vec<_> = crate::create::pending(&app).into_iter().collect();
    pending.sort();
    let supervisor = app.supervisor.lock().expect("supervisor lock");
    let mut views: Vec<Value> = servers
        .iter()
        .map(|server| view(server, &supervisor))
        .collect();
    views.extend(pending.into_iter().map(|(name, error)| {
        json!({
            "name": name,
            "status": if error.is_some() { "error" } else { "creating" },
            "error": error,
        })
    }));
    Ok(Json(Value::Array(views)))
}

async fn one(
    _: User,
    State(app): State<Shared>,
    Path(name): Path<String>,
) -> Result<Json<Value>, Failure> {
    let server = find(&app, &name)?;
    let supervisor = app.supervisor.lock().expect("supervisor lock");
    Ok(Json(view(&server, &supervisor)))
}

async fn remove(
    _: Admin,
    State(app): State<Shared>,
    Path(name): Path<String>,
) -> Result<Json<Value>, Failure> {
    let home = app.home.clone();
    let deleted = name.clone();
    tokio::task::spawn_blocking(move || servers::remove(&home, &deleted))
        .await
        .map_err(|error| fail(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string()))?
        .map_err(|error| {
            let status = match error {
                Error::NotFound(_) => StatusCode::NOT_FOUND,
                Error::Running(_) | Error::Busy(..) => StatusCode::CONFLICT,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            };
            fail(status, &error.to_string())
        })?;
    Ok(Json(json!({ "message": format!("Deleted server {name}") })))
}

async fn act(
    _: Operator,
    State(app): State<Shared>,
    Path((name, action)): Path<(String, String)>,
) -> Result<Json<Value>, Failure> {
    find(&app, &name)?;
    let mut supervisor = app.supervisor.lock().expect("supervisor lock");
    let result = match action.as_str() {
        "start" => supervisor.start(&name),
        "stop" => supervisor.stop(&name),
        "restart" => supervisor.restart(&name),
        "kill" => supervisor.kill(&name),
        _ => return Err(fail(StatusCode::NOT_FOUND, "Unknown action")),
    };
    match result {
        Err(error @ Error::Busy(..)) => return Err(fail(StatusCode::CONFLICT, &error.to_string())),
        Err(error @ (Error::JavaNotFound(_) | Error::JavaTooOld { .. })) => {
            return Err(fail(StatusCode::UNPROCESSABLE_ENTITY, &error.to_string()));
        }
        other => other?,
    }
    for event in supervisor.poll() {
        let _ = app.events.send(event);
    }
    Ok(Json(view(&find(&app, &name)?, &supervisor)))
}

#[derive(Deserialize)]
struct Input {
    command: String,
}

async fn console(
    _: User,
    State(app): State<Shared>,
    Path(name): Path<String>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: axum::http::HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Result<Response, Failure> {
    if !same_site(&app, peer, &headers) {
        return Err(fail(StatusCode::FORBIDDEN, "Cross-site request refused"));
    }
    let server = find(&app, &name)?;
    let token = session_token(&headers).unwrap_or_default();
    Ok(upgrade
        .on_upgrade(move |socket| stream(socket, app, server, token))
        .into_response())
}

fn message(event: &Event, name: &str) -> Option<Message> {
    let body = match event {
        Event::Log(server, line) if server == name => json!({ "log": line }),
        Event::Status(server, status) if server == name => json!({ "status": status }),
        _ => return None,
    };
    Some(Message::Text(body.to_string().into()))
}

fn still_signed_in(app: &Shared, token: &str) -> Option<Role> {
    crate::auth::session_user(&app.home, token)
        .ok()
        .flatten()
        .map(|account| account.role)
}

async fn stream(mut socket: WebSocket, app: Shared, server: MinecraftServer, token: String) {
    let name = server.name.clone();
    let (mut events, history) = {
        let supervisor = app.supervisor.lock().expect("supervisor lock");
        let status: ServerStatus = supervisor.status(&name).unwrap_or(server.status);
        let mut history = vec![Event::Status(name.clone(), status)];
        history.extend(
            supervisor
                .log(&name)
                .map(|line| Event::Log(name.clone(), line.clone())),
        );
        (app.events.subscribe(), history)
    };
    for event in &history {
        if let Some(message) = message(event, &name)
            && socket.send(message).await.is_err()
        {
            return;
        }
    }
    let mut keep_alive =
        tokio::time::interval_at(tokio::time::Instant::now() + KEEP_ALIVE, KEEP_ALIVE);
    loop {
        tokio::select! {
            _ = keep_alive.tick() => {
                if still_signed_in(&app, &token).is_none() {
                    return;
                }
                if socket.send(Message::Ping(Default::default())).await.is_err() {
                    return;
                }
            }
            event = events.recv() => match event {
                Ok(event) => {
                    if let Some(message) = message(&event, &name)
                        && socket.send(message).await.is_err()
                    {
                        return;
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                Err(_) => return,
            },
            incoming = socket.recv() => match incoming {
                Some(Ok(Message::Text(text))) => {
                    let Some(role) = still_signed_in(&app, &token) else {
                        return;
                    };
                    if let Ok(input) = serde_json::from_str::<Input>(&text) {
                        let command = input.command.trim();
                        if role >= Role::Operator && !command.is_empty() {
                            app.supervisor.lock().expect("supervisor lock").send(&name, command);
                        }
                    }
                }
                Some(Ok(_)) => {}
                _ => return,
            },
        }
    }
}
