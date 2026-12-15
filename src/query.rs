//! Asking the package manager questions and parsing its answers.

use crate::backend::{Backend, NameQuery};
use crate::{exec, table, Result};

/// A package from search results.
#[derive(Debug, PartialEq, Eq, Clone)]
pub struct Package {
    pub name: String,
    pub id: String,
    pub version: String,
    /// winget source or scoop bucket; empty if unknown.
    pub source: String,
}

/// A pending upgrade. Versions are empty when the backend does not say.
#[derive(Debug, PartialEq, Eq, Clone)]
pub struct Upgrade {
    pub id: String,
    pub from: String,
    pub to: String,
}

/// Rows of a winget table that are packages: footers such as
/// "3 upgrades available." have no single-word Id.
fn winget_rows(output: &str) -> Vec<Vec<String>> {
    table::fixed_width(output)
        .into_iter()
        .filter(|r| r.len() >= 3 && !r[1].is_empty() && !r[1].contains(' ') && !r[2].is_empty())
        .collect()
}

/// Parsed rows for the backend's output format.
fn rows(backend: Backend, output: &str) -> Vec<Vec<String>> {
    match backend {
        Backend::Winget => winget_rows(output),
        Backend::Scoop => table::words(output),
        Backend::Choco => table::pipe_separated(output),
    }
}

fn cell(row: &[String], i: usize) -> String {
    row.get(i).cloned().unwrap_or_default()
}

/// The id column: winget's second column, the first for scoop and choco.
fn id_of(backend: Backend, row: &[String]) -> String {
    match backend {
        Backend::Winget => cell(row, 1),
        _ => cell(row, 0),
    }
}

pub fn search(backend: Backend, terms: &[String]) -> Result<Vec<Package>> {
    let output = exec::capture(backend, &backend.names_command(NameQuery::Search, terms))?;
    Ok(parse_search(backend, &output))
}

fn parse_search(backend: Backend, output: &str) -> Vec<Package> {
    rows(backend, output)
        .into_iter()
        .map(|r| match backend {
            // Name, Id, Version, [Match], [Source]
            Backend::Winget => Package {
                name: cell(&r, 0),
                id: cell(&r, 1),
                version: cell(&r, 2),
                source: if r.len() >= 4 {
                    cell(&r, r.len() - 1)
                } else {
                    String::new()
                },
            },
            // Name, Version, Source (bucket), Binaries
            Backend::Scoop => Package {
                name: cell(&r, 0),
                id: cell(&r, 0),
                version: cell(&r, 1),
                source: cell(&r, 2),
            },
            // name|version
            Backend::Choco => Package {
                name: cell(&r, 0),
                id: cell(&r, 0),
                version: cell(&r, 1),
                source: String::new(),
            },
        })
        .filter(|p| !p.id.is_empty())
        .collect()
}

/// Bare package ids for `-Qq`, `-Quq` and `-Ssq`.
pub fn names(backend: Backend, query: NameQuery, args: &[String]) -> Result<Vec<String>> {
    let output = exec::capture(backend, &backend.names_command(query, args))?;
    Ok(rows(backend, &output)
        .iter()
        .map(|r| id_of(backend, r))
        .filter(|id| !id.is_empty())
        .collect())
}

pub fn upgrades(backend: Backend) -> Result<Vec<Upgrade>> {
    let mut cmd = backend.names_command(NameQuery::Upgradable, &[]);
    if backend == Backend::Winget {
        cmd.push("--include-unknown".into());
    }
    let output = exec::capture(backend, &cmd)?;
    Ok(parse_upgrades(backend, &output))
}

fn parse_upgrades(backend: Backend, output: &str) -> Vec<Upgrade> {
    rows(backend, output)
        .iter()
        .map(|r| match backend {
            // Name, Id, Version, Available, Source
            Backend::Winget => Upgrade {
                id: cell(r, 1),
                from: cell(r, 2),
                to: if r.len() >= 5 {
                    cell(r, 3)
                } else {
                    String::new()
                },
            },
            // scoop status: Name, Installed Version, Latest Version, ...
            // choco outdated -r: name|current|available|pinned
            _ => Upgrade {
                id: cell(r, 0),
                from: cell(r, 1),
                to: cell(r, 2),
            },
        })
        .filter(|u| !u.id.is_empty())
        .collect()
}

/// Configured sources (winget sources, scoop buckets, choco sources).
pub fn sources(backend: Backend) -> Result<Vec<String>> {
    let cmd: &[&str] = match backend {
        Backend::Winget => &["source", "list"],
        Backend::Scoop => &["bucket", "list"],
        Backend::Choco => &["source", "list", "-r"],
    };
    let args: Vec<String> = cmd.iter().map(|s| s.to_string()).collect();
    let output = exec::capture(backend, &args)?;
    let rows = match backend {
        Backend::Winget => table::fixed_width(&output),
        Backend::Scoop => table::words(&output),
        Backend::Choco => table::pipe_separated(&output),
    };
    Ok(rows
        .iter()
        .map(|r| cell(r, 0))
        .filter(|s| !s.is_empty())
        .collect())
}

/// The backend's version, as its first line of `--version` output.
pub fn version(backend: Backend) -> Result<String> {
    let output = exec::capture(backend, &["--version".to_string()])?;
    Ok(output
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("unknown")
        .to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn winget_search_rows() {
        let out = "Name   Id            Version Source\n-----------------------------------\nNeovim Neovim.Neovim 0.13.0  winget\n";
        assert_eq!(
            parse_search(Backend::Winget, out),
            [Package {
                name: "Neovim".into(),
                id: "Neovim.Neovim".into(),
                version: "0.13.0".into(),
                source: "winget".into()
            }]
        );
    }

    #[test]
    fn winget_upgrade_rows_skip_footer() {
        let out = "Name Id      Version Available Source\n-------------------------------------\nGit  Git.Git 2.56.1  2.56.2    winget\n1 upgrades available.\n";
        assert_eq!(
            parse_upgrades(Backend::Winget, out),
            [Upgrade {
                id: "Git.Git".into(),
                from: "2.56.1".into(),
                to: "2.56.2".into()
            }]
        );
    }

    #[test]
    fn scoop_and_choco_rows() {
        let scoop = "Name Installed Version Latest Version Missing Dependencies Info\n---- ----------------- -------------- -------------------- ----\ngit  2.45.0            2.46.0\n";
        assert_eq!(
            parse_upgrades(Backend::Scoop, scoop),
            [Upgrade {
                id: "git".into(),
                from: "2.45.0".into(),
                to: "2.46.0".into()
            }]
        );
        let choco = "nodejs|22.0.0|22.1.0|false\n";
        assert_eq!(parse_upgrades(Backend::Choco, choco)[0].to, "22.1.0");
        let search = "Results from local bucket...\n\nName   Version Source Binaries\n----   ------- ------ --------\nneovim 0.10.1  main   nvim.exe\n";
        assert_eq!(parse_search(Backend::Scoop, search)[0].source, "main");
    }
}
