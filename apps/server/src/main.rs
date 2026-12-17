use std::path::PathBuf;

use blocky_core::servers::{MOJANG_API, PAPER_API, Sources};
use clap::Parser;

#[derive(Parser)]
#[command(name = "blocky-server", version, about = "Blocky web panel")]
struct Args {
    #[arg(long, help = "Data directory [default: ~/.blocky]")]
    home: Option<PathBuf>,
    #[arg(long, default_value = "0.0.0.0")]
    host: String,
    #[arg(long, default_value_t = 8080)]
    port: u16,
    #[arg(
        long,
        help = "Java executable [default: $JAVA_HOME/bin/java, then java]"
    )]
    java: Option<PathBuf>,
    #[arg(long, default_value = PAPER_API)]
    paper_api: String,
    #[arg(long, default_value = MOJANG_API)]
    mojang_api: String,
}

#[tokio::main]
async fn main() -> std::process::ExitCode {
    let args = Args::parse();
    let Some(home) = args
        .home
        .or_else(|| std::env::home_dir().map(|dir| dir.join(".blocky")))
    else {
        eprintln!("error: cannot find the home directory, pass --home");
        return std::process::ExitCode::FAILURE;
    };
    let java = blocky_core::java::find(args.java);
    let sources = Sources {
        paper: args.paper_api,
        mojang: args.mojang_api,
    };
    match blocky_server::serve(home, java, sources, &args.host, args.port).await {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}
