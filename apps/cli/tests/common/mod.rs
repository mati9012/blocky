use std::io::{BufRead, BufReader, Lines, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

pub fn fake_java() -> PathBuf {
    assert_cmd::cargo::cargo_bin("blocky")
        .parent()
        .unwrap()
        .join("examples")
        .join(format!("fake_java{}", std::env::consts::EXE_SUFFIX))
}

pub struct Running {
    pub child: Child,
    pub stdin: ChildStdin,
    pub output: Lines<BufReader<ChildStdout>>,
    pub started: Vec<String>,
}

impl Running {
    pub fn start(home: &Path, name: &str) -> Running {
        let mut child = Command::new(assert_cmd::cargo::cargo_bin("blocky"))
            .arg("--home")
            .arg(home)
            .args(["start", name, "--java"])
            .arg(fake_java())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take().unwrap();
        let output = BufReader::new(child.stdout.take().unwrap()).lines();
        let mut running = Running {
            child,
            stdin,
            output,
            started: Vec::new(),
        };
        running.started = running.wait_for("Done (");
        running
    }

    pub fn wait_for(&mut self, text: &str) -> Vec<String> {
        let mut seen = Vec::new();
        for line in self.output.by_ref() {
            let line = line.unwrap();
            seen.push(line.clone());
            if line.contains(text) {
                return seen;
            }
        }
        panic!("{text} never printed, got {seen:?}");
    }

    pub fn send(&mut self, line: &str) {
        writeln!(self.stdin, "{line}").unwrap();
    }

    pub fn stop(mut self) {
        self.send("stop");
        assert!(self.child.wait().unwrap().success());
    }
}
