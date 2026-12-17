use std::path::Path;

use serde::Deserialize;

use crate::servers::{Error, load};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Kick,
    Ban,
    Pardon,
    Op,
    Deop,
    Allow,
    Disallow,
}

impl Action {
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "kick" => Self::Kick,
            "ban" => Self::Ban,
            "pardon" => Self::Pardon,
            "op" => Self::Op,
            "deop" => Self::Deop,
            "whitelist-add" => Self::Allow,
            "whitelist-remove" => Self::Disallow,
            _ => return None,
        })
    }

    pub fn command(self, player: &str) -> Result<String, Error> {
        let valid = (1..=16).contains(&player.len())
            && player
                .chars()
                .all(|letter| letter.is_ascii_alphanumeric() || letter == '_');
        if !valid {
            return Err(Error::InvalidPlayer(player.to_string()));
        }
        let verb = match self {
            Self::Kick => "kick",
            Self::Ban => "ban",
            Self::Pardon => "pardon",
            Self::Op => "op",
            Self::Deop => "deop",
            Self::Allow => "whitelist add",
            Self::Disallow => "whitelist remove",
        };
        Ok(format!("{verb} {player}"))
    }
}

#[derive(Deserialize)]
struct Listed {
    name: String,
}

pub fn whitelist(home: &Path, server: &str) -> Result<Vec<String>, Error> {
    let file = load(home, server)?.directory.join("server/whitelist.json");
    let Ok(text) = std::fs::read(file) else {
        return Ok(Vec::new());
    };
    let listed: Vec<Listed> = serde_json::from_slice(&text)?;
    Ok(listed.into_iter().map(|entry| entry.name).collect())
}

#[cfg(test)]
mod tests {
    use super::Action;

    #[test]
    fn builds_console_commands_for_valid_names_only() {
        assert_eq!(Action::Kick.command("Steve_1").unwrap(), "kick Steve_1");
        assert_eq!(
            Action::parse("whitelist-add")
                .unwrap()
                .command("Alex")
                .unwrap(),
            "whitelist add Alex"
        );
        assert!(Action::Op.command("Alex; stop").is_err());
        assert!(Action::Op.command("").is_err());
        assert!(Action::Op.command("SeventeenLetters1").is_err());
        assert_eq!(Action::parse("restart"), None);
    }
}
