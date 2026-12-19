use std::net::{Ipv4Addr, TcpListener, UdpSocket};
use std::path::Path;

use serde::Serialize;

use crate::servers::{Error, Sources, USER_AGENT, list, load, save};
use crate::stats::port;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Addresses {
    pub port: u16,
    pub local: String,
    pub lan: Option<String>,
}

pub fn addresses(home: &Path, server: &str) -> Result<Addresses, Error> {
    let port = port(home, server)?;
    let lan = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))
        .and_then(|socket| {
            socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9))?;
            socket.local_addr()
        })
        .ok()
        .map(|address| address.ip())
        .filter(|ip| !ip.is_loopback() && !ip.is_unspecified())
        .map(|ip| format!("{ip}:{port}"));
    Ok(Addresses {
        port,
        local: format!("127.0.0.1:{port}"),
        lan,
    })
}

pub async fn public_address(home: &Path, sources: &Sources, server: &str) -> Result<String, Error> {
    let port = port(home, server)?;
    let ip = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .build()?
        .get(format!("{}/", sources.ipify))
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    Ok(format!("{}:{port}", ip.trim()))
}

pub fn set_port(home: &Path, server: &str, wanted: u16) -> Result<(), Error> {
    crate::backups::stopped(home, server)?;
    if wanted == 0 {
        return Err(Error::InvalidProperty {
            key: "server-port".into(),
            value: wanted.to_string(),
            expected: "a number from 1 to 65535",
        });
    }
    if port(home, server)? == wanted {
        return Ok(());
    }
    for other in list(home)?.into_iter().filter(|other| other.name != server) {
        if port(home, &other.name)? == wanted {
            return Err(Error::PortTaken(wanted, other.name));
        }
    }
    TcpListener::bind((Ipv4Addr::UNSPECIFIED, wanted)).map_err(|_| Error::PortBusy(wanted))?;
    crate::properties::write(home, server, &[("server-port".into(), wanted.to_string())])?;
    let mut found = load(home, server)?;
    found.port = wanted;
    save(home, &found)
}
