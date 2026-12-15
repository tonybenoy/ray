//! Translate a ray command line into what to do, without running anything.
//!
//! Everything here is pure, so the whole pacman -> package manager mapping is
//! unit-tested.

use crate::backend::{Backend, NameQuery, Task};
use crate::{RayError, Result};

/// What `ray` should do for a given command line.
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Help,
    /// ray's version, and the backend's (like `yay -V` shows libalpm's).
    Version {
        backend: Backend,
    },
    SelfUpdate,
    /// Print a shell completion script.
    Completions {
        shell: String,
    },
    /// Internal, called by the completion script: complete `line` at `position`.
    Complete {
        position: usize,
        line: String,
    },
    /// yay-style: search, list numbered results, install the picks.
    Interactive {
        backend: Backend,
        terms: Vec<String>,
        dry_run: bool,
    },
    /// Run these steps in order, stopping at the first failure.
    Run {
        backend: Backend,
        steps: Vec<Step>,
        dry_run: bool,
    },
    /// `-Qq` and friends: print bare package names, one per line.
    Names {
        backend: Backend,
        query: NameQuery,
        args: Vec<String>,
        dry_run: bool,
    },
    /// `-Ps`: package statistics.
    Stats {
        backend: Backend,
    },
    /// `-Qo`: which package owns these files.
    Owns {
        paths: Vec<String>,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    /// Run the backend with these arguments.
    Exec(Vec<String>),
    /// Show the pending upgrades and ask before the next step (pacman's
    /// "Proceed with installation? [Y/n]").
    ConfirmUpgrade,
}

/// winget options that take a value, so the value is not mistaken for a package
/// name when several packages are given (`ray -S a b --scope user`).
const VALUE_OPTIONS: &[&str] = &[
    "-q",
    "--query",
    "-m",
    "--manifest",
    "--id",
    "--name",
    "--moniker",
    "--tag",
    "--cmd",
    "--command",
    "--product-code",
    "-v",
    "--version",
    "-s",
    "--source",
    "--scope",
    "-a",
    "--architecture",
    "--installer-type",
    "-l",
    "--location",
    "-o",
    "--log",
    "--locale",
    "--override",
    "--custom",
    "--header",
    "--authentication-mode",
    "--authentication-account",
    "--proxy",
    "--output-locale",
    "-n",
    "--count",
    "-d",
    "--download-directory",
];

/// Parse ray's arguments (program name excluded) into an [`Action`].
/// `env_backend` is the value of `RAY_BACKEND`, if set.
pub fn plan(args: &[String], env_backend: Option<&str>) -> Result<Action> {
    if args.first().map(String::as_str) == Some("__complete") {
        let position = args
            .get(1)
            .and_then(|p| p.parse().ok())
            .ok_or_else(|| RayError::InvalidArguments("__complete <position> <line>".into()))?;
        return Ok(Action::Complete {
            position,
            line: args.get(2..).unwrap_or_default().join(" "),
        });
    }

    let globals = Globals::strip(args, env_backend)?;
    let (args, dry_run, backend) = (globals.args, globals.dry_run, globals.backend);

    let Some(first) = args.first() else {
        // `ray` alone upgrades everything, like `yay`.
        return Ok(Action::Run {
            backend,
            steps: steps(backend, vec![Task::UpgradeAll { args: vec![] }], false)?,
            dry_run,
        });
    };
    match first.as_str() {
        "-h" | "--help" => return Ok(Action::Help),
        // pacman's -V; -v too, since winget, scoop and choco spell it that way.
        "-V" | "-v" | "--version" => return Ok(Action::Version { backend }),
        "--self-update" | "self-update" => return Ok(Action::SelfUpdate),
        "--completions" => {
            return Ok(Action::Completions {
                shell: args.get(1).cloned().unwrap_or_else(|| "powershell".into()),
            })
        }
        _ => {}
    }

    match Operation::parse(&args)? {
        Some((op, used)) => op.action(backend, &args[used..], dry_run),
        None if backend.is_passthrough(first) => Ok(Action::Run {
            backend,
            // Not a pacman operation: hand the command line to the backend untouched.
            steps: vec![Step::Exec(args.clone())],
            dry_run,
        }),
        // Like yay: a bare search term searches and offers to install.
        None => Ok(Action::Interactive {
            backend,
            terms: args,
            dry_run,
        }),
    }
}

/// ray's own options, which may appear anywhere and are removed before mapping.
struct Globals {
    args: Vec<String>,
    dry_run: bool,
    backend: Backend,
}

impl Globals {
    fn strip(args: &[String], env_backend: Option<&str>) -> Result<Globals> {
        let mut out = Vec::new();
        let mut dry_run = false;
        let mut backend = match env_backend.filter(|b| !b.is_empty()) {
            Some(name) => Backend::from_name(name)?,
            None => Backend::default(),
        };
        let mut iter = args.iter();
        while let Some(arg) = iter.next() {
            if arg == "--dry-run" {
                dry_run = true;
            } else if arg == "--backend" {
                let name = iter.next().ok_or_else(|| {
                    RayError::InvalidArguments("--backend needs winget, scoop or choco".into())
                })?;
                backend = Backend::from_name(name)?;
            } else if let Some(name) = arg.strip_prefix("--backend=") {
                backend = Backend::from_name(name)?;
            } else {
                out.push(arg.clone());
            }
        }
        Ok(Globals {
            args: out,
            dry_run,
            backend,
        })
    }
}

impl Backend {
    /// Whether `arg` (the first argument) goes straight to the backend: one of
    /// its commands, or an option of its own such as `winget --info`.
    fn is_passthrough(self, arg: &str) -> bool {
        if arg.starts_with('-') {
            return true;
        }
        let commands: &[&str] = match self {
            Backend::Winget => &[
                "install",
                "add",
                "show",
                "view",
                "source",
                "search",
                "find",
                "list",
                "ls",
                "upgrade",
                "update",
                "uninstall",
                "remove",
                "rm",
                "hash",
                "validate",
                "settings",
                "config",
                "features",
                "export",
                "import",
                "pin",
                "configure",
                "configuration",
                "dsc",
                "download",
                "repair",
                "fix",
                "dscv3",
                "mcp",
            ],
            Backend::Scoop => &[
                "alias",
                "bucket",
                "cache",
                "cat",
                "checkup",
                "cleanup",
                "config",
                "create",
                "depends",
                "download",
                "export",
                "help",
                "hold",
                "home",
                "import",
                "info",
                "install",
                "list",
                "prefix",
                "reset",
                "search",
                "shim",
                "status",
                "unhold",
                "uninstall",
                "update",
                "virustotal",
                "which",
            ],
            Backend::Choco => &[
                "apikey",
                "cache",
                "config",
                "export",
                "feature",
                "find",
                "help",
                "info",
                "install",
                "license",
                "list",
                "outdated",
                "pack",
                "pin",
                "push",
                "rule",
                "search",
                "source",
                "support",
                "template",
                "uninstall",
                "upgrade",
            ],
        };
        commands.contains(&arg)
    }
}

/// A pacman operation such as `-Syu`: one upper-case operation letter and any
/// number of lower-case modifiers, in any order (`-Syu` == `-Suy`).
///
/// As in pacman, modifiers may also follow as separate words or long options
/// (`-S -y -u`, `--sync --refresh --sysupgrade`), before the first package name.
/// Put the package manager's own short options (`-e`, `-i`, ...) after it.
#[derive(Debug, Default)]
struct Operation {
    op: char,
    refresh: u8, // number of `y`s
    sysupgrade: bool,
    search: bool,
    info: bool,
    nosave: bool,
    download: bool,
    quiet: bool,
    owns: bool,
    noconfirm: bool,
}

/// Modifiers each operation accepts. Some have no counterpart and are accepted
/// as no-ops so muscle memory works: `-Rs` (no dependency tracking) and `-Qe`
/// (everything installed counts as explicit).
fn is_modifier(op: char, m: char) -> bool {
    matches!(
        (op, m),
        ('S', 'y' | 'u' | 's' | 'i' | 'w' | 'q')
            | ('R', 'n' | 's')
            | ('Q', 'u' | 's' | 'i' | 'e' | 'q' | 'o')
            | ('P', 's')
    )
}

impl Operation {
    /// Parse the operation at the start of `args`. Returns it with the number
    /// of arguments it used, `Ok(None)` if `args` does not start with a pacman
    /// operation, or an error if it does but uses something ray cannot map.
    fn parse(args: &[String]) -> Result<Option<(Operation, usize)>> {
        let first = args[0].as_str();
        let mut parsed = Operation::default();

        if let Some(long) = first.strip_prefix("--") {
            parsed.op = match long {
                "sync" => 'S',
                "remove" => 'R',
                "query" => 'Q',
                "show" => 'P',
                _ => return Ok(None),
            };
        } else if let Some(short) = first.strip_prefix('-') {
            let mut chars = short.chars();
            match chars.next() {
                Some(c @ ('S' | 'R' | 'Q' | 'P')) => {
                    parsed.op = c;
                    for m in chars {
                        parsed.modifier(m, first)?;
                    }
                }
                // pacman operations with no winget counterpart: say so rather
                // than handing winget an option it would reject confusingly.
                Some(c @ ('U' | 'F' | 'D' | 'T')) => {
                    let why = match c {
                        'U' => "there are no local package files to install",
                        'F' => "there is no file database",
                        'D' => "there is no package database to edit",
                        _ => "there is no dependency tracking",
                    };
                    return Err(RayError::Unsupported(format!(
                        "'{first}' is not supported: {why} on Windows"
                    )));
                }
                Some(c @ ('s' | 'r' | 'q')) if short.chars().all(|m| "syuirnqewo".contains(m)) => {
                    let upper: String = c.to_ascii_uppercase().to_string() + &short[1..];
                    return Err(RayError::InvalidArguments(format!(
                        "'{first}' is not a pacman operation (they are case-sensitive): did you mean -{upper}?"
                    )));
                }
                _ => return Ok(None),
            }
        } else {
            return Ok(None);
        }

        // Modifiers given as separate words, up to the first package name.
        let mut used = 1;
        for arg in &args[1..] {
            let a = arg.as_str();
            let long = match (parsed.op, a) {
                (_, "--noconfirm") => {
                    parsed.noconfirm = true;
                    None
                }
                ('S', "--needed") => None, // installs already skip installed packages
                ('S', "--refresh") => Some('y'),
                ('S', "--downloadonly") => Some('w'),
                ('S' | 'Q', "--sysupgrade" | "--upgrades") => Some('u'),
                ('S' | 'Q', "--search") => Some('s'),
                ('S' | 'Q', "--info") => Some('i'),
                ('S' | 'Q', "--quiet") => Some('q'),
                ('Q', "--explicit") => Some('e'),
                ('Q', "--owns") => Some('o'),
                ('R', "--nosave") => Some('n'),
                ('R', "--recursive") => Some('s'),
                ('P', "--stats") => Some('s'),
                _ => match a.strip_prefix('-') {
                    Some(m)
                        if !m.is_empty()
                            && !m.starts_with('-')
                            && m.chars().all(|c| is_modifier(parsed.op, c)) =>
                    {
                        for c in m.chars() {
                            parsed.modifier(c, a)?;
                        }
                        None
                    }
                    _ => break,
                },
            };
            if let Some(m) = long {
                parsed.modifier(m, a)?;
            }
            used += 1;
        }

        let modes = [
            parsed.sysupgrade,
            parsed.search && parsed.op != 'P',
            parsed.info,
            parsed.download,
            parsed.owns,
        ]
        .iter()
        .filter(|b| **b)
        .count();
        if modes > 1 {
            return Err(RayError::InvalidArguments(format!(
                "'{}': combine at most one of u, s, i, w and o",
                args[..used].join(" ")
            )));
        }
        Ok(Some((parsed, used)))
    }

    fn modifier(&mut self, m: char, arg: &str) -> Result<()> {
        if !is_modifier(self.op, m) {
            return Err(RayError::InvalidArguments(format!(
                "'{arg}': modifier '{m}' is not supported for -{}",
                self.op
            )));
        }
        match m {
            'y' => self.refresh = self.refresh.saturating_add(1),
            'u' => self.sysupgrade = true,
            's' if self.op != 'R' => self.search = true,
            'i' => self.info = true,
            'n' => self.nosave = true,
            'w' => self.download = true,
            'q' => self.quiet = true,
            'o' => self.owns = true,
            _ => {} // accepted no-ops: -Rs, -Qe
        }
        Ok(())
    }

    fn action(&self, backend: Backend, rest: &[String], dry_run: bool) -> Result<Action> {
        let noconfirm = self.noconfirm || rest.iter().any(|a| a == "--noconfirm");
        let rest: Vec<String> = rest
            .iter()
            .filter(|a| *a != "--noconfirm")
            .cloned()
            .collect();

        if self.op == 'P' {
            return if self.search {
                Ok(Action::Stats { backend })
            } else {
                Err(RayError::InvalidArguments(
                    "-P: did you mean -Ps (stats)?".into(),
                ))
            };
        }
        if self.owns {
            if rest.is_empty() {
                return Err(RayError::InvalidArguments("-Qo needs a file path".into()));
            }
            return Ok(Action::Owns { paths: rest });
        }
        if self.quiet {
            let query = match self.op {
                'S' if self.search && !rest.is_empty() => NameQuery::Search,
                'S' if self.search => {
                    return Err(RayError::InvalidArguments(
                        "-Ssq needs a search term".into(),
                    ))
                }
                'Q' if self.info => {
                    return Err(RayError::InvalidArguments("-Qiq is not supported".into()))
                }
                'Q' if self.sysupgrade => NameQuery::Upgradable,
                'Q' => NameQuery::Installed,
                _ => {
                    return Err(RayError::InvalidArguments(
                        "q goes with -Q, -Qs, -Qu or -Ss".into(),
                    ))
                }
            };
            return Ok(Action::Names {
                backend,
                query,
                args: rest,
                dry_run,
            });
        }

        let (targets, options) = split_targets(&rest);
        let each = |make: &dyn Fn(Vec<String>) -> Task| -> Vec<Task> {
            per_target(&rest, &targets, &options)
                .into_iter()
                .map(make)
                .collect()
        };
        let tasks = match self.op {
            'S' if self.search => vec![Task::Search { args: rest.clone() }],
            'S' if self.info => each(&|args| Task::Info { args }),
            'S' if self.download => each(&|args| Task::Download { args }),
            'S' if self.sysupgrade || self.refresh > 0 => {
                let mut tasks = Vec::new();
                // winget and scoop refresh stale sources on their own, so only
                // force it for `-Sy` alone (an explicit refresh) or a doubled `-Syy`.
                if self.refresh >= 2 || (self.refresh == 1 && !self.sysupgrade) {
                    tasks.push(Task::Refresh);
                }
                if self.sysupgrade {
                    tasks.push(Task::UpgradeAll {
                        args: options.clone(),
                    });
                }
                // Like pacman, `-Syu foo` also installs foo once the system is up to date.
                if !targets.is_empty() {
                    tasks.extend(each(&|args| Task::Install { args }));
                }
                tasks
            }
            'S' => each(&|args| Task::Install { args }),
            'R' => {
                let purge = self.nosave;
                each(&|args| Task::Remove { args, purge })
            }
            'Q' if self.info => each(&|args| Task::Info { args }),
            'Q' if self.sysupgrade => vec![Task::ListUpgradable { args: rest.clone() }],
            'Q' => vec![Task::List { args: rest.clone() }],
            _ => unreachable!("parse only yields S, R, Q or P"),
        };
        Ok(Action::Run {
            backend,
            steps: steps(backend, tasks, noconfirm)?,
            dry_run,
        })
    }
}

/// Turn tasks into backend command lines, with a confirmation before a full
/// upgrade unless `--noconfirm` was given.
fn steps(backend: Backend, tasks: Vec<Task>, noconfirm: bool) -> Result<Vec<Step>> {
    let mut steps = Vec::new();
    for task in &tasks {
        if let Some(what) = task.needs_target() {
            return Err(RayError::InvalidArguments(format!(
                "{what} needs a package name or search term"
            )));
        }
        if matches!(task, Task::UpgradeAll { .. }) && !noconfirm {
            steps.push(Step::ConfirmUpgrade);
        }
        if let Some(mut cmd) = backend.command(task)? {
            if noconfirm {
                let extra = backend.noconfirm_options(&cmd);
                cmd.extend(extra.iter().map(|s| s.to_string()));
            }
            steps.push(Step::Exec(cmd));
        }
    }
    Ok(steps)
}

/// Split arguments into package names and options (with their values).
fn split_targets(args: &[String]) -> (Vec<String>, Vec<String>) {
    let mut targets = Vec::new();
    let mut options = Vec::new();
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg.starts_with('-') {
            options.push(arg.clone());
            if VALUE_OPTIONS.contains(&arg.as_str()) {
                if let Some(value) = iter.next() {
                    options.push(value.clone());
                }
            }
        } else {
            targets.push(arg.clone());
        }
    }
    (targets, options)
}

/// The arguments for one task per package, since winget acts on one package at
/// a time. With one package (or none) the user's arguments go through untouched
/// and in order, so nothing depends on [`VALUE_OPTIONS`] being complete.
fn per_target(rest: &[String], targets: &[String], options: &[String]) -> Vec<Vec<String>> {
    if targets.len() <= 1 {
        return vec![rest.to_vec()];
    }
    targets
        .iter()
        .map(|t| {
            let mut args = vec![t.clone()];
            args.extend(options.iter().cloned());
            args
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &str) -> Vec<String> {
        line.split_whitespace().map(String::from).collect()
    }

    /// Steps as strings; a confirmation shows as "<confirm>".
    fn steps_of(line: &str) -> Result<Vec<String>> {
        match plan(&args(line), None)? {
            Action::Run { steps, .. } => Ok(steps
                .iter()
                .map(|s| match s {
                    Step::Exec(a) => a.join(" "),
                    Step::ConfirmUpgrade => "<confirm>".into(),
                })
                .collect()),
            other => panic!("expected Run, got {other:?}"),
        }
    }

    /// Commands only, ignoring confirmations.
    fn ok(line: &str) -> Vec<String> {
        let mut s = steps_of(line).unwrap_or_else(|e| panic!("{line}: {e}"));
        s.retain(|s| s != "<confirm>");
        s
    }

    fn run(line: &str) -> Result<Vec<String>> {
        steps_of(line)
    }

    #[test]
    fn bare_ray_upgrades_like_yay() {
        assert_eq!(
            steps_of("").unwrap(),
            ["<confirm>", "upgrade --all --include-unknown"]
        );
    }

    #[test]
    fn upgrades_confirm_unless_noconfirm() {
        assert_eq!(
            steps_of("-Syyu").unwrap(),
            [
                "source update",
                "<confirm>",
                "upgrade --all --include-unknown"
            ]
        );
        assert!(!steps_of("-Syu --noconfirm")
            .unwrap()
            .contains(&"<confirm>".into()));
        assert!(!steps_of("-S --noconfirm -yu")
            .unwrap()
            .contains(&"<confirm>".into()));
    }

    #[test]
    fn bare_term_is_interactive_like_yay() {
        assert_eq!(
            plan(&args("fire fox"), None).unwrap(),
            Action::Interactive {
                backend: Backend::Winget,
                terms: args("fire fox"),
                dry_run: false
            }
        );
    }

    #[test]
    fn separate_and_long_modifiers() {
        let up = "upgrade --all --include-unknown";
        assert_eq!(ok("-S -y -u"), [up]);
        assert_eq!(ok("-S -yu"), [up]);
        assert_eq!(ok("-Sy -u"), [up]);
        assert_eq!(ok("--sync --refresh --sysupgrade"), [up]);
        assert_eq!(ok("-S --refresh --refresh -u"), ["source update", up]);
        assert_eq!(ok("--sync vim"), ["install vim"]);
        assert_eq!(ok("-S --needed vim"), ["install vim"]);
        assert_eq!(ok("-S --search fire"), ["search fire"]);
        assert_eq!(
            ok("--remove --nosave --recursive vim"),
            ["uninstall --purge vim"]
        );
        assert_eq!(ok("--query --upgrades"), ["list --upgrade-available"]);
        assert_eq!(ok("-S --downloadonly vim"), ["download vim"]);
        assert_eq!(ok("-Qe"), ["list"]);
        // Options after the package are left alone.
        assert_eq!(ok("-S vim -e -i"), ["install vim -e -i"]);
        // A word that is not all modifiers ends the modifiers.
        assert_eq!(ok("-S -e vim"), ["install -e vim"]);
    }

    #[test]
    fn lowercase_operation_gets_a_hint() {
        let err = run("-syu").unwrap_err().to_string();
        assert!(err.contains("-Syu"), "{err}");
        assert!(run("-ss vim").unwrap_err().to_string().contains("-Ss"));
    }

    #[test]
    fn meta_actions() {
        let p = |l: &str| plan(&args(l), None).unwrap();
        assert_eq!(p("-h"), Action::Help);
        let version = Action::Version {
            backend: Backend::Winget,
        };
        assert_eq!(p("--version"), version);
        assert_eq!(p("-V"), version);
        assert_eq!(p("-v"), version);
        assert_eq!(
            p("-v --backend scoop"),
            Action::Version {
                backend: Backend::Scoop
            }
        );
        assert_eq!(p("--self-update"), Action::SelfUpdate);
        assert_eq!(
            p("--completions"),
            Action::Completions {
                shell: "powershell".into()
            }
        );
        assert_eq!(
            p("__complete 9 ray -S neo"),
            Action::Complete {
                position: 9,
                line: "ray -S neo".into()
            }
        );
    }

    #[test]
    fn help_flag_after_operation_goes_to_winget() {
        // winget's -h is --silent; it must not be swallowed as ray's help.
        assert_eq!(ok("-S vscode -h"), ["install vscode -h"]);
    }

    #[test]
    fn install_and_remove() {
        assert_eq!(ok("-S vim"), ["install vim"]);
        assert_eq!(ok("-S a b"), ["install a", "install b"]);
        assert_eq!(ok("-R vim"), ["uninstall vim"]);
        assert_eq!(ok("-Rns vim"), ["uninstall --purge vim"]);
        assert_eq!(
            ok("-Rsn a b"),
            ["uninstall --purge a", "uninstall --purge b"]
        );
        assert_eq!(ok("-Sw vim"), ["download vim"]);
    }

    #[test]
    fn options_are_shared_across_packages() {
        assert_eq!(
            ok("-S a --scope user b -e"),
            ["install a --scope user -e", "install b --scope user -e"]
        );
        // A single package keeps the user's order untouched.
        assert_eq!(ok("-S --id Git.Git -e"), ["install --id Git.Git -e"]);
    }

    #[test]
    fn upgrades_any_modifier_order() {
        let up = "upgrade --all --include-unknown";
        assert_eq!(ok("-Syu"), [up]);
        assert_eq!(ok("-Suy"), [up]);
        assert_eq!(ok("-Su"), [up]);
        assert_eq!(ok("-Syyu"), ["source update", up]);
        assert_eq!(ok("-Suyy"), ["source update", up]);
        assert_eq!(ok("-Sy"), ["source update"]);
        assert_eq!(ok("-Syu vim"), [up, "install vim"]);
        assert_eq!(ok("-Sy vim"), ["source update", "install vim"]);
    }

    #[test]
    fn queries() {
        assert_eq!(ok("-Q"), ["list"]);
        assert_eq!(ok("-Qs firefox"), ["list firefox"]);
        assert_eq!(ok("-Qu"), ["list --upgrade-available"]);
        assert_eq!(ok("-Qi git"), ["show git"]);
        assert_eq!(ok("-Ss fire fox"), ["search fire fox"]);
        assert_eq!(ok("-Si git"), ["show git"]);
    }

    #[test]
    fn quiet_owns_and_stats() {
        let p = |l: &str| plan(&args(l), None).unwrap();
        let names = |query, a: &str| Action::Names {
            backend: Backend::Winget,
            query,
            args: args(a),
            dry_run: false,
        };
        assert_eq!(p("-Qq"), names(NameQuery::Installed, ""));
        assert_eq!(p("-Qqs git"), names(NameQuery::Installed, "git"));
        assert_eq!(p("-Quq"), names(NameQuery::Upgradable, ""));
        assert_eq!(p("-Ssq neovim"), names(NameQuery::Search, "neovim"));
        assert_eq!(
            p("-Qo C:\\x\\nvim.exe"),
            Action::Owns {
                paths: args("C:\\x\\nvim.exe")
            }
        );
        assert_eq!(
            p("-Ps"),
            Action::Stats {
                backend: Backend::Winget
            }
        );
        assert_eq!(
            p("--show --stats"),
            Action::Stats {
                backend: Backend::Winget
            }
        );
        for bad in ["-Sq vim", "-Ssq", "-Qo", "-P", "-Qiq git"] {
            assert!(plan(&args(bad), None).is_err(), "{bad} should be rejected");
        }
    }

    #[test]
    fn missing_target_is_rejected() {
        for line in [
            "-S",
            "-R",
            "-Rns",
            "-Ss",
            "-Si",
            "-Qi",
            "-Sw",
            "-S --noconfirm",
        ] {
            assert!(run(line).is_err(), "{line} should need a target");
        }
    }

    #[test]
    fn unsupported_modifiers_are_rejected() {
        for line in [
            "-Sc",
            "-Qk",
            "-Ql",
            "-Qdt",
            "-Sg",
            "-Ssi",
            "-Rx vim",
            "-S -s -i vim",
            "-Suw",
            "-U x",
            "-Fy",
            "-D",
            "-T",
        ] {
            assert!(run(line).is_err(), "{line} should be rejected");
        }
    }

    #[test]
    fn noconfirm_maps_to_backend_options() {
        assert_eq!(
            ok("-S vim --noconfirm"),
            ["install vim --accept-package-agreements --accept-source-agreements --disable-interactivity"]
        );
        assert_eq!(
            ok("-Syyu --noconfirm"),
            [
                "source update --disable-interactivity",
                "upgrade --all --include-unknown --accept-package-agreements --accept-source-agreements --disable-interactivity",
            ]
        );
        assert_eq!(ok("--backend choco -S git --noconfirm"), ["install git -y"]);
    }

    #[test]
    fn backends() {
        assert_eq!(ok("--backend scoop -Syu"), ["update *"]);
        assert_eq!(ok("--backend=scoop -Syyu"), ["update", "update *"]);
        assert_eq!(ok("--backend choco -Syyu"), ["upgrade all"]);
        assert_eq!(ok("--backend choco -Qu"), ["outdated"]);
        assert_eq!(ok("--backend scoop -Rns git"), ["uninstall --purge git"]);
        // Passthrough uses the backend's own commands.
        assert_eq!(
            ok("--backend scoop bucket add extras"),
            ["bucket add extras"]
        );
        // RAY_BACKEND picks the default; --backend overrides it.
        match plan(&args("-S git"), Some("choco")).unwrap() {
            Action::Run { backend, .. } => assert_eq!(backend, Backend::Choco),
            other => panic!("{other:?}"),
        }
        match plan(&args("--backend winget -S git"), Some("choco")).unwrap() {
            Action::Run { backend, .. } => assert_eq!(backend, Backend::Winget),
            other => panic!("{other:?}"),
        }
        assert!(plan(&args("--backend apt -S git"), None).is_err());
        assert!(plan(&args("--backend"), None).is_err());
    }

    #[test]
    fn passthrough_and_dry_run() {
        assert_eq!(ok("pin list"), ["pin list"]);
        assert_eq!(ok("rm vim"), ["rm vim"]);
        assert_eq!(ok("--info"), ["--info"]);
        assert_eq!(ok("-?"), ["-?"]);
        assert_eq!(
            plan(&args("--dry-run -S vim"), None).unwrap(),
            Action::Run {
                backend: Backend::Winget,
                steps: vec![Step::Exec(args("install vim"))],
                dry_run: true
            }
        );
    }
}
