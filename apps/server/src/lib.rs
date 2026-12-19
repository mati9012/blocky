mod activity;
mod auth;
mod backups;
mod create;
mod files;
mod network;
mod plugins;
mod search;
mod servers;
mod settings;
mod stats;
pub mod totp;
mod users;

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::{ConnectInfo, Request, State};
use axum::http::header::{
    CACHE_CONTROL, CONTENT_TYPE, COOKIE, HOST, ORIGIN, REFERRER_POLICY, SET_COOKIE,
    X_CONTENT_TYPE_OPTIONS, X_FRAME_OPTIONS,
};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use axum_server::tls_rustls::RustlsConfig;
use blocky_core::servers::{Error, Sources};
use blocky_core::supervisor::{Event, Supervisor};
use serde::Deserialize;
use serde_json::json;
use tokio::sync::broadcast;

const POLL: Duration = Duration::from_millis(100);
const SHUTDOWN_PATIENCE: Duration = Duration::from_secs(30);

struct App {
    home: PathBuf,
    supervisor: Mutex<Supervisor>,
    events: broadcast::Sender<Event>,
    sources: Sources,
    pending: Mutex<HashMap<String, Option<String>>>,
    setup_code: Mutex<Option<String>>,
    limiter: auth::Limiter,
    secure: bool,
    behind_proxy: bool,
    pending_totp: Mutex<HashMap<i64, String>>,
    used_totp: Mutex<HashMap<i64, u64>>,
}

pub struct Tls {
    pub cert: PathBuf,
    pub key: PathBuf,
}

type Shared = Arc<App>;

struct Failure(StatusCode, String);

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Failure(StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
    }
}

fn fail(status: StatusCode, message: &str) -> Failure {
    Failure(status, message.to_string())
}

pub async fn serve(
    home: PathBuf,
    java: PathBuf,
    sources: Sources,
    host: &str,
    port: u16,
    tls: Option<Tls>,
    behind_proxy: bool,
) -> Result<(), Error> {
    let code = (!auth::has_users(&home)?).then(auth::setup_code);
    let rustls = match &tls {
        Some(tls) => Some(
            RustlsConfig::from_pem_file(&tls.cert, &tls.key)
                .await
                .map_err(|error| {
                    Error::Io(std::io::Error::other(format!(
                        "cannot load the HTTPS certificate {} with key {}: {error}",
                        tls.cert.display(),
                        tls.key.display()
                    )))
                })?,
        ),
        None => None,
    };
    let listener = tokio::net::TcpListener::bind((host, port)).await?;
    let scheme = if rustls.is_some() { "https" } else { "http" };
    println!(
        "Blocky server listening on {scheme}://{}",
        listener.local_addr()?
    );
    match &code {
        Some(code) => {
            println!("Setup code: {code}");
            println!("Open the panel in a browser and enter the code to create the administrator");
        }
        None => println!("Sign in with your administrator account"),
    }
    let app = Arc::new(App {
        supervisor: Mutex::new(Supervisor::new(&home, java)),
        events: broadcast::channel(1024).0,
        sources,
        pending: Mutex::new(HashMap::new()),
        home,
        setup_code: Mutex::new(code),
        limiter: auth::Limiter::default(),
        secure: rustls.is_some(),
        behind_proxy,
        pending_totp: Mutex::new(HashMap::new()),
        used_totp: Mutex::new(HashMap::new()),
    });
    let polling = tokio::spawn(poll(app.clone()));
    let service = router(app.clone()).into_make_service_with_connect_info::<SocketAddr>();
    match rustls {
        None => {
            axum::serve(listener, service)
                .with_graceful_shutdown(shutdown_signal())
                .await?
        }
        Some(rustls) => {
            let handle = axum_server::Handle::new();
            let stopping = handle.clone();
            tokio::spawn(async move {
                shutdown_signal().await;
                stopping.graceful_shutdown(None);
            });
            axum_server::from_tcp_rustls(listener.into_std()?, rustls)?
                .handle(handle)
                .serve(service)
                .await?
        }
    }
    polling.abort();
    println!("Stopping running servers");
    tokio::task::spawn_blocking(move || {
        app.supervisor
            .lock()
            .expect("supervisor lock")
            .shut_down(SHUTDOWN_PATIENCE)
    })
    .await
    .map_err(|error| Error::Io(std::io::Error::other(error.to_string())))?;
    Ok(())
}

async fn poll(app: Shared) {
    loop {
        tokio::time::sleep(POLL).await;
        let events = app.supervisor.lock().expect("supervisor lock").poll();
        for event in events {
            let _ = app.events.send(event);
        }
    }
}

async fn shutdown_signal() {
    #[cfg(unix)]
    {
        let mut terminate =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                .expect("terminate signal handler");
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = terminate.recv() => {}
        }
    }
    #[cfg(not(unix))]
    let _ = tokio::signal::ctrl_c().await;
}

fn router(app: Shared) -> Router {
    Router::new()
        .route(
            "/",
            get(|| {
                page(
                    "text/html; charset=utf-8",
                    include_str!("../web/index.html"),
                )
            }),
        )
        .route(
            "/app.js",
            get(|| {
                page(
                    "text/javascript; charset=utf-8",
                    include_str!("../web/app.js"),
                )
            }),
        )
        .route(
            "/app.css",
            get(|| page("text/css; charset=utf-8", include_str!("../web/app.css"))),
        )
        .route("/fonts/{weight}", get(font))
        .route("/images/{name}", get(image))
        .route("/api/v1/status", get(status))
        .route("/api/v1/setup", post(setup))
        .route("/api/v1/login", post(login))
        .route("/api/v1/logout", post(logout))
        .merge(servers::routes())
        .merge(create::routes())
        .merge(settings::routes())
        .merge(files::routes())
        .merge(backups::routes())
        .merge(stats::routes())
        .merge(plugins::routes())
        .merge(network::routes())
        .merge(activity::routes())
        .merge(search::routes())
        .merge(users::routes())
        .layer(middleware::from_fn_with_state(app.clone(), same_origin))
        .with_state(app)
}

async fn page(kind: &'static str, body: &'static str) -> impl IntoResponse {
    ([(CONTENT_TYPE, kind), (CACHE_CONTROL, "no-cache")], body)
}

async fn font(axum::extract::Path(weight): axum::extract::Path<String>) -> Response {
    let bytes: &'static [u8] = match weight.as_str() {
        "regular.ttf" => include_bytes!("../../desktop/assets/fonts/Manrope-Regular.ttf"),
        "semibold.ttf" => include_bytes!("../../desktop/assets/fonts/Manrope-SemiBold.ttf"),
        "bold.ttf" => include_bytes!("../../desktop/assets/fonts/Manrope-Bold.ttf"),
        "extrabold.ttf" => include_bytes!("../../desktop/assets/fonts/Manrope-ExtraBold.ttf"),
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    ([(CONTENT_TYPE, "font/ttf")], bytes).into_response()
}

async fn image(axum::extract::Path(name): axum::extract::Path<String>) -> Response {
    let bytes: &'static [u8] = match name.as_str() {
        "hero.jpg" => include_bytes!("../../desktop/assets/images/hero.jpg"),
        "survival.jpg" => include_bytes!("../../desktop/assets/images/survival.jpg"),
        "modded.jpg" => include_bytes!("../../desktop/assets/images/modded.jpg"),
        "creative.jpg" => include_bytes!("../../desktop/assets/images/creative.jpg"),
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    ([(CONTENT_TYPE, "image/jpeg")], bytes).into_response()
}

fn forwarded<'a>(
    app: &App,
    peer: SocketAddr,
    headers: &'a HeaderMap,
    name: &str,
) -> Option<&'a str> {
    if !app.behind_proxy || !peer.ip().is_loopback() {
        return None;
    }
    headers.get(name)?.to_str().ok()
}

fn client_ip(app: &App, peer: SocketAddr, headers: &HeaderMap) -> IpAddr {
    forwarded(app, peer, headers, "x-forwarded-for")
        .and_then(|list| list.rsplit(',').next())
        .and_then(|ip| ip.trim().parse().ok())
        .unwrap_or(peer.ip())
}

fn https(app: &App, peer: SocketAddr, headers: &HeaderMap) -> bool {
    app.secure || forwarded(app, peer, headers, "x-forwarded-proto") == Some("https")
}

fn same_site(app: &App, peer: SocketAddr, headers: &HeaderMap) -> bool {
    let host = forwarded(app, peer, headers, "x-forwarded-host")
        .or_else(|| headers.get(HOST).and_then(|value| value.to_str().ok()));
    headers
        .get(ORIGIN)
        .and_then(|value| value.to_str().ok())
        .is_none_or(|origin| origin.split_once("://").map(|(_, rest)| rest) == host)
}

async fn same_origin(
    State(app): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    request: Request,
    next: Next,
) -> Response {
    let mut response =
        if request.method() != Method::GET && !same_site(&app, peer, request.headers()) {
            fail(StatusCode::FORBIDDEN, "Cross-site request refused").into_response()
        } else {
            next.run(request).await
        };
    let headers = response.headers_mut();
    headers.insert(X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    headers.insert(REFERRER_POLICY, HeaderValue::from_static("same-origin"));
    response
}

fn check_username(username: &str) -> Result<(), Failure> {
    if username.is_empty() || username.len() > 32 {
        return Err(fail(
            StatusCode::BAD_REQUEST,
            "Username must have 1 to 32 characters",
        ));
    }
    Ok(())
}

fn check_password(password: &str) -> Result<(), Failure> {
    if password.chars().count() < 8 {
        return Err(fail(
            StatusCode::BAD_REQUEST,
            "Password must have at least 8 characters",
        ));
    }
    Ok(())
}

fn session_token(headers: &HeaderMap) -> Option<String> {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, _)| *name == auth::COOKIE)
        .map(|(_, token)| token.to_string())
}

fn current_user(app: &App, headers: &HeaderMap) -> Result<Option<auth::Account>, Error> {
    match session_token(headers) {
        Some(token) => auth::session_user(&app.home, &token),
        None => Ok(None),
    }
}

fn cookie(secure: bool, value: &str, max_age: i64) -> String {
    let secure = if secure { "; Secure" } else { "" };
    format!(
        "{}={value}; HttpOnly; SameSite=Strict; Path=/; Max-Age={max_age}{secure}",
        auth::COOKIE
    )
}

fn signed_in(secure: bool, token: &str, username: &str) -> Response {
    let cookie = cookie(secure, token, auth::SESSION_DAYS * 86400);
    ([(SET_COOKIE, cookie)], Json(json!({ "user": username }))).into_response()
}

async fn status(State(app): State<Shared>, headers: HeaderMap) -> Result<Response, Failure> {
    let setup = app.setup_code.lock().expect("setup lock").is_some();
    let user = current_user(&app, &headers)?;
    Ok(Json(json!({
        "setup": setup,
        "user": user.as_ref().map(|account| &account.name),
        "role": user.as_ref().map(|account| account.role),
        "two_factor": user.as_ref().is_some_and(|account| account.two_factor),
    }))
    .into_response())
}

#[derive(Deserialize)]
struct Setup {
    code: String,
    username: String,
    password: String,
}

async fn setup(
    State(app): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(form): Json<Setup>,
) -> Result<Response, Failure> {
    if !app.limiter.allow(client_ip(&app, peer, &headers)) {
        return Err(fail(
            StatusCode::TOO_MANY_REQUESTS,
            "Too many attempts, try again in a minute",
        ));
    }
    let username = form.username.trim();
    check_username(username)?;
    check_password(&form.password)?;
    let user = {
        let mut code = app.setup_code.lock().expect("setup lock");
        let Some(expected) = code.as_deref() else {
            return Err(fail(
                StatusCode::CONFLICT,
                "The administrator already exists",
            ));
        };
        if !auth::same_code(&form.code, expected) {
            return Err(fail(StatusCode::FORBIDDEN, "Wrong setup code"));
        }
        let user = auth::create_user(&app.home, username, &form.password, auth::Role::Admin)?;
        *code = None;
        user
    };
    let token = auth::start_session(&app.home, user)?;
    Ok(signed_in(https(&app, peer, &headers), &token, username))
}

#[derive(Deserialize)]
struct Login {
    username: String,
    password: String,
    #[serde(default)]
    code: String,
}

async fn login(
    State(app): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(form): Json<Login>,
) -> Result<Response, Failure> {
    if !app.limiter.allow(client_ip(&app, peer, &headers)) {
        return Err(fail(
            StatusCode::TOO_MANY_REQUESTS,
            "Too many attempts, try again in a minute",
        ));
    }
    let username = form.username.trim();
    let home = app.home.clone();
    let (name, password) = (username.to_string(), form.password);
    let user = tokio::task::spawn_blocking(move || auth::verify(&home, &name, &password))
        .await
        .map_err(|error| fail(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string()))??;
    let Some(user) = user else {
        return Err(fail(StatusCode::UNAUTHORIZED, "Wrong username or password"));
    };
    if let Some(secret) = auth::totp_secret(&app.home, user)? {
        if form.code.trim().is_empty() {
            let asked = json!({ "error": "Enter the 6-digit code from your authenticator app", "two_factor": true });
            return Ok((StatusCode::UNAUTHORIZED, Json(asked)).into_response());
        }
        let mut used = app.used_totp.lock().expect("totp lock");
        let fresh = totp::matched_step(&secret, &form.code)
            .filter(|step| used.get(&user).is_none_or(|last| step > last));
        let Some(step) = fresh else {
            return Err(fail(StatusCode::UNAUTHORIZED, "Wrong code"));
        };
        used.insert(user, step);
    }
    let token = auth::start_session(&app.home, user)?;
    Ok(signed_in(https(&app, peer, &headers), &token, username))
}

async fn logout(
    State(app): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Result<Response, Failure> {
    if let Some(token) = session_token(&headers) {
        auth::end_session(&app.home, &token)?;
    }
    let cookie = cookie(https(&app, peer, &headers), "", 0);
    Ok(([(SET_COOKIE, cookie)], Json(json!({ "user": null }))).into_response())
}
