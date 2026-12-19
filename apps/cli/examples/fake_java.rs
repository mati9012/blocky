use std::io::{BufRead, Read, Write};
use std::net::TcpListener;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "-version") {
        let version = std::env::var("FAKE_JAVA_VERSION").unwrap_or_else(|_| "21.0.2".into());
        eprintln!("openjdk version \"{version}\" 2024-01-16");
        return ExitCode::SUCCESS;
    }
    if args.iter().any(|arg| arg == "--installServer") {
        let target = std::fs::read_to_string("installer.jar").unwrap_or_default();
        if target.is_empty() {
            return ExitCode::FAILURE;
        }
        std::fs::create_dir_all(&target).unwrap();
        for file in ["unix_args.txt", "win_args.txt"] {
            std::fs::write(format!("{target}/{file}"), "-jar loader.jar").unwrap();
        }
        return ExitCode::SUCCESS;
    }
    println!("args: {}", args.join(" "));
    println!(
        "eula: {}",
        std::fs::read_to_string("eula.txt")
            .unwrap_or_default()
            .trim()
    );
    let players = Arc::new(Mutex::new(Vec::<String>::new()));
    answer_pings(players.clone());
    println!("Done (0.1s)! For help, type \"help\"");
    let mut frozen = false;
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        match line.split_once(' ') {
            Some(("join", name)) => {
                players.lock().unwrap().push(name.to_string());
                println!("{name} joined the game");
                continue;
            }
            Some(("leave", name)) => {
                players.lock().unwrap().retain(|player| player != name);
                println!("{name} left the game");
                continue;
            }
            _ => {}
        }
        match line.as_str() {
            "stop" => {
                println!("Stopping the server");
                if !frozen {
                    return ExitCode::SUCCESS;
                }
            }
            "save-all flush" => {
                println!("Saving the game (this may take a moment!)\nSaved the game")
            }
            "freeze" => frozen = true,
            "crash" => return ExitCode::from(3),
            command => println!("command: {command}"),
        }
    }
    ExitCode::SUCCESS
}

fn property(key: &str) -> Option<String> {
    std::fs::read_to_string("server.properties")
        .ok()?
        .lines()
        .find_map(|line| line.strip_prefix(&format!("{key}=")).map(str::to_string))
}

fn answer_pings(players: Arc<Mutex<Vec<String>>>) {
    let port = property("server-port").unwrap_or_else(|| "25565".into());
    let max = property("max-players").unwrap_or_else(|| "20".into());
    let Ok(listener) = TcpListener::bind(format!("127.0.0.1:{port}")) else {
        return;
    };
    std::thread::spawn(move || {
        for mut stream in listener.incoming().map_while(Result::ok) {
            for _ in 0..2 {
                let length = read_varint(&mut stream);
                let _ = std::io::copy(&mut (&mut stream).take(length.into()), &mut std::io::sink());
            }
            let names = players.lock().unwrap().clone();
            let sample: Vec<String> = names
                .iter()
                .map(|name| {
                    format!(r#"{{"name":"{name}","id":"00000000-0000-0000-0000-000000000000"}}"#)
                })
                .collect();
            let json = format!(
                r#"{{"version":{{"name":"1.21.4","protocol":769}},"players":{{"max":{max},"online":{},"sample":[{}]}},"description":{{"text":"fake"}}}}"#,
                names.len(),
                sample.join(",")
            );
            let mut body = vec![0];
            varint(&mut body, json.len() as u32);
            body.extend(json.as_bytes());
            let mut packet = Vec::new();
            varint(&mut packet, body.len() as u32);
            packet.extend(body);
            let _ = stream.write_all(&packet);
        }
    });
}

fn varint(out: &mut Vec<u8>, mut value: u32) {
    loop {
        let byte = (value & 0x7f) as u8;
        value >>= 7;
        if value == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

fn read_varint(stream: &mut impl Read) -> u32 {
    let mut value = 0;
    for shift in (0..35).step_by(7) {
        let mut byte = [0];
        if stream.read_exact(&mut byte).is_err() {
            return 0;
        }
        value |= u32::from(byte[0] & 0x7f) << shift;
        if byte[0] & 0x80 == 0 {
            break;
        }
    }
    value
}
