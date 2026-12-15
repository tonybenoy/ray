//! Translate a ray command line into what to do, without running anything.
//!
//! Everything here is pure, so the whole pacman -> winget mapping is unit-tested.

use crate::{RayError, Result};

/// What `ray` should do for a given command line.
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    /// Print ray's usage, then winget's.
    Help,
    /// Print ray's version.
    Version,
    /// Replace the running ray with the latest release.
    SelfUpdate,
    /// yay-style: search for `terms`, list numbered results, install the picks.
    Interactive { terms: Vec<String>, dry_run: bool },
    /// Run these winget invocations in order, stopping at the first failure.
    Run {
        invocations: Vec<Vec<String>>,
        dry_run: bool,
    },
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
];

/// Parse ray's arguments (program name excluded) into an [`Action`].
pub fn plan(args: &[String]) -> Result<Action> {
    let dry_run = args.iter().any(|a| a == "--dry-run");
    let args: Vec<String> = args.iter().filter(|a| *a != "--dry-run").cloned().collect();

    let Some(first) = args.first() else {
        return Ok(Action::Run {
            invocations: vec![upgrade_all()],
            dry_run,
        });
    };
    match first.as_str() {
        "-h" | "--help" => return Ok(Action::Help),
        "-V" | "--version" => return Ok(Action::Version),
        "--self-update" | "self-update" => return Ok(Action::SelfUpdate),
        _ => {}
    }

    let invocations = match Operation::parse(&args)? {
        Some((op, used)) => op.invocations(&args[used..])?,
        None if is_winget_command(first) || first.starts_with('-') => {
            // Not a pacman operation: hand the whole command line to winget untouched.
            vec![args.clone()]
        }
        // Like yay: a bare search term searches and offers to install.
        None => {
            return Ok(Action::Interactive {
                terms: args,
                dry_run,
            })
        }
    };
    Ok(Action::Run {
        invocations,
        dry_run,
    })
}

/// `ray` with no operation, like `yay`, upgrades everything.
fn upgrade_all() -> Vec<String> {
    words(&["upgrade", "--all", "--include-unknown"])
}

/// winget's sub-commands and their aliases, passed straight through.
fn is_winget_command(arg: &str) -> bool {
    matches!(
        arg,
        "install"
            | "add"
            | "show"
            | "view"
            | "source"
            | "search"
            | "find"
            | "list"
            | "ls"
            | "upgrade"
            | "update"
            | "uninstall"
            | "remove"
            | "rm"
            | "hash"
            | "validate"
            | "settings"
            | "config"
            | "features"
            | "export"
            | "import"
            | "pin"
            | "configure"
            | "configuration"
            | "dsc"
            | "download"
            | "repair"
            | "fix"
            | "dscv3"
            | "mcp"
    )
}

/// A pacman operation such as `-Syu`: one upper-case operation letter and any
/// number of lower-case modifiers, in any order (`-Syu` == `-Suy`).
///
/// As in pacman, modifiers may also follow as separate words or long options
/// (`-S -y -u`, `--sync --refresh --sysupgrade`), before the first package name.
/// Put winget's own short options (`-e`, `-i`, ...) after the package name.
#[derive(Debug, Default)]
struct Operation {
    op: char,
    refresh: u8, // number of `y`s
    sysupgrade: bool,
    search: bool,
    info: bool,
    nosave: bool,
    noconfirm: bool,
}

/// Modifiers each operation accepts. Some have no winget counterpart and are
/// accepted as no-ops so muscle memory works: `-Rs` (winget tracks no
/// dependencies) and `-Qe` (everything winget lists counts as explicit).
fn is_modifier(op: char, m: char) -> bool {
    matches!(
        (op, m),
        ('S', 'y' | 'u' | 's' | 'i') | ('R', 'n' | 's') | ('Q', 'u' | 's' | 'i' | 'e')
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
                _ => return Ok(None),
            };
        } else if let Some(short) = first.strip_prefix('-') {
            let mut chars = short.chars();
            match chars.next() {
                Some(c @ ('S' | 'R' | 'Q')) => {
                    parsed.op = c;
                    for m in chars {
                        parsed.modifier(m, first)?;
                    }
                }
                Some(c @ ('s' | 'r' | 'q')) if short.chars().all(|m| "syuirnqe".contains(m)) => {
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
                ('S', "--needed") => None, // winget install already skips installed packages
                ('S', "--refresh") => Some('y'),
                ('S' | 'Q', "--sysupgrade" | "--upgrades") => Some('u'),
                ('S' | 'Q', "--search") => Some('s'),
                ('S' | 'Q', "--info") => Some('i'),
                ('Q', "--explicit") => Some('e'),
                ('R', "--nosave") => Some('n'),
                ('R', "--recursive") => Some('s'),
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

        let modes = [parsed.sysupgrade, parsed.search, parsed.info]
            .iter()
            .filter(|b| **b)
            .count();
        if modes > 1 {
            return Err(RayError::InvalidArguments(format!(
                "'{}': combine at most one of u, s and i",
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
            _ => {} // accepted no-ops: -Rs, -Qe
        }
        Ok(())
    }

    fn invocations(&self, rest: &[String]) -> Result<Vec<Vec<String>>> {
        let noconfirm = self.noconfirm || rest.iter().any(|a| a == "--noconfirm");
        let rest: Vec<String> = rest
            .iter()
            .filter(|a| *a != "--noconfirm")
            .cloned()
            .collect();
        let (targets, options) = split_targets(&rest);

        let mut out = match self.op {
            'S' if self.search => vec![with(&["search"], &rest)],
            'S' if self.info => per_target(&["show"], &rest, &targets, &options),
            'S' if self.sysupgrade || self.refresh > 0 => {
                let mut steps = Vec::new();
                // winget refreshes stale sources on its own, so only force it for
                // `-Sy` alone (an explicit refresh) or a doubled `-Syy`.
                if self.refresh >= 2 || (self.refresh == 1 && !self.sysupgrade) {
                    steps.push(words(&["source", "update"]));
                }
                if self.sysupgrade {
                    steps.push(with(&["upgrade", "--all", "--include-unknown"], &options));
                }
                // Like pacman, `-Syu foo` also installs foo once the system is up to date.
                if !targets.is_empty() {
                    steps.extend(per_target(&["install"], &rest, &targets, &options));
                }
                steps
            }
            'S' => per_target(&["install"], &rest, &targets, &options),
            'R' if self.nosave => per_target(&["uninstall", "--purge"], &rest, &targets, &options),
            'R' => per_target(&["uninstall"], &rest, &targets, &options),
            // winget has no "details of the installed copy"; `show` gives the catalogue entry.
            'Q' if self.info => per_target(&["show"], &rest, &targets, &options),
            'Q' if self.sysupgrade => vec![with(&["list", "--upgrade-available"], &rest)],
            'Q' => vec![with(&["list"], &rest)],
            _ => unreachable!("parse only yields S, R or Q"),
        };

        for inv in &mut out {
            if requires_target(&inv[0]) && inv.len() == base_len(inv) {
                return Err(RayError::InvalidArguments(format!(
                    "'winget {}' needs a package name or search term",
                    inv[0]
                )));
            }
            if noconfirm {
                inv.extend(noconfirm_options(&inv[0]).iter().map(|s| s.to_string()));
            }
        }
        Ok(out)
    }
}

fn requires_target(sub: &str) -> bool {
    matches!(sub, "install" | "uninstall" | "search" | "show")
}

/// Length of the fixed part of an invocation built by this module (sub-command
/// plus the options ray itself adds), used to tell whether the user gave a target.
fn base_len(inv: &[String]) -> usize {
    match inv.get(1).map(String::as_str) {
        Some("--purge") => 2,
        _ => 1,
    }
}

/// winget's equivalents of pacman's `--noconfirm` for a sub-command.
fn noconfirm_options(sub: &str) -> &'static [&'static str] {
    match sub {
        "install" | "upgrade" => &[
            "--accept-package-agreements",
            "--accept-source-agreements",
            "--disable-interactivity",
        ],
        "source" => &["--disable-interactivity"],
        _ => &["--accept-source-agreements", "--disable-interactivity"],
    }
}

/// Split arguments into package names and winget options (with their values).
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

/// One invocation per package, since winget acts on one package at a time.
/// With one package (or none) the user's arguments go through untouched and in
/// order, so nothing depends on [`VALUE_OPTIONS`] being complete.
fn per_target(
    base: &[&str],
    rest: &[String],
    targets: &[String],
    options: &[String],
) -> Vec<Vec<String>> {
    if targets.len() <= 1 {
        return vec![with(base, rest)];
    }
    targets
        .iter()
        .map(|t| {
            let mut inv = words(base);
            inv.push(t.clone());
            inv.extend(options.iter().cloned());
            inv
        })
        .collect()
}

fn words(base: &[&str]) -> Vec<String> {
    base.iter().map(|s| s.to_string()).collect()
}

fn with(base: &[&str], extra: &[String]) -> Vec<String> {
    let mut inv = words(base);
    inv.extend(extra.iter().cloned());
    inv
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(line: &str) -> Result<Vec<String>> {
        let args: Vec<String> = line.split_whitespace().map(String::from).collect();
        match plan(&args)? {
            Action::Run { invocations, .. } => {
                Ok(invocations.iter().map(|i| i.join(" ")).collect())
            }
            other => panic!("expected Run, got {other:?}"),
        }
    }

    fn ok(line: &str) -> Vec<String> {
        run(line).unwrap_or_else(|e| panic!("{line}: {e}"))
    }

    fn args(line: &str) -> Vec<String> {
        line.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn bare_ray_upgrades_like_yay() {
        assert_eq!(ok(""), ["upgrade --all --include-unknown"]);
    }

    #[test]
    fn bare_term_is_interactive_like_yay() {
        assert_eq!(
            plan(&args("fire fox")).unwrap(),
            Action::Interactive {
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
        assert_eq!(ok("-Qe"), ["list"]);
        // winget options after the package are left alone.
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
        assert_eq!(plan(&["-h".into()]).unwrap(), Action::Help);
        assert_eq!(plan(&["--version".into()]).unwrap(), Action::Version);
        assert_eq!(plan(&["--self-update".into()]).unwrap(), Action::SelfUpdate);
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
    fn missing_target_is_rejected() {
        for line in ["-S", "-R", "-Rns", "-Ss", "-Si", "-Qi", "-S --noconfirm"] {
            assert!(run(line).is_err(), "{line} should need a target");
        }
    }

    #[test]
    fn unsupported_modifiers_are_rejected() {
        for line in ["-Sc", "-Qk", "-Ssi", "-Rx vim", "-S -s -i vim"] {
            assert!(run(line).is_err(), "{line} should be rejected");
        }
    }

    #[test]
    fn noconfirm_maps_to_winget_options() {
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
    }

    #[test]
    fn passthrough_and_dry_run() {
        assert_eq!(ok("pin list"), ["pin list"]);
        assert_eq!(ok("rm vim"), ["rm vim"]);
        assert_eq!(ok("--info"), ["--info"]);
        assert_eq!(ok("-?"), ["-?"]);
        assert_eq!(
            plan(&args("--dry-run -S vim")).unwrap(),
            Action::Run {
                invocations: vec![vec!["install".into(), "vim".into()]],
                dry_run: true
            }
        );
    }
}
