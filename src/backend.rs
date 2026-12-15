//! The package managers ray can drive, and how each spells a task.

use crate::{RayError, Result};

/// A package manager ray translates to. Chosen with `--backend <name>` or the
/// `RAY_BACKEND` environment variable; winget by default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Backend {
    #[default]
    Winget,
    Scoop,
    Choco,
}

/// Something to do, independent of the package manager. `args` are the user's
/// arguments for that task: package names, search terms and options.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Task {
    Refresh,
    UpgradeAll { args: Vec<String> },
    Install { args: Vec<String> },
    Remove { args: Vec<String>, purge: bool },
    Search { args: Vec<String> },
    Info { args: Vec<String> },
    Download { args: Vec<String> },
    List { args: Vec<String> },
    ListUpgradable { args: Vec<String> },
}

impl Task {
    /// Tasks that are meaningless without a package name or search term.
    pub fn needs_target(&self) -> Option<&'static str> {
        match self {
            Task::Install { args } if args.is_empty() => Some("install"),
            Task::Remove { args, .. } if args.is_empty() => Some("remove"),
            Task::Search { args } if args.is_empty() => Some("search"),
            Task::Info { args } if args.is_empty() => Some("show"),
            Task::Download { args } if args.is_empty() => Some("download"),
            _ => None,
        }
    }
}

/// Which names `-Qq`, `-Quq` and `-Ssq` print.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameQuery {
    Installed,
    Upgradable,
    Search,
}

impl Backend {
    pub fn from_name(name: &str) -> Result<Backend> {
        match name.to_ascii_lowercase().as_str() {
            "winget" => Ok(Backend::Winget),
            "scoop" => Ok(Backend::Scoop),
            "choco" | "chocolatey" => Ok(Backend::Choco),
            _ => Err(RayError::InvalidArguments(format!(
                "unknown backend '{name}': use winget, scoop or choco"
            ))),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Backend::Winget => "winget",
            Backend::Scoop => "scoop",
            Backend::Choco => "choco",
        }
    }

    /// The program to start. Scoop is a PowerShell script behind a `.cmd` shim,
    /// which `CreateProcess` only finds with its extension.
    pub fn program(self) -> &'static str {
        match self {
            Backend::Winget => "winget",
            Backend::Scoop => "scoop.cmd",
            Backend::Choco => "choco",
        }
    }

    /// Where to get the backend when it is missing.
    pub fn install_hint(self) -> &'static str {
        match self {
            Backend::Winget => {
                "Install \"App Installer\" from the Microsoft Store: https://apps.microsoft.com/detail/9NBLGGH4NNS1"
            }
            Backend::Scoop => "See https://scoop.sh",
            Backend::Choco => "See https://chocolatey.org/install",
        }
    }

    /// The command line for `task`, or `None` if the backend has nothing to do
    /// for it (choco has no source cache to refresh).
    pub fn command(self, task: &Task) -> Result<Option<Vec<String>>> {
        use Backend::*;
        let (base, args): (&[&str], &[String]) = match (self, task) {
            (Winget, Task::Refresh) => (&["source", "update"], &[]),
            (Scoop, Task::Refresh) => (&["update"], &[]),
            (Choco, Task::Refresh) => return Ok(None),

            (Winget, Task::UpgradeAll { args }) => {
                (&["upgrade", "--all", "--include-unknown"], args)
            }
            (Scoop, Task::UpgradeAll { args }) => (&["update", "*"], args),
            (Choco, Task::UpgradeAll { args }) => (&["upgrade", "all"], args),

            (_, Task::Install { args }) => (&["install"], args),

            (Winget, Task::Remove { args, purge: true }) => (&["uninstall", "--purge"], args),
            (Scoop, Task::Remove { args, purge: true }) => (&["uninstall", "--purge"], args),
            (_, Task::Remove { args, .. }) => (&["uninstall"], args),

            (_, Task::Search { args }) => (&["search"], args),

            (Winget, Task::Info { args }) => (&["show"], args),
            (_, Task::Info { args }) => (&["info"], args),

            (Choco, Task::Download { .. }) => {
                return Err(RayError::Unsupported(
                    "-Sw: 'choco download' needs a licensed Chocolatey edition".into(),
                ))
            }
            (_, Task::Download { args }) => (&["download"], args),

            (_, Task::List { args }) => (&["list"], args),

            (Winget, Task::ListUpgradable { args }) => (&["list", "--upgrade-available"], args),
            (Scoop, Task::ListUpgradable { args }) => (&["status"], args),
            (Choco, Task::ListUpgradable { args }) => (&["outdated"], args),
        };
        let mut cmd: Vec<String> = base.iter().map(|s| s.to_string()).collect();
        cmd.extend(args.iter().cloned());
        Ok(Some(cmd))
    }

    /// The backend's equivalent of pacman's `--noconfirm` for a command.
    pub fn noconfirm_options(self, command: &[String]) -> &'static [&'static str] {
        let sub = command.first().map(String::as_str).unwrap_or("");
        match self {
            Backend::Winget => match sub {
                "install" | "upgrade" => &[
                    "--accept-package-agreements",
                    "--accept-source-agreements",
                    "--disable-interactivity",
                ],
                "source" => &["--disable-interactivity"],
                _ => &["--accept-source-agreements", "--disable-interactivity"],
            },
            Backend::Choco => match sub {
                "install" | "upgrade" | "uninstall" => &["-y"],
                _ => &[],
            },
            // scoop does not prompt.
            Backend::Scoop => &[],
        }
    }

    /// The command whose output lists names for `-Qq`, `-Quq` or `-Ssq`.
    pub fn names_command(self, query: NameQuery, args: &[String]) -> Vec<String> {
        let base: &[&str] = match (self, query) {
            (Backend::Winget, NameQuery::Installed) => &["list"],
            (Backend::Winget, NameQuery::Upgradable) => &["list", "--upgrade-available"],
            (Backend::Winget, NameQuery::Search) => &["search"],
            (Backend::Scoop, NameQuery::Installed) => &["list"],
            (Backend::Scoop, NameQuery::Upgradable) => &["status"],
            (Backend::Scoop, NameQuery::Search) => &["search"],
            // choco's -r gives machine-readable name|version lines.
            (Backend::Choco, NameQuery::Installed) => &["list", "-r"],
            (Backend::Choco, NameQuery::Upgradable) => &["outdated", "-r"],
            (Backend::Choco, NameQuery::Search) => &["search", "-r"],
        };
        let mut cmd: Vec<String> = base.iter().map(|s| s.to_string()).collect();
        cmd.extend(args.iter().cloned());
        if self == Backend::Winget {
            cmd.push("--accept-source-agreements".into());
        }
        cmd
    }

    /// The command that installs exactly `id` as picked from search results.
    pub fn install_exact(self, id: &str, source: &str) -> Vec<String> {
        let mut cmd = vec!["install".to_string()];
        match self {
            Backend::Winget => {
                cmd.extend(["--id".into(), id.into(), "--exact".into()]);
                if !source.is_empty() {
                    cmd.extend(["--source".into(), source.into()]);
                }
            }
            // scoop takes bucket/app to pin the bucket.
            Backend::Scoop if !source.is_empty() => cmd.push(format!("{source}/{id}")),
            _ => cmd.push(id.into()),
        }
        cmd
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmd(b: Backend, t: Task) -> String {
        b.command(&t).unwrap().unwrap().join(" ")
    }

    fn v(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn scoop_and_choco_spellings() {
        assert_eq!(cmd(Backend::Scoop, Task::Refresh), "update");
        assert_eq!(
            cmd(Backend::Scoop, Task::UpgradeAll { args: vec![] }),
            "update *"
        );
        assert_eq!(
            cmd(Backend::Choco, Task::UpgradeAll { args: vec![] }),
            "upgrade all"
        );
        assert_eq!(Backend::Choco.command(&Task::Refresh).unwrap(), None);
        assert_eq!(
            cmd(
                Backend::Scoop,
                Task::Remove {
                    args: v("git"),
                    purge: true
                }
            ),
            "uninstall --purge git"
        );
        assert_eq!(
            cmd(
                Backend::Choco,
                Task::Remove {
                    args: v("git"),
                    purge: true
                }
            ),
            "uninstall git"
        );
        assert_eq!(
            cmd(Backend::Choco, Task::ListUpgradable { args: vec![] }),
            "outdated"
        );
        assert_eq!(
            cmd(Backend::Scoop, Task::ListUpgradable { args: vec![] }),
            "status"
        );
        assert_eq!(
            cmd(Backend::Scoop, Task::Info { args: v("git") }),
            "info git"
        );
        assert!(Backend::Choco
            .command(&Task::Download { args: v("git") })
            .is_err());
    }

    #[test]
    fn exact_installs() {
        assert_eq!(
            Backend::Winget.install_exact("Git.Git", "winget").join(" "),
            "install --id Git.Git --exact --source winget"
        );
        assert_eq!(
            Backend::Scoop.install_exact("git", "main").join(" "),
            "install main/git"
        );
        assert_eq!(
            Backend::Choco.install_exact("git", "").join(" "),
            "install git"
        );
    }

    #[test]
    fn backend_names() {
        assert_eq!(Backend::from_name("Chocolatey").unwrap(), Backend::Choco);
        assert!(Backend::from_name("apt").is_err());
    }
}
