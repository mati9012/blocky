use std::path::{Path, PathBuf};
use std::process::Command;

use crate::servers::Error;

pub fn find(explicit: Option<PathBuf>) -> PathBuf {
    let executable = format!("java{}", std::env::consts::EXE_SUFFIX);
    explicit
        .or_else(|| {
            std::env::var_os("JAVA_HOME").map(|home| Path::new(&home).join("bin").join(&executable))
        })
        .unwrap_or_else(|| PathBuf::from("java"))
}

pub fn version(java: &Path) -> Result<u32, Error> {
    let output = Command::new(java)
        .arg("-version")
        .output()
        .map_err(|_| Error::JavaNotFound(java.to_path_buf()))?;
    let text = String::from_utf8_lossy(&output.stderr);
    let quoted = text.split('"').nth(1).unwrap_or_default();
    let mut parts = quoted.split(['.', '_', '-', '+']);
    let first = parts.next().unwrap_or_default();
    let major = if first == "1" {
        parts.next()
    } else {
        Some(first)
    };
    major
        .and_then(|major| major.parse().ok())
        .ok_or(Error::JavaNotFound(java.to_path_buf()))
}

pub fn required(minecraft: &str) -> u32 {
    let numbers: Vec<u32> = minecraft
        .split('.')
        .map_while(|part| part.parse().ok())
        .collect();
    match numbers[..] {
        [major, ..] if major >= 26 => 25,
        [1, minor, patch, ..] if minor > 20 || (minor == 20 && patch >= 5) => 21,
        [1, minor, ..] if minor >= 21 => 21,
        [1, minor, ..] if minor >= 18 => 17,
        [1, 17, ..] => 16,
        [1, ..] => 8,
        _ => 21,
    }
}

#[cfg(test)]
mod tests {
    use super::required;

    #[test]
    fn maps_minecraft_versions_to_java() {
        for (minecraft, java) in [
            ("1.16.5", 8),
            ("1.17.1", 16),
            ("1.18", 17),
            ("1.20.4", 17),
            ("1.20.5", 21),
            ("1.21", 21),
            ("1.21.4", 21),
            ("26.1", 25),
            ("24w14a", 21),
        ] {
            assert_eq!(required(minecraft), java, "{minecraft}");
        }
    }
}
