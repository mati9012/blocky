use std::path::PathBuf;
use std::process::ExitCode;

use blocky_core::backups::Schedule;
use blocky_core::files::{self, Transfer};
use blocky_core::servers::{self, GameSettings, NewServer, Sources};
use blocky_core::{ServerStatus, ServerType};
use blocky_core::{backups, logs, modrinth, network, plugins, properties, stats, update};
use clap::{Parser, Subcommand, ValueEnum};

mod service;

#[derive(Parser)]
#[command(name = "blocky", version, about = "Minecraft servers, made simple.")]
struct Cli {
    #[arg(long, global = true, help = "Data directory [default: ~/.blocky]")]
    home: Option<PathBuf>,
    #[arg(
        long,
        global = true,
        hide = true,
        help = "Base URL that replaces every download API, for tests"
    )]
    api: Option<String>,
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
    #[command(
        about = "Run a server with its console attached; type restart to restart it, Ctrl+C stops it"
    )]
    Start {
        name: String,
        #[arg(
            long,
            help = "Java executable [default: $JAVA_HOME/bin/java, then java]"
        )]
        java: Option<PathBuf>,
    },
    #[command(about = "Run the web panel; Ctrl+C stops it and the servers it started")]
    Web {
        #[arg(long, default_value = "0.0.0.0")]
        host: String,
        #[arg(long, default_value_t = 8080)]
        port: u16,
        #[arg(
            long,
            help = "Java executable [default: $JAVA_HOME/bin/java, then java]"
        )]
        java: Option<PathBuf>,
        #[command(flatten)]
        https: Https,
        #[arg(
            long,
            help = "Trust X-Forwarded-For, -Proto and -Host from a reverse proxy on this computer"
        )]
        behind_proxy: bool,
    },
    #[command(about = "Install the newest Blocky release from GitHub in place of this one")]
    Update {
        #[arg(long, help = "Only tell whether a newer release exists")]
        check: bool,
    },
    #[command(about = "Run the web panel as a systemd service on Linux")]
    Service {
        #[command(subcommand)]
        action: ServiceAction,
    },
    #[command(about = "Show or change a server's server.properties")]
    Properties {
        name: String,
        #[command(subcommand)]
        action: Option<PropertiesAction>,
    },
    #[command(about = "List a folder of the server, or change its files")]
    Files {
        name: String,
        #[arg(default_value = "")]
        path: String,
        #[command(subcommand)]
        action: Option<FilesAction>,
    },
    #[command(about = "List a server's backups, or create, restore and delete them")]
    Backups {
        name: String,
        #[command(subcommand)]
        action: Option<BackupAction>,
    },
    #[command(
        alias = "mods",
        about = "List a server's plugins or mods, or find, add, update, enable, disable and delete them"
    )]
    Plugins {
        name: String,
        #[command(subcommand)]
        action: Option<PluginAction>,
    },
    #[command(about = "Show the addresses players join with, or change the server port")]
    Network {
        name: String,
        #[arg(long, help = "Change the Minecraft port; the server must be stopped")]
        port: Option<u16>,
        #[arg(long, help = "Also ask api.ipify.org for the public address")]
        public: bool,
    },
    #[command(about = "List the players online on a running server")]
    Players { name: String },
    #[command(
        about = "Show a server's latest CPU, memory and player sample and the free memory and disk"
    )]
    Stats {
        name: String,
        #[arg(
            long,
            help = "Also print the samples of the last HOURS hours, at most 7 days"
        )]
        hours: Option<u32>,
    },
    #[command(about = "Print a server's Minecraft log, latest.log by default")]
    Logs {
        name: String,
        file: Option<String>,
        #[arg(long, conflicts_with = "file", help = "List log files, newest first")]
        list: bool,
    },
}

#[derive(Subcommand)]
enum FilesAction {
    #[command(about = "Print a text file")]
    Cat { path: String },
    #[command(about = "Replace a text file with standard input")]
    Write { path: String },
    #[command(about = "Create a folder")]
    Mkdir { path: String },
    #[command(about = "Rename a file or folder")]
    Rename {
        path: String,
        new_name: String,
        #[arg(long, help = "Replace an existing file or folder")]
        force: bool,
    },
    #[command(about = "Delete a file or folder")]
    Rm {
        path: String,
        #[arg(long, help = "Do not ask for confirmation")]
        yes: bool,
    },
    #[command(about = "Move a file or folder into another folder")]
    Mv {
        path: String,
        folder: String,
        #[arg(long, help = "Replace an existing file or folder")]
        force: bool,
    },
    #[command(about = "Copy a file or folder into another folder")]
    Cp {
        path: String,
        folder: String,
        #[arg(long, help = "Replace an existing file or folder")]
        force: bool,
    },
    #[command(about = "Copy a local file or folder into the server")]
    Upload {
        local: PathBuf,
        #[arg(default_value = "")]
        folder: String,
        #[arg(long, help = "Replace an existing file or folder")]
        force: bool,
    },
    #[command(about = "Copy a server file or folder to a local path")]
    Download {
        path: String,
        local: PathBuf,
        #[arg(long, help = "Replace an existing local file or folder")]
        force: bool,
    },
}

#[derive(Subcommand)]
enum ServiceAction {
    #[command(about = "Install the panel as a service that starts at boot; asks for sudo")]
    Install {
        #[arg(long, default_value = "0.0.0.0")]
        host: String,
        #[arg(long, default_value_t = 8080)]
        port: u16,
        #[arg(
            long,
            help = "Java executable [default: $JAVA_HOME/bin/java, then java]"
        )]
        java: Option<PathBuf>,
        #[command(flatten)]
        https: Https,
        #[arg(
            long,
            help = "Trust X-Forwarded-For, -Proto and -Host from a reverse proxy on this computer"
        )]
        behind_proxy: bool,
    },
    #[command(about = "Show whether the panel service is running")]
    Status,
    #[command(about = "Stop the panel service and remove it; asks for sudo")]
    Uninstall,
}

#[derive(clap::Args)]
struct Https {
    #[arg(
        long,
        requires = "key",
        help = "PEM certificate chain; serves the panel over HTTPS"
    )]
    cert: Option<PathBuf>,
    #[arg(long, requires = "cert", help = "PEM private key for --cert")]
    key: Option<PathBuf>,
}

impl Https {
    fn tls(self) -> Option<blocky_server::Tls> {
        Some(blocky_server::Tls {
            cert: self.cert?,
            key: self.key?,
        })
    }
}

#[derive(Subcommand)]
enum PropertiesAction {
    #[command(about = "Set properties, e.g. set pvp false max-players 30")]
    Set {
        #[arg(required = true, num_args = 2.., value_names = ["KEY", "VALUE"])]
        pairs: Vec<String>,
    },
}

#[derive(Subcommand)]
enum PluginAction {
    #[command(about = "Copy a local .jar file into the plugins or mods folder")]
    Add {
        path: std::path::PathBuf,
        #[arg(long, help = "Replace a plugin with the same file name")]
        force: bool,
    },
    #[command(about = "Search Modrinth for plugins or mods that fit the server")]
    Search { query: String },
    #[command(
        about = "Install the newest Modrinth version that fits the server, with what it requires"
    )]
    Install { project: String },
    #[command(about = "List plugins or mods from Modrinth that have a newer version")]
    Updates,
    #[command(
        about = "Update a plugin or mod from Modrinth after backing up the server; the server must be stopped"
    )]
    Update { plugin: String },
    #[command(about = "Enable a disabled plugin or mod")]
    Enable { plugin: String },
    #[command(about = "Disable a plugin or mod without deleting it")]
    Disable { plugin: String },
    #[command(about = "Delete a plugin or mod")]
    Rm {
        plugin: String,
        #[arg(long, help = "Do not ask for confirmation")]
        yes: bool,
    },
}

#[derive(Subcommand)]
enum BackupAction {
    #[command(about = "Zip the server folder into a new backup; the server must be stopped")]
    Create,
    #[command(
        about = "Replace the server folder with a backup, after saving the current state as a backup"
    )]
    Restore {
        backup: String,
        #[arg(long, help = "Do not ask for confirmation")]
        yes: bool,
    },
    #[command(
        about = "Show automatic backups, or back up the running server every few hours and keep the newest"
    )]
    Auto {
        #[arg(
            long,
            requires = "keep",
            help = "Hours between backups: 1, 3, 6, 12 or 24"
        )]
        every: Option<u32>,
        #[arg(long, requires = "every", help = "Automatic backups to keep")]
        keep: Option<u32>,
        #[arg(long, conflicts_with_all = ["every", "keep"], help = "Turn automatic backups off")]
        off: bool,
    },
    #[command(about = "Delete a backup")]
    Rm {
        backup: String,
        #[arg(long, help = "Do not ask for confirmation")]
        yes: bool,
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
        #[arg(
            long,
            help = "Java that runs the Forge or NeoForge installer [default: $JAVA_HOME/bin/java, then java]"
        )]
        java: Option<PathBuf>,
    },
    #[command(about = "Delete a server with its files, backups, stats and activity")]
    Rm {
        name: String,
        #[arg(long, help = "Do not ask for confirmation")]
        yes: bool,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum Kind {
    Paper,
    Purpur,
    Vanilla,
    Fabric,
    Forge,
    #[value(name = "neoforge")]
    NeoForge,
}

impl Kind {
    fn server_type(self) -> ServerType {
        match self {
            Kind::Paper => ServerType::Paper,
            Kind::Purpur => ServerType::Purpur,
            Kind::Vanilla => ServerType::Vanilla,
            Kind::Fabric => ServerType::Fabric,
            Kind::Forge => ServerType::Forge,
            Kind::NeoForge => ServerType::NeoForge,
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
    let sources = cli.api.as_deref().map(Sources::at).unwrap_or_default();
    match run(cli.command, &home, &sources).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error @ servers::Error::FileExists(_)) => {
            eprintln!("error: {error}; pass --force to replace it");
            ExitCode::FAILURE
        }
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
                    java,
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
                    java: blocky_core::java::find(java),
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
        Command::Server {
            command: ServerCommand::Rm { name, yes },
        } => {
            let question = format!("Delete server {name} with its files, backups and history?");
            if !yes && !confirm(&question)? {
                println!("Kept {name}");
                return Ok(());
            }
            servers::remove(home, &name)?;
            println!("Deleted server {name}");
        }
        Command::Web {
            host,
            port,
            java,
            https,
            behind_proxy,
        } => {
            blocky_server::serve(
                home.to_path_buf(),
                blocky_core::java::find(java),
                sources.clone(),
                &host,
                port,
                https.tls(),
                behind_proxy,
            )
            .await?;
        }
        Command::Update { check } => {
            let release = update::latest(sources).await?;
            if !release.is_newer() {
                println!("Blocky {} is up to date", update::CURRENT);
            } else if check {
                println!(
                    "Blocky {} is available (you have {}): {}",
                    release.version(),
                    update::CURRENT,
                    release.page
                );
            } else {
                update::install(&release, "blocky", &std::env::current_exe()?).await?;
                println!(
                    "Updated Blocky from {} to {}",
                    update::CURRENT,
                    release.version()
                );
            }
        }
        Command::Service { action } => match action {
            ServiceAction::Install {
                host,
                port,
                java,
                https,
                behind_proxy,
            } => {
                service::install(
                    home,
                    &host,
                    port,
                    &blocky_core::java::find(java),
                    https.tls(),
                    behind_proxy,
                )?;
                println!(
                    "Installed blocky.service; the panel runs on port {port} and starts at boot"
                );
            }
            ServiceAction::Status => {
                if !service::status()? {
                    return Err(std::io::Error::other("blocky.service is not running").into());
                }
            }
            ServiceAction::Uninstall => {
                service::uninstall()?;
                println!("Removed blocky.service");
            }
        },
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
        Command::Files { name, path, action } => files_command(home, &name, &path, action)?,
        Command::Backups { name, action } => backups_command(home, &name, action)?,
        Command::Plugins { name, action } => plugins_command(home, sources, &name, action).await?,
        Command::Network { name, port, public } => {
            if let Some(port) = port {
                network::set_port(home, &name, port)?;
                println!("Port changed to {port}");
            }
            let addresses = network::addresses(home, &name)?;
            println!("Local: {}", addresses.local);
            match addresses.lan {
                Some(lan) => println!("LAN: {lan}"),
                None => println!("LAN: not connected"),
            }
            if public {
                println!(
                    "Public: {}",
                    network::public_address(home, sources, &name).await?
                );
            }
        }
        Command::Players { name } => {
            let port = stats::port(home, &name)?;
            let Some(players) = stats::ping(port) else {
                return Err(servers::Error::NotAnswering(name, port));
            };
            println!("{} of {} players online", players.online, players.max);
            for player in players.names {
                println!("{player}");
            }
        }
        Command::Stats { name, hours } => {
            match stats::latest(home, &name)? {
                Some(sample) => {
                    println!("Sampled {}s ago", blocky_core::db::now() - sample.at);
                    println!("CPU: {:.1}%", sample.cpu);
                    println!("Memory: {} MB", sample.memory_mb);
                    match sample.players {
                        Some(players) => println!("Players: {players}"),
                        None => println!("Players: not answering"),
                    }
                }
                None => {
                    println!("No samples yet; they are taken every minute while the server runs")
                }
            }
            let resources = stats::resources(home);
            println!(
                "Free memory: {} of {} MB",
                resources.free_memory_mb, resources.total_memory_mb
            );
            println!(
                "Free disk: {} of {} MB",
                resources.free_disk_mb, resources.total_disk_mb
            );
            if let Some(hours) = hours {
                let seconds = i64::from(hours.min(7 * 24)) * 3600;
                println!("time\tcpu\tmemory_mb\tplayers");
                for sample in stats::history(home, &name, seconds, 120)? {
                    let players = sample
                        .players
                        .map_or("-".to_string(), |count| count.to_string());
                    println!(
                        "{}\t{:.1}\t{}\t{players}",
                        sample.at, sample.cpu, sample.memory_mb
                    );
                }
            }
        }
        Command::Logs {
            name, list: true, ..
        } => {
            for file in logs::list(home, &name)? {
                println!("{file}");
            }
        }
        Command::Logs { name, file, .. } => {
            print!(
                "{}",
                logs::read(home, &name, file.as_deref().unwrap_or(logs::LATEST))?
            );
        }
        Command::Properties { name, action: None } => {
            for (key, value) in properties::read(home, &name)? {
                println!("{key}={value}");
            }
        }
        Command::Properties {
            name,
            action: Some(PropertiesAction::Set { pairs }),
        } => {
            if pairs.len() % 2 != 0 {
                return Err(servers::Error::InvalidProperty {
                    key: pairs.last().cloned().unwrap_or_default(),
                    value: String::new(),
                    expected: "a value after the key",
                });
            }
            let changes: Vec<(String, String)> = pairs
                .chunks(2)
                .map(|pair| (pair[0].clone(), pair[1].clone()))
                .collect();
            properties::write(home, &name, &changes)?;
            println!("Saved {} properties for {name}", changes.len());
            remind_restart(home, &name)?;
        }
    }
    Ok(())
}

fn remind_restart(home: &std::path::Path, name: &str) -> Result<(), servers::Error> {
    let running = servers::list(home)?.into_iter().any(|server| {
        server.name == name
            && matches!(
                server.status,
                ServerStatus::Running | ServerStatus::Starting
            )
    });
    if running {
        println!("Restart {name} to apply the changes");
    }
    Ok(())
}

fn confirm(question: &str) -> std::io::Result<bool> {
    print!("{question} [y/N] ");
    std::io::Write::flush(&mut std::io::stdout())?;
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer)?;
    Ok(matches!(answer.trim(), "y" | "Y" | "yes"))
}

async fn plugins_command(
    home: &std::path::Path,
    sources: &Sources,
    name: &str,
    action: Option<PluginAction>,
) -> Result<(), servers::Error> {
    let done = match action {
        None => {
            let list = plugins::list(home, name)?;
            if list.is_empty() {
                println!("Nothing installed yet");
            }
            for plugin in list {
                let state = if plugin.enabled {
                    "enabled"
                } else {
                    "disabled"
                };
                println!("{}\t{state}\t{}", plugin.name, plugin.size);
            }
            return Ok(());
        }
        Some(PluginAction::Search { query }) => {
            let found = modrinth::search(home, sources, name, &query, 1).await?;
            if found.projects.is_empty() {
                println!("Nothing found for {query}");
            }
            for project in found.projects {
                let fit = if project.compatible {
                    "compatible"
                } else {
                    "incompatible"
                };
                println!(
                    "{}\t{}\t{} downloads\t{fit}",
                    project.slug, project.title, project.downloads
                );
            }
            return Ok(());
        }
        Some(PluginAction::Install { project }) => {
            let installed = modrinth::install(home, sources, name, &project).await?;
            format!("Installed {}", installed.join(", "))
        }
        Some(PluginAction::Updates) => {
            let updates = modrinth::updates(home, sources, name).await?;
            if updates.is_empty() {
                println!("Everything from Modrinth is up to date");
            }
            for update in updates {
                println!("{}\t{}", update.file, update.version);
            }
            return Ok(());
        }
        Some(PluginAction::Update { plugin }) => {
            let updated = modrinth::update(home, sources, name, &plugin).await?;
            format!(
                "Updated {plugin} to {} as {}",
                updated.version, updated.file
            )
        }
        Some(PluginAction::Add { path, force }) => {
            let added = plugins::add(home, name, &path, force)?;
            format!("Added {added}")
        }
        Some(PluginAction::Enable { plugin }) => {
            plugins::set_enabled(home, name, &plugin, true)?;
            format!("Enabled {plugin}")
        }
        Some(PluginAction::Disable { plugin }) => {
            plugins::set_enabled(home, name, &plugin, false)?;
            format!("Disabled {plugin}")
        }
        Some(PluginAction::Rm { plugin, yes }) => {
            if !yes && !confirm(&format!("Delete {plugin}?"))? {
                println!("Kept {plugin}");
                return Ok(());
            }
            plugins::remove(home, name, &plugin)?;
            format!("Deleted {plugin}")
        }
    };
    println!("{}", plugins::applied(home, name, done));
    Ok(())
}

fn backups_command(
    home: &std::path::Path,
    name: &str,
    action: Option<BackupAction>,
) -> Result<(), servers::Error> {
    match action {
        None => {
            let list = backups::list(home, name)?;
            if list.is_empty() {
                println!("No backups yet");
            }
            for backup in list {
                let kind = if backup.automatic { "\tautomatic" } else { "" };
                println!("{}\t{}{kind}", backup.name, backup.size);
            }
        }
        Some(BackupAction::Create) => {
            let backup = backups::create(home, name)?;
            println!("Created backup {} ({} bytes)", backup.name, backup.size);
        }
        Some(BackupAction::Restore { backup, yes }) => {
            let question = format!("Replace {name} with backup {backup}?");
            if !yes && !confirm(&question)? {
                println!("Kept {name} as it is");
                return Ok(());
            }
            let safety = backups::restore(home, name, &backup)?;
            println!("Saved the current state as backup {}", safety.name);
            println!("Restored {name} from {backup}");
        }
        Some(BackupAction::Auto { every, keep, off }) => {
            if let (Some(every_hours), Some(keep)) = (every, keep) {
                backups::set_schedule(home, name, Some(Schedule { every_hours, keep }))?;
            } else if off {
                backups::set_schedule(home, name, None)?;
            }
            match backups::schedule(home, name)? {
                Some(Schedule { every_hours, keep }) => println!(
                    "Automatic backups every {every_hours} h while {name} runs, keeping the newest {keep}"
                ),
                None => println!("Automatic backups are off"),
            }
        }
        Some(BackupAction::Rm { backup, yes }) => {
            if !yes && !confirm(&format!("Delete backup {backup}?"))? {
                println!("Kept {backup}");
                return Ok(());
            }
            backups::remove(home, name, &backup)?;
            println!("Deleted backup {backup}");
        }
    }
    Ok(())
}

fn files_command(
    home: &std::path::Path,
    name: &str,
    folder: &str,
    action: Option<FilesAction>,
) -> Result<(), servers::Error> {
    match action {
        None => {
            for entry in files::list(home, name, folder)? {
                if entry.folder {
                    println!("{}/", entry.name);
                } else {
                    println!("{}\t{}", entry.name, entry.size);
                }
            }
        }
        Some(FilesAction::Cat { path }) => print!("{}", files::read_text(home, name, &path)?),
        Some(FilesAction::Write { path }) => {
            let text = std::io::read_to_string(std::io::stdin())?;
            files::write_text(home, name, &path, &text)?;
            println!("Saved {path}");
            remind_restart(home, name)?;
        }
        Some(FilesAction::Mkdir { path }) => {
            files::create_folder(home, name, &path)?;
            println!("Created folder {path}");
        }
        Some(FilesAction::Rename {
            path,
            new_name,
            force,
        }) => {
            let target = files::rename(home, name, &path, &new_name, force)?;
            println!("Renamed {path} to {target}");
        }
        Some(FilesAction::Rm { path, yes }) => {
            if !yes && !confirm(&format!("Delete {path}?"))? {
                println!("Kept {path}");
                return Ok(());
            }
            files::remove(home, name, &path)?;
            println!("Deleted {path}");
        }
        Some(FilesAction::Mv {
            path,
            folder,
            force,
        }) => {
            let target = files::transfer(home, name, &path, &folder, Transfer::Move, force)?;
            println!("Moved {path} to {target}");
        }
        Some(FilesAction::Cp {
            path,
            folder,
            force,
        }) => {
            let target = files::transfer(home, name, &path, &folder, Transfer::Copy, force)?;
            println!("Copied {path} to {target}");
        }
        Some(FilesAction::Upload {
            local,
            folder,
            force,
        }) => {
            let target = files::upload(home, name, &local, &folder, force)?;
            println!("Uploaded {} to {target}", local.display());
        }
        Some(FilesAction::Download { path, local, force }) => {
            files::download(home, name, &path, &local, force)?;
            println!("Downloaded {path} to {}", local.display());
        }
    }
    Ok(())
}
