use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};

use crate::activity::{Kind, player, record};
use crate::db::{Lease, claim};
use crate::servers::{Error, prepare, save};
use crate::{MinecraftServer, ServerStatus};

pub struct ServerProcess {
    home: PathBuf,
    server: MinecraftServer,
    _lease: Lease,
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
    killed: bool,
}

pub fn launch(home: &Path, name: &str, java: &Path) -> Result<ServerProcess, Error> {
    let mut server = prepare(home, name, java)?;
    let lease = claim(home, name)?;
    let mut child = Command::new(java)
        .arg(format!("-Xmx{}M", server.memory_mb))
        .args(crate::loaders::launch_arguments(
            &server.directory.join("server"),
        ))
        .current_dir(server.directory.join("server"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let (sender, lines) = channel();
    let outputs: [Box<dyn Read + Send>; 2] = [
        Box::new(child.stdout.take().expect("piped stdout")),
        Box::new(child.stderr.take().expect("piped stderr")),
    ];
    for output in outputs {
        let sender = sender.clone();
        thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
    }
    let stdin = child.stdin.take().expect("piped stdin");
    server.status = ServerStatus::Starting;
    save(home, &server)?;
    Ok(ServerProcess {
        home: home.to_path_buf(),
        server,
        _lease: lease,
        child,
        stdin,
        lines,
        killed: false,
    })
}

impl ServerProcess {
    pub fn status(&self) -> ServerStatus {
        self.server.status
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    pub fn send(&mut self, command: &str) -> std::io::Result<()> {
        writeln!(self.stdin, "{command}")?;
        self.stdin.flush()
    }

    pub fn stop(&mut self) -> Result<(), Error> {
        self.send("stop")?;
        self.set_status(ServerStatus::Stopping)
    }

    pub fn kill(&mut self) -> std::io::Result<()> {
        self.killed = true;
        self.child.kill()
    }

    pub fn read_lines(&mut self) -> Result<Vec<String>, Error> {
        let lines: Vec<String> = self.lines.try_iter().collect();
        let ready = lines
            .iter()
            .any(|line| line.contains("Done (") && line.contains("For help"));
        if ready && self.server.status == ServerStatus::Starting {
            self.set_status(ServerStatus::Running)?;
            record(&self.home, &self.server.name, Kind::Started, "Started");
        }
        for (kind, player) in lines.iter().filter_map(|line| player(line)) {
            let verb = if kind == Kind::Joined {
                "joined"
            } else {
                "left"
            };
            record(
                &self.home,
                &self.server.name,
                kind,
                format!("{player} {verb}"),
            );
        }
        Ok(lines)
    }

    pub fn exited(&mut self) -> Result<Option<ServerStatus>, Error> {
        let Some(exit) = self.child.try_wait()? else {
            return Ok(None);
        };
        let status = if exit.success() || self.killed {
            ServerStatus::Stopped
        } else {
            ServerStatus::Crashed
        };
        self.set_status(status)?;
        let (kind, message) = match (status, self.killed) {
            (ServerStatus::Crashed, _) => (Kind::Crashed, crate::activity::crashed(exit)),
            (_, true) => (Kind::Stopped, "Killed".to_string()),
            _ => (Kind::Stopped, "Stopped".to_string()),
        };
        record(&self.home, &self.server.name, kind, message);
        Ok(Some(status))
    }

    pub fn shut_down(mut self, patience: Duration) -> Result<(), Error> {
        let _ = self.stop();
        let deadline = Instant::now() + patience;
        while self.exited()?.is_none() {
            if Instant::now() > deadline {
                self.kill()?;
            }
            thread::sleep(Duration::from_millis(50));
        }
        Ok(())
    }

    fn set_status(&mut self, status: ServerStatus) -> Result<(), Error> {
        self.server.status = status;
        save(&self.home, &self.server)
    }
}
