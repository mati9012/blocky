use std::io::{Error, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use blocky_server::Tls;

const UNIT: &str = "/etc/systemd/system/blocky.service";

pub fn install(
    home: &Path,
    host: &str,
    port: u16,
    java: &Path,
    tls: Option<Tls>,
    behind_proxy: bool,
) -> Result<(), Error> {
    linux()?;
    let user = std::env::var("USER").map_err(|_| Error::other("cannot tell the current user"))?;
    if user == "root" {
        return Err(Error::other(
            "refusing to run the panel and Minecraft servers as root; run this as a normal user, Blocky asks for sudo itself",
        ));
    }
    let proxy = if behind_proxy { " --behind-proxy" } else { "" };
    let blocky = std::env::current_exe()?;
    let home = std::path::absolute(home)?;
    let https = match tls {
        Some(tls) => format!(
            " --cert \"{}\" --key \"{}\"",
            std::path::absolute(tls.cert)?.display(),
            std::path::absolute(tls.key)?.display()
        ),
        None => String::new(),
    };
    let unit = format!(
        "[Unit]\nDescription=Blocky web panel\nWants=network-online.target\nAfter=network-online.target\n\n\
         [Service]\nUser={user}\nExecStart=\"{}\" --home \"{}\" web --host {host} --port {port} --java \"{}\"{https}{proxy}\nRestart=on-failure\nNoNewPrivileges=true\nPrivateTmp=true\n\n\
         [Install]\nWantedBy=multi-user.target\n",
        blocky.display(),
        home.display(),
        java.display()
    );
    let mut tee = Command::new("sudo")
        .args(["tee", UNIT])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()?;
    tee.stdin.take().unwrap().write_all(unit.as_bytes())?;
    checked("sudo tee", tee.wait()?.success())?;
    sudo(&["systemctl", "daemon-reload"])?;
    sudo(&["systemctl", "enable", "--now", "blocky.service"])
}

pub fn status() -> Result<bool, Error> {
    linux()?;
    Ok(Command::new("systemctl")
        .args(["status", "blocky.service", "--no-pager"])
        .status()?
        .success())
}

pub fn uninstall() -> Result<(), Error> {
    linux()?;
    sudo(&["systemctl", "disable", "--now", "blocky.service"])?;
    sudo(&["rm", "-f", UNIT])?;
    sudo(&["systemctl", "daemon-reload"])
}

fn sudo(args: &[&str]) -> Result<(), Error> {
    let done = Command::new("sudo").args(args).status()?.success();
    checked(&format!("sudo {}", args.join(" ")), done)
}

fn checked(command: &str, done: bool) -> Result<(), Error> {
    done.then_some(())
        .ok_or_else(|| Error::other(format!("{command} failed")))
}

fn linux() -> Result<(), Error> {
    cfg!(target_os = "linux")
        .then_some(())
        .ok_or_else(|| Error::other("the system service needs Linux with systemd"))
}
