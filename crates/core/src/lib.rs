use std::future::Future;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub mod activity;
pub mod backups;
pub mod db;
pub mod files;
pub mod java;
mod loaders;
pub mod logs;
pub mod modrinth;
pub mod network;
pub mod players;
pub mod plugins;
pub mod process;
pub mod properties;
pub mod remote;
pub mod search;
pub mod servers;
pub mod stats;
pub mod supervisor;
pub mod update;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ServerId(pub String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ServerType {
    Vanilla,
    Paper,
    Purpur,
    Fabric,
    Forge,
    NeoForge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ServerStatus {
    Creating,
    Starting,
    Running,
    Stopping,
    Stopped,
    Crashed,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuntimeType {
    Local,
    Docker,
    Podman,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MinecraftServer {
    pub id: ServerId,
    pub name: String,
    pub version: String,
    pub server_type: ServerType,
    pub runtime: RuntimeType,
    pub status: ServerStatus,
    pub memory_mb: u32,
    pub port: u16,
    pub directory: PathBuf,
}

#[derive(Debug, Clone, Default)]
pub struct ServerStats {
    pub cpu_percent: f32,
    pub memory_used_mb: u32,
    pub players_online: u32,
    pub tps: f32,
}

pub trait ServerRuntime {
    type Error;
    type Logs;

    fn create_server(
        &self,
        server: MinecraftServer,
    ) -> impl Future<Output = Result<ServerId, Self::Error>> + Send;
    fn start(&self, id: &ServerId) -> impl Future<Output = Result<(), Self::Error>> + Send;
    fn stop(&self, id: &ServerId) -> impl Future<Output = Result<(), Self::Error>> + Send;
    fn restart(&self, id: &ServerId) -> impl Future<Output = Result<(), Self::Error>> + Send;
    fn logs(&self, id: &ServerId) -> impl Future<Output = Result<Self::Logs, Self::Error>> + Send;
    fn stats(&self, id: &ServerId)
    -> impl Future<Output = Result<ServerStats, Self::Error>> + Send;
}
