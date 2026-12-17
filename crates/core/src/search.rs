use std::path::Path;

use serde::Serialize;

use crate::plugins;
use crate::servers::{self, Error};

const LIMIT: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Server,
    Plugin,
    Folder,
    File,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Hit {
    pub kind: Kind,
    pub server: String,
    pub path: String,
}

struct Search<'a> {
    query: String,
    server: &'a str,
    plugins: bool,
    hits: Vec<Hit>,
}

impl Search<'_> {
    fn matches(&self, name: &str) -> bool {
        name.to_lowercase().contains(&self.query)
    }

    fn push(&mut self, kind: Kind, path: &str) {
        self.hits.push(Hit {
            kind,
            server: self.server.to_string(),
            path: path.to_string(),
        });
    }

    fn walk(&mut self, folder: &Path, prefix: &str) -> Result<(), Error> {
        if self.hits.len() >= LIMIT || folder.join("level.dat").is_file() {
            return Ok(());
        }
        let Ok(entries) = std::fs::read_dir(folder) else {
            return Ok(());
        };
        let mut entries: Vec<_> = entries.flatten().collect();
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let kind = entry.file_type()?;
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if kind.is_symlink() {
                continue;
            }
            let path = if prefix.is_empty() {
                name.clone()
            } else {
                format!("{prefix}/{name}")
            };
            let plugin = self.plugins
                && prefix == "plugins"
                && kind.is_file()
                && (name.ends_with(".jar") || name.ends_with(".jar.disabled"));
            if !plugin && self.matches(&name) {
                self.push(
                    if kind.is_dir() {
                        Kind::Folder
                    } else {
                        Kind::File
                    },
                    &path,
                );
            }
            if kind.is_dir() {
                self.walk(&entry.path(), &path)?;
            }
        }
        Ok(())
    }
}

pub fn find(home: &Path, query: &str) -> Result<Vec<Hit>, Error> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let servers = servers::list(home)?;
    let mut hits = Vec::new();
    for pass in [Kind::Server, Kind::Plugin, Kind::File] {
        for server in &servers {
            let mut search = Search {
                query: query.clone(),
                server: &server.name,
                plugins: plugins::supported(server.server_type),
                hits,
            };
            match pass {
                Kind::Server if search.matches(&server.name) => search.push(Kind::Server, ""),
                Kind::Plugin if search.plugins => {
                    for plugin in plugins::list(home, &server.name)? {
                        if search.matches(&plugin.name) {
                            search.push(Kind::Plugin, &plugin.name);
                        }
                    }
                }
                Kind::File => search.walk(&server.directory.join("server"), "")?,
                _ => {}
            }
            hits = search.hits;
        }
    }
    hits.truncate(LIMIT);
    Ok(hits)
}
