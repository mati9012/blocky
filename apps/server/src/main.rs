use std::path::PathBuf;

use blocky_core::servers::Sources;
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
    #[arg(
        long,
        requires = "key",
        help = "PEM certificate chain; serves the panel over HTTPS"
    )]
    cert: Option<PathBuf>,
    #[arg(long, requires = "cert", help = "PEM private key for --cert")]
    key: Option<PathBuf>,
    #[arg(
        long,
        hide = true,
        help = "Base URL that replaces every download API, for tests"
    )]
    api: Option<String>,
    #[arg(
        long,
        help = "Trust X-Forwarded-For, -Proto and -Host from a reverse proxy on this computer"
    )]
    behind_proxy: bool,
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
    let sources = args.api.as_deref().map(Sources::at).unwrap_or_default();
    let tls = args
        .cert
        .zip(args.key)
        .map(|(cert, key)| blocky_server::Tls { cert, key });
    match blocky_server::serve(
        home,
        java,
        sources,
        &args.host,
        args.port,
        tls,
        args.behind_proxy,
    )
    .await
    {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}
