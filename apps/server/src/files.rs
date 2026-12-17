use std::io::Write;
use std::path::{Path as FsPath, PathBuf};

use axum::body::{Body, Bytes};
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::StatusCode;
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use blocky_core::files::{self, Transfer};
use blocky_core::servers::Error;
use futures_util::StreamExt;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::io::AsyncWriteExt;
use tokio::sync::mpsc;

use crate::auth::{hex, random_bytes};
use crate::servers::User;
use crate::{Failure, Shared, fail};

const UPLOAD_LIMIT: usize = 512 * 1024 * 1024;

pub fn routes() -> Router<Shared> {
    Router::new()
        .route("/api/v1/servers/{name}/files", get(list).delete(remove))
        .route(
            "/api/v1/servers/{name}/files/text",
            get(read_text).put(write_text),
        )
        .route("/api/v1/servers/{name}/files/folder", post(create_folder))
        .route("/api/v1/servers/{name}/files/rename", post(rename))
        .route("/api/v1/servers/{name}/files/transfer", post(transfer))
        .route("/api/v1/servers/{name}/files/download", get(download))
        .route(
            "/api/v1/servers/{name}/files/upload",
            post(upload).layer(DefaultBodyLimit::max(UPLOAD_LIMIT)),
        )
}

fn refused(error: Error) -> Failure {
    let status = match error {
        Error::NotFound(_) | Error::FileNotFound(_) => StatusCode::NOT_FOUND,
        Error::FileExists(_) => StatusCode::CONFLICT,
        Error::OutsideServer(_) | Error::NotAFolder(_) | Error::IntoItself(..) => {
            StatusCode::BAD_REQUEST
        }
        Error::NotText(_) => StatusCode::UNPROCESSABLE_ENTITY,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    fail(status, &error.to_string())
}

#[derive(Deserialize)]
struct Target {
    #[serde(default)]
    path: String,
}

async fn list(
    _: User,
    State(app): State<Shared>,
    Path(name): Path<String>,
    Query(target): Query<Target>,
) -> Result<Json<Value>, Failure> {
    let entries = files::list(&app.home, &name, &target.path).map_err(refused)?;
    Ok(Json(Value::Array(
        entries
            .into_iter()
            .map(|entry| json!({"name": entry.name, "folder": entry.folder, "size": entry.size}))
            .collect(),
    )))
}

async fn read_text(
    _: User,
    State(app): State<Shared>,
    Path(name): Path<String>,
    Query(target): Query<Target>,
) -> Result<Response, Failure> {
    let text = files::read_text(&app.home, &name, &target.path).map_err(refused)?;
    Ok(([(CONTENT_TYPE, "text/plain; charset=utf-8")], text).into_response())
}

async fn write_text(
    _: User,
    State(app): State<Shared>,
    Path(name): Path<String>,
    Query(target): Query<Target>,
    text: String,
) -> Result<Json<Value>, Failure> {
    files::write_text(&app.home, &name, &target.path, &text).map_err(refused)?;
    Ok(Json(
        json!({ "message": crate::settings::saved(&app, &name)? }),
    ))
}

async fn create_folder(
    _: User,
    State(app): State<Shared>,
    Path(name): Path<String>,
    Json(target): Json<Target>,
) -> Result<Json<Value>, Failure> {
    files::create_folder(&app.home, &name, &target.path).map_err(refused)?;
    Ok(Json(json!({ "path": target.path })))
}

async fn remove(
    _: User,
    State(app): State<Shared>,
    Path(name): Path<String>,
    Query(target): Query<Target>,
) -> Result<Json<Value>, Failure> {
    files::remove(&app.home, &name, &target.path).map_err(refused)?;
    Ok(Json(json!({ "path": target.path })))
}

#[derive(Deserialize)]
struct Rename {
    from: String,
    to: String,
    #[serde(default)]
    overwrite: bool,
}

async fn rename(
    _: User,
    State(app): State<Shared>,
    Path(name): Path<String>,
    Json(body): Json<Rename>,
) -> Result<Json<Value>, Failure> {
    let path =
        files::rename(&app.home, &name, &body.from, &body.to, body.overwrite).map_err(refused)?;
    Ok(Json(json!({ "path": path })))
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Move,
    Copy,
}

#[derive(Deserialize)]
struct Move {
    from: String,
    folder: String,
    mode: Mode,
    #[serde(default)]
    overwrite: bool,
}

async fn transfer(
    _: User,
    State(app): State<Shared>,
    Path(name): Path<String>,
    Json(body): Json<Move>,
) -> Result<Json<Value>, Failure> {
    let mode = match body.mode {
        Mode::Move => Transfer::Move,
        Mode::Copy => Transfer::Copy,
    };
    let path = files::transfer(
        &app.home,
        &name,
        &body.from,
        &body.folder,
        mode,
        body.overwrite,
    )
    .map_err(refused)?;
    Ok(Json(json!({ "path": path })))
}

#[derive(Deserialize)]
struct Upload {
    #[serde(default)]
    folder: String,
    file: String,
    #[serde(default)]
    overwrite: bool,
}

async fn upload(
    _: User,
    State(app): State<Shared>,
    Path(name): Path<String>,
    Query(upload): Query<Upload>,
    body: Body,
) -> Result<Json<Value>, Failure> {
    if upload.file.contains(['/', '\\']) || matches!(upload.file.as_str(), "" | "." | "..") {
        return Err(refused(Error::OutsideServer(upload.file)));
    }
    let staging = app.home.join("uploads").join(hex(&random_bytes::<8>()));
    let local = staging.join(&upload.file);
    let result = receive(&staging, &local, body).await.and_then(|()| {
        files::upload(&app.home, &name, &local, &upload.folder, upload.overwrite).map_err(refused)
    });
    let _ = tokio::fs::remove_dir_all(&staging).await;
    Ok(Json(json!({ "path": result? })))
}

async fn receive(staging: &FsPath, local: &FsPath, body: Body) -> Result<(), Failure> {
    let broken = |error: std::io::Error| Failure::from(Error::from(error));
    tokio::fs::create_dir_all(staging).await.map_err(broken)?;
    let mut file = tokio::fs::File::create(local).await.map_err(broken)?;
    let mut stream = body.into_data_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|_| {
            fail(
                StatusCode::PAYLOAD_TOO_LARGE,
                "Uploads are limited to 512 MB",
            )
        })?;
        file.write_all(&chunk).await.map_err(broken)?;
    }
    file.flush().await.map_err(broken)
}

async fn download(
    _: User,
    State(app): State<Shared>,
    Path(name): Path<String>,
    Query(target): Query<Target>,
) -> Result<Response, Failure> {
    let path = files::existing(&app.home, &name, &target.path).map_err(refused)?;
    let base = path
        .file_name()
        .and_then(|file| file.to_str())
        .unwrap_or(&name)
        .to_string();
    let folder = path.is_dir();
    let (sender, receiver) = mpsc::channel::<std::io::Result<Bytes>>(8);
    tokio::task::spawn_blocking(move || {
        let mut out = Channel(sender.clone());
        let result = if folder {
            zip_folder(&path, &mut out)
        } else {
            std::fs::File::open(&path)
                .and_then(|mut file| std::io::copy(&mut file, &mut out).map(drop))
        };
        if let Err(error) = result {
            let _ = sender.blocking_send(Err(error));
        }
    });
    let stream = futures_util::stream::unfold(receiver, |mut receiver| async move {
        receiver.recv().await.map(|chunk| (chunk, receiver))
    });
    let (file, kind) = if folder {
        (format!("{base}.zip"), "application/zip")
    } else {
        (base, "application/octet-stream")
    };
    Ok((
        [
            (CONTENT_TYPE, kind.to_string()),
            (
                CONTENT_DISPOSITION,
                format!(
                    "attachment; filename=\"{}\"",
                    file.replace(['"', '\\'], "_")
                ),
            ),
        ],
        Body::from_stream(stream),
    )
        .into_response())
}

struct Channel(mpsc::Sender<std::io::Result<Bytes>>);

impl Write for Channel {
    fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
        self.0
            .blocking_send(Ok(Bytes::copy_from_slice(buffer)))
            .map_err(|_| std::io::Error::from(std::io::ErrorKind::BrokenPipe))?;
        Ok(buffer.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn zip_folder(folder: &FsPath, out: &mut Channel) -> std::io::Result<()> {
    let mut zip = zip::ZipWriter::new_stream(std::io::BufWriter::with_capacity(64 * 1024, out));
    let mut pending: Vec<(PathBuf, String)> = vec![(folder.to_path_buf(), String::new())];
    while let Some((directory, prefix)) = pending.pop() {
        for entry in std::fs::read_dir(&directory)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            let Ok(file) = entry.file_name().into_string() else {
                continue;
            };
            let inside = format!("{prefix}{file}");
            let options = zip::write::SimpleFileOptions::default()
                .large_file(kind.is_file() && entry.metadata()?.len() > u32::MAX.into());
            if kind.is_dir() {
                zip.add_directory(inside.as_str(), options)
                    .map_err(std::io::Error::other)?;
                pending.push((entry.path(), format!("{inside}/")));
            } else if kind.is_file() {
                zip.start_file(inside.as_str(), options)
                    .map_err(std::io::Error::other)?;
                std::io::copy(&mut std::fs::File::open(entry.path())?, &mut zip)?;
            }
        }
    }
    zip.finish().map_err(std::io::Error::other)?.flush()
}
