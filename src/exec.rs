//! Running the package manager.

use crate::backend::Backend;
use crate::plan::Step;
use crate::query::{self, Upgrade};
use crate::{ui, RayError, Result};
use log::info;
use std::io::{self, IsTerminal};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

/// Run each step in order, stopping at the first failure. With `dry_run`,
/// print the commands instead of running them (and skip confirmations).
pub fn run_all(backend: Backend, steps: &[Step], dry_run: bool) -> Result<()> {
    let mut skip_next = false;
    // The upgrades the confirmation listed, so they are not looked up twice.
    let mut pending: Option<Vec<Upgrade>> = None;
    for step in steps {
        match step {
            Step::ConfirmUpgrade if dry_run => {}
            Step::ConfirmUpgrade => {
                let upgrades = ui::confirm_upgrade(backend)?;
                skip_next = upgrades.is_empty();
                pending = Some(upgrades);
            }
            Step::Exec(_) | Step::UpgradeEach { .. } if std::mem::take(&mut skip_next) => {}
            Step::Exec(args) if dry_run => println!("{}", display(backend, args)),
            Step::Exec(args) => run(backend, args)?,
            Step::Parallel { commands, .. } if dry_run => {
                for c in commands {
                    println!("{}", display(backend, c));
                }
            }
            Step::Parallel { jobs, commands } => run_parallel(backend, commands, *jobs)?,
            Step::UpgradeEach { jobs, options } => {
                let upgrades = match pending.take() {
                    Some(u) => u,
                    None => {
                        if !dry_run {
                            ui::progress("Starting full system upgrade...");
                        }
                        query::upgrades(backend)?
                    }
                };
                if upgrades.is_empty() {
                    println!(" there is nothing to do");
                    continue;
                }
                // winget shortens long ids with "…" in narrow tables; such an id
                // cannot be passed back, so let winget upgrade everything itself.
                if upgrades.iter().any(|u| u.id.ends_with('…')) {
                    let mut all = vec!["upgrade".to_string(), "--all".to_string()];
                    all.extend(options.iter().cloned());
                    if dry_run {
                        println!("{}", display(backend, &all));
                    } else {
                        run(backend, &all)?;
                    }
                    continue;
                }
                let commands: Vec<Vec<String>> = upgrades
                    .iter()
                    .map(|u| upgrade_command(&u.id, options))
                    .collect();
                if dry_run {
                    for c in &commands {
                        println!("{}", display(backend, c));
                    }
                } else {
                    run_parallel(backend, &commands, *jobs)?;
                }
            }
        }
    }
    Ok(())
}

fn upgrade_command(id: &str, options: &[String]) -> Vec<String> {
    let mut cmd: Vec<String> = ["upgrade", "--id", id, "--exact"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    cmd.extend(options.iter().cloned());
    cmd
}

/// How a winget command run in the background ended.
#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    Done,
    /// Nothing to do: already installed, or no newer version applies.
    UpToDate,
    /// Installed, but Windows must restart to finish.
    RestartNeeded,
    /// It needs the user to accept a licence agreement.
    NeedsAgreement,
    /// No such package: trying again cannot help.
    NotFound(Option<i32>),
    Failed(Option<i32>),
}

fn outcome(code: Option<i32>) -> Outcome {
    // winget's HRESULTs, from AppInstallerErrors.h.
    const UPDATE_NOT_APPLICABLE: u32 = 0x8A15_002B;
    const UPGRADE_VERSION_NOT_NEWER: u32 = 0x8A15_004F;
    const PACKAGE_ALREADY_INSTALLED: u32 = 0x8A15_0061;
    const INSTALL_ALREADY_INSTALLED: u32 = 0x8A15_010D;
    const REBOOT_REQUIRED_TO_FINISH: u32 = 0x8A15_0109;
    const PACKAGE_AGREEMENTS_NOT_ACCEPTED: u32 = 0x8A15_0041;
    const SOURCE_AGREEMENTS_NOT_ACCEPTED: u32 = 0x8A15_0046;
    const NO_APPLICATIONS_FOUND: u32 = 0x8A15_0014;
    match code.map(|c| c as u32) {
        Some(NO_APPLICATIONS_FOUND) => Outcome::NotFound(code),
        Some(0) => Outcome::Done,
        Some(
            UPDATE_NOT_APPLICABLE
            | UPGRADE_VERSION_NOT_NEWER
            | PACKAGE_ALREADY_INSTALLED
            | INSTALL_ALREADY_INSTALLED,
        ) => Outcome::UpToDate,
        Some(REBOOT_REQUIRED_TO_FINISH) => Outcome::RestartNeeded,
        Some(PACKAGE_AGREEMENTS_NOT_ACCEPTED | SOURCE_AGREEMENTS_NOT_ACCEPTED) => {
            Outcome::NeedsAgreement
        }
        _ => Outcome::Failed(code),
    }
}

/// The package a command acts on, for status lines: the value of `--id`, or
/// the first word after the subcommand that is not an option.
fn package_of(cmd: &[String]) -> String {
    if let Some(i) = cmd.iter().position(|a| a == "--id") {
        if let Some(id) = cmd.get(i + 1) {
            return id.clone();
        }
    }
    cmd.iter()
        .skip(1)
        .find(|a| !a.starts_with('-'))
        .cloned()
        .unwrap_or_else(|| cmd.join(" "))
}

fn seconds(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 60 {
        format!("{}m{:02}s", s / 60, s % 60)
    } else {
        format!("{s}s")
    }
}

/// Run winget commands side by side, at most `jobs` at once, without input and
/// with their output captured; print a line as each finishes. winget itself
/// makes the installers take turns (MSIX packages excepted), so what overlaps
/// is mostly downloading.
///
/// Packages that fail, or need an agreement accepted, are then run again one at
/// a time in the usual interactive way: winget reuses the installer it already
/// downloaded, and the user sees the real prompt or error.
pub fn run_parallel(backend: Backend, commands: &[Vec<String>], jobs: usize) -> Result<()> {
    if commands.len() == 1 {
        return run(backend, &commands[0]);
    }
    let total = commands.len();
    let workers = jobs.clamp(1, total);
    let verb = match commands[0].first().map(String::as_str) {
        Some("upgrade") => ("Upgrading", "upgraded"),
        Some("download") => ("Downloading", "downloaded"),
        _ => ("Installing", "installed"),
    };
    ui::progress(&format!(
        "{} {total} packages, {workers} at a time...",
        verb.0
    ));

    let next = AtomicUsize::new(0);
    let (tx, rx) = mpsc::channel();
    let mut retry = Vec::new();
    let mut failed = 0;
    let mut last_code = None;
    let mut spawn_failure = None;
    let width = commands
        .iter()
        .map(|c| package_of(c).len())
        .max()
        .unwrap_or(0);
    thread::scope(|scope| {
        for _ in 0..workers {
            let tx = tx.clone();
            let next = &next;
            scope.spawn(move || loop {
                let i = next.fetch_add(1, Ordering::SeqCst);
                let Some(cmd) = commands.get(i) else { break };
                let started = Instant::now();
                let result = run_quietly(backend, cmd);
                if tx.send((i, result, started.elapsed())).is_err() {
                    break;
                }
            });
        }
        drop(tx);
        for (done, (i, result, took)) in rx.into_iter().enumerate() {
            let cmd = &commands[i];
            let name = package_of(cmd);
            let status = match result {
                Err(e) => {
                    spawn_failure.get_or_insert(e);
                    "could not start".to_string()
                }
                Ok(code) => match outcome(code) {
                    Outcome::Done => format!("{} ({})", verb.1, seconds(took)),
                    Outcome::UpToDate => "already up to date".to_string(),
                    Outcome::RestartNeeded => {
                        format!("{}, restart Windows to finish", verb.1)
                    }
                    Outcome::NeedsAgreement => {
                        retry.push(i);
                        "needs an agreement accepted: asking after the rest".to_string()
                    }
                    Outcome::NotFound(code) => {
                        failed += 1;
                        last_code = code;
                        "not found".to_string()
                    }
                    Outcome::Failed(code) => {
                        retry.push(i);
                        let code = code
                            .map_or("terminated".into(), |c| format!("exit 0x{:08X}", c as u32));
                        format!("failed ({code}): retrying after the rest")
                    }
                },
            };
            ui::status(
                &format!("({}/{total})", done + 1),
                &format!("{name:<width$}  {status}"),
            );
        }
    });
    if let Some(e) = spawn_failure {
        return Err(spawn_failed(backend, e));
    }
    if !retry.is_empty() {
        retry.sort_unstable();
        ui::progress(&format!("Running {} again one at a time...", retry.len()));
    }
    for i in retry {
        // Keep going: one package failing should not stop the others.
        match run(backend, &commands[i]) {
            Ok(()) => {}
            Err(RayError::ExecutionFailed { command, code }) => {
                // Already up to date is not a failure here either.
                if outcome(code) == Outcome::UpToDate {
                    continue;
                }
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
            total,
            code: last_code,
        })
    }
}

/// Run a command with no input and its output discarded (logged at debug
/// level), forcing winget not to prompt. Returns its exit code.
fn run_quietly(backend: Backend, args: &[String]) -> io::Result<Option<i32>> {
    let mut args = args.to_vec();
    if backend == Backend::Winget && !args.iter().any(|a| a == "--disable-interactivity") {
        args.push("--disable-interactivity".into());
    }
    info!("executing in background {} {:?}", backend.program(), args);
    let output = Command::new(backend.program())
        .args(&args)
        .stdin(Stdio::null())
        .output()?;
    if log::log_enabled!(log::Level::Debug) {
        log::debug!(
            "{} -> {:?}\n{}{}",
            display(backend, &args),
            output.status.code(),
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    Ok(output.status.code())
}

/// Run the backend with inherited stdio; a non-zero exit becomes an error
/// carrying its exit code so ray can exit with it.
pub fn run(backend: Backend, args: &[String]) -> Result<()> {
    info!("executing {} {:?}", backend.program(), args);
    // Progress goes to stderr so stdout stays clean for pipes (`ray -Q | findstr x`).
    ui::progress(&display(backend, args));
    let status = spawn_error(backend, Command::new(backend.program()).args(args).status())?;
    if status.success() {
        Ok(())
    } else {
        Err(RayError::ExecutionFailed {
            command: display(backend, args),
            code: status.code(),
        })
    }
}

/// Run the backend and capture its stdout (stderr still reaches the terminal).
/// A non-zero exit is not an error: winget exits non-zero when nothing
/// matches, and callers treat an empty result as "nothing found".
pub fn capture(backend: Backend, args: &[String]) -> Result<String> {
    info!("capturing {} {:?}", backend.program(), args);
    let output = spawn_error(
        backend,
        Command::new(backend.program())
            .args(args)
            .stdin(Stdio::null())
            .stderr(Stdio::inherit())
            .output(),
    )?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn spawn_error<T>(backend: Backend, result: io::Result<T>) -> Result<T> {
    result.map_err(|e| spawn_failed(backend, e))
}

fn spawn_failed(backend: Backend, e: io::Error) -> RayError {
    match e.kind() {
        io::ErrorKind::NotFound => RayError::BackendMissing(backend),
        _ => RayError::Io(e),
    }
}

/// The command as a user would type it, quoting arguments that contain spaces.
pub fn display(backend: Backend, args: &[String]) -> String {
    let mut line = String::from(backend.name());
    for a in args {
        line.push(' ');
        if a.is_empty() || a.contains([' ', '\t', '"']) {
            line.push('"');
            line.push_str(&a.replace('"', "\\\""));
            line.push('"');
        } else {
            line.push_str(a);
        }
    }
    line
}

fn color_enabled() -> bool {
    std::env::var_os("NO_COLOR").is_none()
}

pub fn color_stdout() -> bool {
    color_enabled() && io::stdout().is_terminal()
}

pub fn color_stderr() -> bool {
    color_enabled() && io::stderr().is_terminal()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_quotes_spaces() {
        let args = ["install".to_string(), "Visual Studio".to_string()];
        assert_eq!(
            display(Backend::Winget, &args),
            r#"winget install "Visual Studio""#
        );
        assert_eq!(display(Backend::Scoop, &args[..1]), "scoop install");
    }

    #[test]
    fn outcomes_from_winget_codes() {
        let code = |c: u32| Some(c as i32);
        assert_eq!(outcome(Some(0)), Outcome::Done);
        assert_eq!(outcome(code(0x8A15_002B)), Outcome::UpToDate);
        assert_eq!(outcome(code(0x8A15_0061)), Outcome::UpToDate);
        assert_eq!(outcome(code(0x8A15_0109)), Outcome::RestartNeeded);
        assert_eq!(outcome(code(0x8A15_0041)), Outcome::NeedsAgreement);
        assert_eq!(
            outcome(code(0x8A15_0014)),
            Outcome::NotFound(code(0x8A15_0014))
        );
        assert_eq!(
            outcome(code(0x8A15_0101)),
            Outcome::Failed(code(0x8A15_0101))
        );
        assert_eq!(outcome(None), Outcome::Failed(None));
    }

    #[test]
    fn package_names_for_status_lines() {
        let a = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        assert_eq!(package_of(&a("install vim --scope user")), "vim");
        assert_eq!(
            package_of(&a("install --id Git.Git --exact --source winget")),
            "Git.Git"
        );
        assert_eq!(
            upgrade_command("Git.Git", &a("--include-unknown")).join(" "),
            "upgrade --id Git.Git --exact --include-unknown"
        );
        assert_eq!(seconds(Duration::from_secs(75)), "1m15s");
    }
}
