use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use blocky_core::servers::Sources;
use blocky_desktop::{Blocky, Look, Page};
use futures_util::{SinkExt, StreamExt};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, Entity, TestAppContext, WindowHandle, base::Root, px, size};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};

const SERVERS: &str =
    r#"[{"name":"survival","version":"1.21.4","type":"paper","status":"stopped"}]"#;

async fn answer(mut stream: TcpStream, heard: Sender<String>) {
    let mut request = Vec::new();
    let mut buffer = [0u8; 4096];
    while !String::from_utf8_lossy(&request).contains("\r\n\r\n") {
        let read = stream.read(&mut buffer).await.unwrap();
        if read == 0 {
            return;
        }
        request.extend_from_slice(&buffer[..read]);
    }
    let text = String::from_utf8_lossy(&request).to_string();
    let line = text.lines().next().unwrap_or_default().to_string();
    let signed_in = text
        .to_lowercase()
        .contains("cookie: blocky_session=tok123");
    let (status, extra, body) = match line.split_whitespace().take(2).collect::<Vec<_>>()[..] {
        ["POST", "/api/v1/login"] if text.contains(r#""code":"123456""#) => (
            "200 OK",
            "Set-Cookie: blocky_session=tok123; HttpOnly; Path=/\r\n",
            r#"{"user":"admin"}"#.to_string(),
        ),
        ["POST", "/api/v1/login"] => (
            "401 Unauthorized",
            "",
            r#"{"error":"Enter the 6-digit code from your authenticator app","two_factor":true}"#
                .to_string(),
        ),
        ["GET", "/api/v1/servers"] if signed_in => ("200 OK", "", SERVERS.to_string()),
        ["POST", path] if signed_in && path.starts_with("/api/v1/servers/survival/") => {
            heard
                .send(format!("action {}", path.rsplit('/').next().unwrap()))
                .unwrap();
            ("200 OK", "", r#"{"status":"starting"}"#.to_string())
        }
        _ => (
            "401 Unauthorized",
            "",
            r#"{"error":"Sign in first"}"#.to_string(),
        ),
    };
    let reply = format!(
        "HTTP/1.1 {status}\r\n{extra}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(reply.as_bytes()).await.unwrap();
}

async fn console(stream: TcpStream, heard: Sender<String>) {
    let cookies = heard.clone();
    let mut socket = tokio_tungstenite::accept_hdr_async(
        stream,
        move |request: &Request, response: Response| {
            let cookie = request
                .headers()
                .get("cookie")
                .and_then(|value| value.to_str().ok())
                .unwrap_or_default();
            cookies
                .send(format!("console {} {cookie}", request.uri()))
                .unwrap();
            Ok(response)
        },
    )
    .await
    .unwrap();
    for event in [
        r#"{"status":"running"}"#,
        r#"{"log":"Done (1.2s)! For help, type \"help\""}"#,
    ] {
        socket.send(Message::Text(event.into())).await.unwrap();
    }
    while let Some(Ok(Message::Text(text))) = socket.next().await {
        heard.send(text.to_string()).unwrap();
        socket
            .send(Message::Text(r#"{"log":"[Server] hi"}"#.into()))
            .await
            .unwrap();
    }
}

fn fake_panel() -> (String, Receiver<String>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (heard, log) = channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async move {
            listener.set_nonblocking(true).unwrap();
            let listener = tokio::net::TcpListener::from_std(listener).unwrap();
            loop {
                let (stream, _) = listener.accept().await.unwrap();
                let mut start = [0u8; 8];
                let peeked = stream.peek(&mut start).await.unwrap_or(0);
                let heard = heard.clone();
                if start[..peeked].starts_with(b"GET /ws/") {
                    tokio::spawn(console(stream, heard));
                } else {
                    tokio::spawn(answer(stream, heard));
                }
            }
        });
    });
    (url, log)
}

fn open(cx: &mut TestAppContext, test: &str) -> (WindowHandle<Root>, Entity<Blocky>) {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("desktop-remote-{test}"));
    let _ = std::fs::remove_dir_all(&home);
    cx.update(blocky_desktop::init);
    let mut view = None;
    let window = cx.open_window(size(px(1440.), px(960.)), |window, cx| {
        let blocky = cx.new(|cx| {
            let mut blocky = Blocky::new(&home, Sources::at("http://127.0.0.1:9"), window, cx);
            blocky.look = Look::Nest;
            blocky
        });
        view = Some(blocky.clone());
        Root::new(blocky, window, cx)
    });
    (window, view.unwrap())
}

fn click(cx: &mut TestAppContext, window: WindowHandle<Root>, id: &'static str) {
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click(id, cx);
    })
    .unwrap();
    cx.run_until_parked();
}

fn type_into(cx: &mut TestAppContext, window: WindowHandle<Root>, id: &'static str, text: &str) {
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click(id, cx);
        window.input(text, cx);
    })
    .unwrap();
}

fn label(cx: &mut TestAppContext, window: WindowHandle<Root>, id: &'static str) -> Option<String> {
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window
            .try_find(id)
            .and_then(|found| found.label().map(str::to_string))
    })
    .unwrap()
}

fn wait_for(cx: &mut TestAppContext, window: WindowHandle<Root>, id: &'static str, expected: &str) {
    for _ in 0..200 {
        cx.executor().advance_clock(Duration::from_millis(100));
        cx.run_until_parked();
        if label(cx, window, id).as_deref() == Some(expected) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!(
        "{id} never showed {expected:?}, it shows {:?}",
        label(cx, window, id)
    );
}

#[gpui_kit::test]
fn connects_a_remote_panel_and_runs_its_server(cx: &mut TestAppContext) {
    let (url, heard) = fake_panel();
    let (window, view) = open(cx, "connect");
    click(cx, window, "nav-remote");
    assert_eq!(cx.read(|cx| view.read(cx).page), Page::Remote);
    assert_eq!(label(cx, window, "remote-code"), None);
    type_into(cx, window, "remote-address", &url);
    type_into(cx, window, "remote-username", "admin");
    type_into(cx, window, "remote-password", "panel-password");
    click(cx, window, "remote-connect");
    assert_eq!(
        label(cx, window, "remote-message").as_deref(),
        Some("enter the 6-digit code from your authenticator app")
    );
    type_into(cx, window, "remote-code", "123456");
    click(cx, window, "remote-connect");
    assert_eq!(
        label(cx, window, "remote-message"),
        Some(format!("Connected to {url}"))
    );
    assert_eq!(label(cx, window, "panel-0"), Some(url.clone()));
    assert_eq!(label(cx, window, "remote-0-0").as_deref(), Some("survival"));
    assert_eq!(
        label(cx, window, "remote-0-0-status").as_deref(),
        Some("stopped")
    );

    click(cx, window, "remote-0-0");
    assert_eq!(cx.read(|cx| view.read(cx).page), Page::RemoteServer);
    assert_eq!(
        label(cx, window, "remote-name").as_deref(),
        Some("survival")
    );
    wait_for(cx, window, "remote-status", "running");
    assert_eq!(
        heard.recv_timeout(Duration::from_secs(5)).unwrap(),
        "console /ws/servers/survival blocky_session=tok123"
    );
    click(cx, window, "remote-start");
    assert_eq!(
        heard.recv_timeout(Duration::from_secs(5)).unwrap(),
        "action start"
    );
    type_into(cx, window, "remote-command", "say hi");
    cx.update_window(window.into(), |_, window, cx| window.press("enter", cx))
        .unwrap();
    assert_eq!(
        heard.recv_timeout(Duration::from_secs(5)).unwrap(),
        r#"{"command":"say hi"}"#
    );
    let lines = |cx: &mut TestAppContext| -> Vec<String> {
        cx.read(|cx| {
            view.read(cx)
                .remotes
                .console
                .as_ref()
                .map(|console| console.lines.clone())
                .unwrap_or_default()
        })
    };
    for _ in 0..200 {
        cx.executor().advance_clock(Duration::from_millis(100));
        cx.run_until_parked();
        if lines(cx).len() == 2 {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        lines(cx),
        ["Done (1.2s)! For help, type \"help\"", "[Server] hi"]
    );
    click(cx, window, "remote-back");
    assert_eq!(cx.read(|cx| view.read(cx).page), Page::Remote);
    assert!(cx.read(|cx| view.read(cx).remotes.console.is_none()));
    click(cx, window, "panel-0-forget");
    assert_eq!(label(cx, window, "panel-0"), None);
}
