mod auth;
mod create;
mod files;
mod servers;
mod settings;

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::{ConnectInfo, Request, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE, COOKIE, HOST, ORIGIN, SET_COOKIE};
use axum::http::{HeaderMap, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use blocky_core::servers::{Error, MOJANG_API, PAPER_API, Sources};
use blocky_core::supervisor::{Event, Supervisor};
use clap::Parser;
use serde::Deserialize;
use serde_json::json;
use tokio::sync::broadcast;

#[derive(Parser)]
#[command(name = "blocky-server", version, about = "Blocky web panel")]
struct Args {
    #[arg(long, help = "Data directory [default: ~/.blocky]")]
    home: Option<PathBuf>,
    #[arg(long, default_value = "0.0.0.0")]
    host: String,
    #[arg(long, default_value_t = 8080)]
    port: u16,
    #[arg(
        long,
        help = "Java executable [default: $JAVA_HOME/bin/java, then java]"
    )]
    java: Option<PathBuf>,
    #[arg(long, default_value = PAPER_API)]
    paper_api: String,
    #[arg(long, default_value = MOJANG_API)]
    mojang_api: String,
}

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

#[tokio::main]
async fn main() -> std::process::ExitCode {
    let args = Args::parse();
    let Some(home) = args
        .home
        .or_else(|| std::env::home_dir().map(|dir| dir.join(".blocky")))
    else {
        eprintln!("error: cannot find the home directory, pass --home");
        return std::process::ExitCode::FAILURE;
    };
    let java = blocky_core::java::find(args.java);
    let sources = Sources {
        paper: args.paper_api,
        mojang: args.mojang_api,
    };
    match serve(home, java, sources, &args.host, args.port).await {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

async fn serve(
    home: PathBuf,
    java: PathBuf,
    sources: Sources,
    host: &str,
    port: u16,
) -> Result<(), Error> {
    let code = (!auth::has_users(&home)?).then(auth::setup_code);
    let listener = tokio::net::TcpListener::bind((host, port)).await?;
    println!(
        "Blocky server listening on http://{}",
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
    });
    let polling = tokio::spawn(poll(app.clone()));
    axum::serve(
        listener,
        router(app.clone()).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await?;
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
        .route("/api/v1/status", get(status))
        .route("/api/v1/setup", post(setup))
        .route("/api/v1/login", post(login))
        .route("/api/v1/logout", post(logout))
        .merge(servers::routes())
        .merge(create::routes())
        .merge(settings::routes())
        .merge(files::routes())
        .layer(middleware::from_fn(same_origin))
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

async fn same_origin(request: Request, next: Next) -> Response {
    let headers = request.headers();
    let host = headers.get(HOST).and_then(|value| value.to_str().ok());
    let cross_site = request.method() != Method::GET
        && headers
            .get(ORIGIN)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|origin| origin.split_once("://").map(|(_, rest)| rest) != host);
    if cross_site {
        return fail(StatusCode::FORBIDDEN, "Cross-site request refused").into_response();
    }
    next.run(request).await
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

fn current_user(app: &App, headers: &HeaderMap) -> Result<Option<String>, Error> {
    match session_token(headers) {
        Some(token) => auth::session_user(&app.home, &token),
        None => Ok(None),
    }
}

fn signed_in(token: &str, username: &str) -> Response {
    let cookie = format!(
        "{}={token}; HttpOnly; SameSite=Strict; Path=/; Max-Age={}",
        auth::COOKIE,
        auth::SESSION_DAYS * 86400
    );
    ([(SET_COOKIE, cookie)], Json(json!({ "user": username }))).into_response()
}

async fn status(State(app): State<Shared>, headers: HeaderMap) -> Result<Response, Failure> {
    let setup = app.setup_code.lock().expect("setup lock").is_some();
    let user = current_user(&app, &headers)?;
    Ok(Json(json!({ "setup": setup, "user": user })).into_response())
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
    Json(form): Json<Setup>,
) -> Result<Response, Failure> {
    if !app.limiter.allow(peer.ip()) {
        return Err(fail(
            StatusCode::TOO_MANY_REQUESTS,
            "Too many attempts, try again in a minute",
        ));
    }
    let username = form.username.trim();
    if username.is_empty() || username.len() > 32 {
        return Err(fail(
            StatusCode::BAD_REQUEST,
            "Username must have 1 to 32 characters",
        ));
    }
    if form.password.chars().count() < 8 {
        return Err(fail(
            StatusCode::BAD_REQUEST,
            "Password must have at least 8 characters",
        ));
    }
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
        let user = auth::create_user(&app.home, username, &form.password)?;
        *code = None;
        user
    };
    let token = auth::start_session(&app.home, user)?;
    Ok(signed_in(&token, username))
}

#[derive(Deserialize)]
struct Login {
    username: String,
    password: String,
}

async fn login(
    State(app): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Json(form): Json<Login>,
) -> Result<Response, Failure> {
    if !app.limiter.allow(peer.ip()) {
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
    let token = auth::start_session(&app.home, user)?;
    Ok(signed_in(&token, username))
}

async fn logout(State(app): State<Shared>, headers: HeaderMap) -> Result<Response, Failure> {
    if let Some(token) = session_token(&headers) {
        auth::end_session(&app.home, &token)?;
    }
    let cookie = format!(
        "{}=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0",
        auth::COOKIE
    );
    Ok(([(SET_COOKIE, cookie)], Json(json!({ "user": null }))).into_response())
}
