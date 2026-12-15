//! Running winget.

use crate::{RayError, Result};
use log::info;
use std::io::{self, IsTerminal};
use std::process::{Command, Stdio};

pub const WINGET: &str = "winget";

/// Run each invocation in order, stopping at the first failure. With
/// `dry_run`, print the commands instead of running them.
pub fn run_all(invocations: &[Vec<String>], dry_run: bool) -> Result<()> {
    for args in invocations {
        if dry_run {
            println!("{}", display(args));
        } else {
            run(args)?;
        }
    }
    Ok(())
}

/// Run winget with inherited stdio; a non-zero exit becomes an error carrying
/// winget's exit code so ray can exit with it.
fn run(args: &[String]) -> Result<()> {
    info!("executing {:?}", args);
    // Progress goes to stderr so stdout stays clean for pipes (`ray -Q | findstr x`).
    if color_stderr() {
        eprintln!("\x1b[1;34m::\x1b[0m \x1b[1m{}\x1b[0m", display(args));
    } else {
        eprintln!(":: {}", display(args));
    }
    let status = spawn_error(Command::new(WINGET).args(args).status())?;
    if status.success() {
        Ok(())
    } else {
        Err(RayError::ExecutionFailed {
            command: display(args),
            code: status.code(),
        })
    }
}

/// Run winget and capture its stdout (stderr still reaches the terminal).
pub fn capture(args: &[String]) -> Result<String> {
    info!("capturing {:?}", args);
    let output = spawn_error(
        Command::new(WINGET)
            .args(args)
            .stdin(Stdio::null())
            .stderr(Stdio::inherit())
            .output(),
    )?;
    // winget exits non-zero when nothing matches; the caller handles an empty table.
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn spawn_error<T>(result: io::Result<T>) -> Result<T> {
    result.map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => RayError::WingetMissing,
        _ => RayError::Io(e),
    })
}

/// The command as a user would type it, quoting arguments that contain spaces.
pub fn display(args: &[String]) -> String {
    let mut line = String::from(WINGET);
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
        assert_eq!(display(&args), r#"winget install "Visual Studio""#);
    }
}
