use clap::Parser;

#[derive(Parser)]
#[command(name = "blocky", version, about = "Minecraft servers, made simple.")]
struct Cli {}

fn main() {
    Cli::parse();
}
