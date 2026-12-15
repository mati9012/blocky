use std::path::PathBuf;
use std::process::ExitCode;

use blocky_core::ServerType;
use blocky_core::servers::{self, GameSettings, MOJANG_API, NewServer, PAPER_API, Sources};
use clap::{Parser, Subcommand, ValueEnum};

#[derive(Parser)]
#[command(name = "blocky", version, about = "Minecraft servers, made simple.")]
struct Cli {
    #[arg(long, global = true, help = "Data directory [default: ~/.blocky]")]
    home: Option<PathBuf>,
    #[arg(long, global = true, default_value = PAPER_API)]
    paper_api: String,
    #[arg(long, global = true, default_value = MOJANG_API)]
    mojang_api: String,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    #[command(about = "Manage a server")]
    Server {
        #[command(subcommand)]
        command: ServerCommand,
    },
    #[command(about = "List servers")]
    Servers,
    #[command(about = "List Minecraft versions available for a server type, newest first")]
    Versions {
        #[arg(long = "type", value_enum)]
        kind: Kind,
    },
    #[command(about = "Run a server with its console attached; Ctrl+C stops it")]
    Start {
        name: String,
        #[arg(
            long,
            help = "Java executable [default: $JAVA_HOME/bin/java, then java]"
        )]
        java: Option<PathBuf>,
    },
}

#[derive(Subcommand)]
enum ServerCommand {
    #[command(about = "Create a server")]
    Create {
        #[arg(long)]
        name: String,
        #[arg(long)]
        minecraft: String,
        #[arg(long = "type", value_enum)]
        kind: Kind,
        #[arg(long, value_parser = parse_memory, help = "Memory, e.g. 4G or 512M")]
        memory: u32,
        #[arg(
            long,
            required = true,
            help = "Accept the Minecraft EULA: https://aka.ms/MinecraftEULA"
        )]
        accept_eula: bool,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum Kind {
    Paper,
    Vanilla,
}

impl Kind {
    fn server_type(self) -> ServerType {
        match self {
            Kind::Paper => ServerType::Paper,
            Kind::Vanilla => ServerType::Vanilla,
        }
    }
}

fn parse_memory(text: &str) -> Result<u32, String> {
    let upper = text.to_ascii_uppercase();
    let (digits, factor) = match upper.strip_suffix('G') {
        Some(digits) => (digits, 1024),
        None => (upper.strip_suffix('M').unwrap_or(&upper), 1),
    };
    digits
        .parse::<u32>()
        .ok()
        .and_then(|amount| amount.checked_mul(factor))
        .filter(|&mb| mb > 0)
        .ok_or_else(|| format!("expected an amount like 4G or 512M, got {text}"))
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let Some(home) = cli
        .home
        .or_else(|| std::env::home_dir().map(|dir| dir.join(".blocky")))
    else {
        eprintln!("error: cannot find the home directory, pass --home");
        return ExitCode::FAILURE;
    };
    let sources = Sources {
        paper: cli.paper_api,
        mojang: cli.mojang_api,
    };
    match run(cli.command, &home, &sources).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn run(
    command: Command,
    home: &std::path::Path,
    sources: &Sources,
) -> Result<(), servers::Error> {
    match command {
        Command::Server {
            command:
                ServerCommand::Create {
                    name,
                    minecraft,
                    kind,
                    memory,
                    accept_eula: _,
                },
        } => {
            let server_type = kind.server_type();
            let server = servers::create(
                home,
                sources,
                NewServer {
                    name,
                    version: minecraft,
                    server_type,
                    memory_mb: memory,
                    settings: GameSettings::default(),
                },
            )
            .await?;
            println!(
                "Created {} ({:?} {}, {} MB) in {}",
                server.name,
                server.server_type,
                server.version,
                server.memory_mb,
                server.directory.display()
            );
        }
        Command::Servers => {
            let servers = servers::list(home)?;
            if servers.is_empty() {
                println!("No servers yet");
            }
            for server in servers {
                println!(
                    "{}\t{:?}\t{}\t{:?}\t{} MB",
                    server.name,
                    server.server_type,
                    server.version,
                    server.status,
                    server.memory_mb
                );
            }
        }
        Command::Versions { kind } => {
            for version in servers::versions(sources, kind.server_type()).await? {
                println!("{version}");
            }
        }
        Command::Start { name, java } => {
            servers::start(home, &name, &blocky_core::java::find(java)).await?;
            println!("Stopped {name}");
        }
    }
    Ok(())
}
