use std::io::{Read, Write};
use std::path::Path;

fn main() {
    let mut args = std::env::args();
    let program = args.next().unwrap();
    let name = Path::new(&program)
        .file_stem()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let args: Vec<String> = args.collect();
    let mut line = format!("{name} {}\n", args.join(" "));
    if args.first().is_some_and(|first| first == "tee") {
        std::io::stdin().read_to_string(&mut line).unwrap();
    }
    print!("{line}");
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(std::env::var("FAKE_SYSTEM_LOG").unwrap())
        .unwrap()
        .write_all(line.as_bytes())
        .unwrap();
}
