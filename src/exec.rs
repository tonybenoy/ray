//! Running the package manager.

use crate::backend::Backend;
use crate::plan::Step;
use crate::{ui, RayError, Result};
use log::info;
use std::io::{self, IsTerminal};
use std::process::{Command, Stdio};

/// Run each step in order, stopping at the first failure. With `dry_run`,
/// print the commands instead of running them (and skip confirmations).
pub fn run_all(backend: Backend, steps: &[Step], dry_run: bool) -> Result<()> {
    let mut skip_next = false;
    for step in steps {
        match step {
            Step::ConfirmUpgrade if dry_run => {}
            Step::ConfirmUpgrade => skip_next = !ui::confirm_upgrade(backend)?,
            Step::Exec(_) if std::mem::take(&mut skip_next) => {}
            Step::Exec(args) if dry_run => println!("{}", display(backend, args)),
            Step::Exec(args) => run(backend, args)?,
        }
    }
    Ok(())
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
    result.map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => RayError::BackendMissing(backend),
        _ => RayError::Io(e),
    })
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
}
