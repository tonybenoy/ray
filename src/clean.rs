//! Cleaning up: `-Sc` removes downloaded installers, and `-Yc` (after yay's
//! cleanup operation) uninstalls old versions left beside newer ones.
//!
//! Some programs, NVIDIA's Nsight tools for one, install each release next to
//! the last instead of replacing it, so old versions pile up in Add/Remove
//! Programs. Windows records no link between them, so `-Yc` finds them by name:
//! entries from the same publisher whose names differ only in version numbers.

use crate::backend::Backend;
use crate::exec::{self, color_stdout};
use crate::plan::Step;
use crate::search::parse_selection;
use crate::{ui, RayError, Result};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

/// pacman's sizes: `5.8 MiB`.
fn human(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

// ---------------------------------------------------------------- -Sc

/// `-Sc`: remove downloaded installers. winget leaves one in
/// `%TEMP%\WinGet\<Id>.<Version>` when an install fails or is cancelled
/// (it reuses it on the next attempt); scoop and Chocolatey have their own
/// cache commands.
pub fn clean_cache(backend: Backend, dry_run: bool, noconfirm: bool) -> Result<()> {
    match backend {
        Backend::Scoop => {
            return exec::run_all(
                backend,
                &[Step::Exec(words(&["cache", "rm", "*"]))],
                dry_run,
            )
        }
        Backend::Choco => {
            let mut cmd = words(&["cache", "remove"]);
            if noconfirm {
                cmd.push("-y".into());
            }
            return exec::run_all(backend, &[Step::Exec(cmd)], dry_run);
        }
        Backend::Winget => {}
    }

    let root = std::env::temp_dir().join("WinGet");
    let leftovers = leftover_installers(&root);
    if leftovers.is_empty() {
        println!(" there is nothing to do");
        return Ok(());
    }
    let total: u64 = leftovers.iter().map(|(_, size)| size).sum();
    ui::progress(&format!(
        "Downloaded installers in {} ({}):",
        root.display(),
        human(total)
    ));
    let width = leftovers
        .iter()
        .map(|(p, _)| file_name(p).len())
        .max()
        .unwrap_or(0);
    for (path, size) in &leftovers {
        println!("    {:<width$}  {}", file_name(path), human(*size));
    }
    if dry_run {
        return Ok(());
    }
    if !noconfirm && !ui::ask_yes("Remove them?")? {
        return Err(RayError::Aborted);
    }
    let mut freed = 0;
    let mut failed = false;
    for (path, size) in &leftovers {
        match std::fs::remove_dir_all(path) {
            Ok(()) => freed += size,
            Err(e) => {
                ui::error(&format!("could not remove {}: {e}", path.display()));
                failed = true;
            }
        }
    }
    println!(" freed {}", human(freed));
    if failed {
        Err(RayError::Quiet)
    } else {
        Ok(())
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The per-package folders under winget's temp folder, with their sizes.
/// `cache` is winget's own and stays.
fn leftover_installers(root: &Path) -> Vec<(PathBuf, u64)> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut out: Vec<(PathBuf, u64)> = entries
        .flatten()
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .filter(|e| {
            !e.file_name()
                .to_string_lossy()
                .eq_ignore_ascii_case("cache")
        })
        .map(|e| {
            let path = e.path();
            let size = dir_size(&path);
            (path, size)
        })
        .collect();
    out.sort();
    out
}

fn dir_size(path: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    entries
        .flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => dir_size(&e.path()),
            Ok(_) => e.metadata().map(|m| m.len()).unwrap_or(0),
            Err(_) => 0,
        })
        .sum()
}

// ---------------------------------------------------------------- -Yc

/// A program from the Add/Remove Programs (Uninstall) registry keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    /// The registry key name: winget's product code for it.
    pub key: String,
    pub name: String,
    pub version: String,
    pub publisher: String,
    pub size_kb: u64,
    /// UninstallString, to fall back on if winget cannot find it.
    pub uninstall: String,
}

/// An installed version with a newer one of the same program beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OldVersion {
    pub app: App,
    pub newest: App,
    /// Toolkits people often keep several versions of on purpose.
    pub toolchain: bool,
}

/// Programs designed to be installed side by side, which other software
/// depends on by exact version: never offered for removal.
fn coexists(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    [
        "visual c++",
        "redistributable",
        ".net",
        "windows sdk",
        "windows software development kit",
        "windows driver kit",
        "directx",
        "webview2",
        "runtime",
        "update for",
        "hotfix",
    ]
    .iter()
    .any(|k| n.contains(k))
}

/// Offered, but marked: several versions of these are often wanted.
fn toolchain(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    [
        "cuda",
        "python",
        "jdk",
        "java",
        "node.js",
        "microsoft visual studio",
        "android",
        "llvm",
    ]
    .iter()
    .any(|k| n.contains(k))
}

/// A word that is only a version: `2026.4.1`, `v12`, `(13.5)`.
fn is_version_word(word: &str) -> bool {
    let w = word.trim_matches(|c| "()[],".contains(c));
    let w = w.strip_prefix(['v', 'V']).unwrap_or(w);
    !w.is_empty()
        && w.chars().all(|c| c.is_ascii_digit() || c == '.')
        && w.chars().any(|c| c.is_ascii_digit())
}

/// The name with its version numbers removed, lower-case: what versions of
/// one program have in common. Architecture words such as `x64` stay.
fn family(name: &str, version: &str) -> String {
    name.split_whitespace()
        .filter(|w| !is_version_word(w) && !w.eq_ignore_ascii_case(version))
        .collect::<Vec<_>>()
        .join(" ")
        .trim_end_matches([' ', '-'])
        .to_ascii_lowercase()
}

fn parse_version(s: &str) -> Vec<u64> {
    s.split(|c: char| !c.is_ascii_digit())
        .filter(|p| !p.is_empty())
        .filter_map(|p| p.parse().ok())
        .collect()
}

/// The version to compare: DisplayVersion, or else the one in the name.
fn version_of(app: &App) -> Vec<u64> {
    if !app.version.trim().is_empty() {
        return parse_version(&app.version);
    }
    app.name
        .split_whitespace()
        .rev()
        .find(|w| is_version_word(w))
        .map(parse_version)
        .unwrap_or_default()
}

fn compare(a: &[u64], b: &[u64]) -> Ordering {
    let len = a.len().max(b.len());
    (0..len)
        .map(|i| {
            a.get(i)
                .copied()
                .unwrap_or(0)
                .cmp(&b.get(i).copied().unwrap_or(0))
        })
        .find(|o| o.is_ne())
        .unwrap_or(Ordering::Equal)
}

/// Every version older than the newest of the same program.
pub fn old_versions(apps: &[App]) -> Vec<OldVersion> {
    let mut groups: HashMap<(String, String), Vec<&App>> = HashMap::new();
    for app in apps {
        if coexists(&app.name) {
            continue;
        }
        let fam = family(&app.name, &app.version);
        if fam.is_empty() {
            continue;
        }
        let publisher = app.publisher.trim().to_ascii_lowercase();
        groups.entry((publisher, fam)).or_default().push(app);
    }
    let mut out = Vec::new();
    for group in groups.values().filter(|g| g.len() > 1) {
        let Some(newest) = group
            .iter()
            .max_by(|a, b| compare(&version_of(a), &version_of(b)))
        else {
            continue;
        };
        let newest_version = version_of(newest);
        for app in group {
            // Same version twice is one program registered twice, not an old one.
            if compare(&version_of(app), &newest_version).is_lt() {
                out.push(OldVersion {
                    app: (*app).clone(),
                    newest: (*newest).clone(),
                    toolchain: toolchain(&app.name),
                });
            }
        }
    }
    out.sort_by(|a, b| {
        a.app
            .name
            .to_ascii_lowercase()
            .cmp(&b.app.name.to_ascii_lowercase())
            .then_with(|| compare(&version_of(&a.app), &version_of(&b.app)))
    });
    out
}

/// `-Yc`: list old versions, let the user pick, uninstall the picks.
pub fn clean_old_versions(backend: Backend, dry_run: bool) -> Result<()> {
    match backend {
        // scoop keeps every version it installed; this is its own cleanup.
        Backend::Scoop => {
            return exec::run_all(backend, &[Step::Exec(words(&["cleanup", "*"]))], dry_run)
        }
        Backend::Choco => {
            return Err(RayError::Unsupported(
                "-Yc: Chocolatey keeps one version of each package; use --backend winget to \
                 look for old program versions"
                    .into(),
            ))
        }
        Backend::Winget => {}
    }

    let olds = old_versions(&installed_apps());
    if olds.is_empty() {
        println!(" there is nothing to do");
        return Ok(());
    }
    print_old_versions(&olds);
    if dry_run {
        for o in &olds {
            println!(
                "{}",
                exec::display(Backend::Winget, &uninstall_command(&o.app))
            );
        }
        return Ok(());
    }
    print!("==> Versions to remove (eg: 1 2 3, 1-3 or ^4): ");
    io::stdout().flush()?;
    let line = ui::read_line()?.unwrap_or_default();
    let picks = parse_selection(&line, olds.len())?;
    if picks.is_empty() {
        println!(" there is nothing to do");
        return Ok(());
    }

    let mut failed = 0;
    let mut last_code = None;
    for &n in &picks {
        // Uninstallers run one at a time: Windows allows only one at once anyway.
        match uninstall(&olds[n - 1].app) {
            Ok(()) => {}
            Err(RayError::ExecutionFailed { command, code }) => {
                ui::error(&RayError::ExecutionFailed { command, code }.to_string());
                failed += 1;
                last_code = code;
            }
            Err(e) => return Err(e),
        }
    }
    if failed == 0 {
        Ok(())
    } else {
        Err(RayError::PackagesFailed {
            failed,
            total: picks.len(),
            code: last_code,
        })
    }
}

fn print_old_versions(olds: &[OldVersion]) {
    let color = color_stdout();
    let width = olds.iter().map(|o| o.app.name.len()).max().unwrap_or(0);
    ui::progress("Old versions installed beside a newer one:");
    for (i, o) in olds.iter().enumerate() {
        let n = i + 1;
        let size = if o.app.size_kb > 0 {
            human(o.app.size_kb * 1024)
        } else {
            String::new()
        };
        let newer = format!("newer: {}", display_version(&o.newest));
        let note = if o.toolchain {
            "  (often kept on purpose)"
        } else {
            ""
        };
        if color {
            println!(
                "\x1b[35m{n:>2}\x1b[0m \x1b[1m{:<width$}\x1b[0m  \x1b[1;32m{:<10}\x1b[0m {newer:<20} {size:>9}\x1b[33m{note}\x1b[0m",
                o.app.name,
                display_version(&o.app)
            );
        } else {
            println!(
                "{n:>2} {:<width$}  {:<10} {newer:<20} {size:>9}{note}",
                o.app.name,
                display_version(&o.app)
            );
        }
    }
}

fn display_version(app: &App) -> String {
    if app.version.is_empty() {
        "?".into()
    } else {
        app.version.clone()
    }
}

fn uninstall_command(app: &App) -> Vec<String> {
    words(&["uninstall", "--product-code", &app.key, "--exact"])
}

/// Uninstall through winget, which knows how to run each kind of uninstaller.
/// If winget does not find the program, run its registered UninstallString.
fn uninstall(app: &App) -> Result<()> {
    const NO_APPLICATIONS_FOUND: u32 = 0x8A15_0014;
    match exec::run(Backend::Winget, &uninstall_command(app)) {
        Err(RayError::ExecutionFailed { code: Some(c), .. })
            if c as u32 == NO_APPLICATIONS_FOUND && !app.uninstall.is_empty() =>
        {
            ui::progress(&app.uninstall);
            run_uninstall_string(&app.uninstall)
        }
        other => other,
    }
}

#[cfg(windows)]
fn run_uninstall_string(command: &str) -> Result<()> {
    use std::os::windows::process::CommandExt;
    // cmd /S /C "<command>": cmd removes the outer quotes and runs the rest as
    // typed, which is how Windows itself runs an UninstallString.
    let status = std::process::Command::new("cmd")
        .raw_arg(format!("/S /C \"{command}\""))
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(RayError::ExecutionFailed {
            command: command.to_string(),
            code: status.code(),
        })
    }
}

#[cfg(not(windows))]
fn run_uninstall_string(command: &str) -> Result<()> {
    Err(RayError::Unsupported(format!(
        "cannot run '{command}' here"
    )))
}

#[cfg(windows)]
fn installed_apps() -> Vec<App> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;

    const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
    const UNINSTALL_32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";

    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for (hive, path) in [
        (HKEY_LOCAL_MACHINE, UNINSTALL),
        (HKEY_LOCAL_MACHINE, UNINSTALL_32),
        (HKEY_CURRENT_USER, UNINSTALL),
    ] {
        let Ok(root) = RegKey::predef(hive).open_subkey(path) else {
            continue;
        };
        for key_name in root.enum_keys().flatten() {
            let Ok(key) = root.open_subkey(&key_name) else {
                continue;
            };
            let text = |v: &str| key.get_value::<String, _>(v).unwrap_or_default();
            let number = |v: &str| key.get_value::<u32, _>(v).unwrap_or(0);
            let name = text("DisplayName");
            let uninstall = text("UninstallString");
            // Hidden parts of a bigger product, and updates to one, are not
            // programs of their own.
            if name.is_empty()
                || uninstall.is_empty()
                || number("SystemComponent") == 1
                || !text("ParentKeyName").is_empty()
                || !text("ReleaseType").is_empty()
                || !seen.insert(key_name.to_ascii_lowercase())
            {
                continue;
            }
            out.push(App {
                key: key_name,
                name,
                version: text("DisplayVersion"),
                publisher: text("Publisher"),
                size_kb: u64::from(number("EstimatedSize")),
                uninstall,
            });
        }
    }
    out
}

#[cfg(not(windows))]
fn installed_apps() -> Vec<App> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, version: &str, publisher: &str) -> App {
        App {
            key: format!("{{{name}}}"),
            name: name.into(),
            version: version.into(),
            publisher: publisher.into(),
            size_kb: 0,
            uninstall: "x".into(),
        }
    }

    fn names(olds: &[OldVersion]) -> Vec<&str> {
        olds.iter().map(|o| o.app.name.as_str()).collect()
    }

    #[test]
    fn families_drop_versions_keep_architecture() {
        assert_eq!(
            family("NVIDIA Nsight Compute 2026.4.1", "2026.4.1"),
            "nvidia nsight compute"
        );
        assert_eq!(
            family("NVIDIA Nsight Systems 2026.5.2", "26.5.2.323"),
            "nvidia nsight systems"
        );
        assert_eq!(
            family("Python 3.13.1 (64-bit)", "3.13.1150.0"),
            "python (64-bit)"
        );
        assert_eq!(family("Foo x64 v2", ""), "foo x64");
        assert_eq!(family("7-Zip 24.08 (x64)", "24.08"), "7-zip (x64)");
    }

    #[test]
    fn versions_compare_numerically() {
        assert!(compare(&parse_version("2026.10.0"), &parse_version("2026.9.1")).is_gt());
        assert!(compare(&parse_version("1.2"), &parse_version("1.2.0")).is_eq());
        assert!(compare(&parse_version("26.5.2.323"), &parse_version("26.4.0")).is_gt());
    }

    #[test]
    fn finds_old_side_by_side_versions() {
        let apps = vec![
            app(
                "NVIDIA Nsight Compute 2026.3.0",
                "2026.3.0",
                "NVIDIA Corporation",
            ),
            app(
                "NVIDIA Nsight Compute 2026.4.1",
                "2026.4.1",
                "NVIDIA Corporation",
            ),
            app(
                "NVIDIA Nsight Compute 2025.1.0",
                "2025.1.0",
                "NVIDIA Corporation",
            ),
            app(
                "NVIDIA Nsight Systems 2026.5.2",
                "26.5.2.323",
                "NVIDIA Corporation",
            ),
            app("Git", "2.47.0", "The Git Development Community"),
        ];
        let olds = old_versions(&apps);
        assert_eq!(
            names(&olds),
            [
                "NVIDIA Nsight Compute 2025.1.0",
                "NVIDIA Nsight Compute 2026.3.0"
            ]
        );
        assert!(olds.iter().all(|o| o.newest.version == "2026.4.1"));
        assert!(!olds[0].toolchain);
    }

    #[test]
    fn leaves_runtimes_and_unrelated_programs_alone() {
        let apps = vec![
            app(
                "Microsoft Visual C++ 2008 Redistributable - x86 9.0.30729.17",
                "9.0.30729",
                "Microsoft Corporation",
            ),
            app(
                "Microsoft Visual C++ 2008 Redistributable - x86 9.0.30729.6161",
                "9.0.30729.6161",
                "Microsoft Corporation",
            ),
            // Same name, different publishers: different programs.
            app("Toolkit 1.0", "1.0", "Alpha"),
            app("Toolkit 2.0", "2.0", "Beta"),
            // Registered twice with the same version: not an old version.
            app("Thing 3.1", "3.1", "Gamma"),
            app("Thing 3.1", "3.1", "Gamma"),
            // x86 and x64 builds are not versions of each other.
            app("Tool x86 1.0", "1.0", "Delta"),
            app("Tool x64 2.0", "2.0", "Delta"),
        ];
        assert!(old_versions(&apps).is_empty());
    }

    #[test]
    fn toolchains_are_marked() {
        let apps = vec![
            app(
                "Python 3.12.4 (64-bit)",
                "3.12.4150.0",
                "Python Software Foundation",
            ),
            app(
                "Python 3.13.1 (64-bit)",
                "3.13.1150.0",
                "Python Software Foundation",
            ),
        ];
        let olds = old_versions(&apps);
        assert_eq!(names(&olds), ["Python 3.12.4 (64-bit)"]);
        assert!(olds[0].toolchain);
    }

    #[test]
    fn missing_display_version_uses_the_name() {
        let apps = vec![app("Widget 1.5", "", "W"), app("Widget 1.10", "", "W")];
        assert_eq!(names(&old_versions(&apps)), ["Widget 1.5"]);
    }

    #[test]
    fn sizes() {
        assert_eq!(human(512), "512 B");
        assert_eq!(human(6_082_150), "5.8 MiB");
    }

    #[test]
    fn leftover_installers_skip_wingets_cache() {
        let root = std::env::temp_dir().join(format!("ray-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("cache")).unwrap();
        std::fs::create_dir_all(root.join("Some.App.1.0")).unwrap();
        std::fs::write(root.join("Some.App.1.0").join("setup.exe"), [0u8; 100]).unwrap();
        let found = leftover_installers(&root);
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(found.len(), 1);
        assert_eq!(file_name(&found[0].0), "Some.App.1.0");
        assert_eq!(found[0].1, 100);
    }
}
