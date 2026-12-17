use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use crate::ServerStatus;
use crate::process::{ServerProcess, launch};
use crate::servers::Error;
use crate::stats::{Meter, Players, RECORD, REFRESH, Usage, ping, port, record};

pub const LOG_LINES: usize = 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Log(String, String),
    Status(String, ServerStatus),
}

type Pinged = (String, Option<Players>);

pub struct Supervisor {
    home: PathBuf,
    pub java: PathBuf,
    processes: HashMap<String, ServerProcess>,
    restarting: HashSet<String>,
    logs: HashMap<String, VecDeque<String>>,
    events: Vec<Event>,
    live: HashMap<String, Live>,
    meter: Meter,
    refreshed: Option<Instant>,
    pinged: Sender<Pinged>,
    pings: Receiver<Pinged>,
}

#[derive(Debug, Clone)]
pub struct Live {
    pub started: Instant,
    pub usage: Usage,
    pub players: Option<Players>,
    recorded: Option<Instant>,
}

impl Supervisor {
    pub fn new(home: &Path, java: PathBuf) -> Self {
        let (pinged, pings) = channel();
        Self {
            home: home.to_path_buf(),
            java,
            processes: HashMap::new(),
            restarting: HashSet::new(),
            logs: HashMap::new(),
            events: Vec::new(),
            live: HashMap::new(),
            meter: Meter::default(),
            refreshed: None,
            pinged,
            pings,
        }
    }

    pub fn status(&self, name: &str) -> Option<ServerStatus> {
        self.processes.get(name).map(ServerProcess::status)
    }

    pub fn live(&self, name: &str) -> Option<&Live> {
        self.live.get(name)
    }

    pub fn is_running(&self, name: &str) -> bool {
        self.processes.contains_key(name)
    }

    pub fn log(&self, name: &str) -> impl Iterator<Item = &String> {
        self.logs.get(name).into_iter().flatten()
    }

    pub fn note(&mut self, name: &str, line: impl Into<String>) {
        let line = line.into();
        let log = self.logs.entry(name.to_string()).or_default();
        log.push_back(line.clone());
        while log.len() > LOG_LINES {
            log.pop_front();
        }
        self.events.push(Event::Log(name.to_string(), line));
    }

    pub fn start(&mut self, name: &str) -> Result<(), Error> {
        if self.is_running(name) {
            return Ok(());
        }
        let process = launch(&self.home, name, &self.java)?;
        self.logs.remove(name);
        self.events
            .push(Event::Status(name.to_string(), process.status()));
        self.processes.insert(name.to_string(), process);
        self.live.insert(name.to_string(), Live::new());
        self.refreshed = None;
        Ok(())
    }

    pub fn stop(&mut self, name: &str) -> Result<(), Error> {
        if let Some(process) = self.processes.get_mut(name)
            && process.status() != ServerStatus::Stopping
        {
            process.stop()?;
            self.events
                .push(Event::Status(name.to_string(), ServerStatus::Stopping));
        }
        Ok(())
    }

    pub fn kill(&mut self, name: &str) -> Result<(), Error> {
        if let Some(process) = self.processes.get_mut(name) {
            process.kill()?;
        }
        Ok(())
    }

    pub fn power(&mut self, name: &str) -> Result<(), Error> {
        match self.status(name) {
            Some(ServerStatus::Stopping) => self.kill(name),
            Some(_) => self.stop(name),
            None => self.start(name),
        }
    }

    pub fn restart(&mut self, name: &str) -> Result<(), Error> {
        if !matches!(
            self.status(name),
            Some(ServerStatus::Starting | ServerStatus::Running)
        ) {
            return Ok(());
        }
        self.stop(name)?;
        self.restarting.insert(name.to_string());
        self.note(name, format!("Restarting {name}"));
        crate::activity::record(
            &self.home,
            name,
            crate::activity::Kind::Restarting,
            "Restarting",
        );
        Ok(())
    }

    pub fn send(&mut self, name: &str, command: &str) {
        let line = match self.processes.get_mut(name) {
            Some(process) => process
                .send(command)
                .map(|()| format!("> {command}"))
                .unwrap_or_else(|error| format!("! {error}")),
            None => "! Server is not running".to_string(),
        };
        self.note(name, line);
    }

    pub fn poll(&mut self) -> Vec<Event> {
        let mut updates = Vec::new();
        for (name, process) in &mut self.processes {
            let before = process.status();
            let lines = process.read_lines().unwrap_or_default();
            let exited = process.exited().ok().flatten().is_some();
            updates.push((name.clone(), lines, before, process.status(), exited));
        }
        for (name, lines, before, status, exited) in updates {
            for line in lines {
                self.note(&name, line);
            }
            if status != before || exited {
                self.events.push(Event::Status(name.clone(), status));
            }
            if exited {
                self.processes.remove(&name);
                self.live.remove(&name);
                if self.restarting.remove(&name) && status == ServerStatus::Stopped {
                    match launch(&self.home, &name, &self.java) {
                        Ok(process) => {
                            self.events
                                .push(Event::Status(name.clone(), process.status()));
                            self.live.insert(name.clone(), Live::new());
                            self.processes.insert(name, process);
                        }
                        Err(error) => self.note(&name, format!("! {error}")),
                    }
                }
            }
        }
        while let Ok((name, players)) = self.pings.try_recv() {
            if let Some(live) = self.live.get_mut(&name) {
                live.players = players;
            }
        }
        if self.refreshed.is_none_or(|at| at.elapsed() >= REFRESH) {
            self.refresh();
        }
        std::mem::take(&mut self.events)
    }

    fn refresh(&mut self) {
        let now = Instant::now();
        self.refreshed = Some(now);
        for (name, process) in &self.processes {
            let usage = self.meter.usage(process.pid());
            let Some(live) = self.live.get_mut(name) else {
                continue;
            };
            live.usage = usage;
            if live.recorded.is_none_or(|at| now - at >= RECORD) {
                live.recorded = Some(now);
                let players = live.players.as_ref().map(|players| players.online);
                if let Err(error) = record(&self.home, name, usage, players) {
                    self.events
                        .push(Event::Log(name.clone(), format!("! {error}")));
                }
            }
            if let Ok(port) = port(&self.home, name) {
                let (sender, name) = (self.pinged.clone(), name.clone());
                std::thread::spawn(move || {
                    let _ = sender.send((name, ping(port)));
                });
            }
        }
    }

    pub fn shut_down(&mut self, patience: Duration) {
        self.live.clear();
        let stopping: Vec<_> = self
            .processes
            .drain()
            .map(|(_, process)| std::thread::spawn(move || process.shut_down(patience)))
            .collect();
        for handle in stopping {
            let _ = handle.join();
        }
    }
}

impl Live {
    fn new() -> Self {
        Self {
            started: Instant::now(),
            usage: Usage::default(),
            players: None,
            recorded: None,
        }
    }
}
