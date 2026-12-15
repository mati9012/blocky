use std::io::BufRead;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "-version") {
        let version = std::env::var("FAKE_JAVA_VERSION").unwrap_or_else(|_| "21.0.2".into());
        eprintln!("openjdk version \"{version}\" 2024-01-16");
        return ExitCode::SUCCESS;
    }
    println!("args: {}", args.join(" "));
    println!(
        "eula: {}",
        std::fs::read_to_string("eula.txt")
            .unwrap_or_default()
            .trim()
    );
    println!("Done (0.1s)! For help, type \"help\"");
    let mut frozen = false;
    for line in std::io::stdin().lock().lines() {
        match line.unwrap().as_str() {
            "stop" => {
                println!("Stopping the server");
                if !frozen {
                    return ExitCode::SUCCESS;
                }
            }
            "freeze" => frozen = true,
            "crash" => return ExitCode::from(3),
            command => println!("command: {command}"),
        }
    }
    ExitCode::SUCCESS
}
