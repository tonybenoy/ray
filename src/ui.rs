//! What ray itself prints: progress lines, prompts and reports, in pacman's style.

use crate::backend::{Backend, NameQuery};
use crate::exec::{color_stderr, color_stdout};
use crate::query::{self, Upgrade};
use crate::{RayError, Result};
use std::io::{self, BufRead, Write};

const BOLD: &str = "\x1b[1m";
const BLUE: &str = "\x1b[1;34m";
const GREEN: &str = "\x1b[1;32m";
const RED: &str = "\x1b[1;31m";
const RESET: &str = "\x1b[0m";

/// `:: message` on stderr.
pub fn progress(msg: &str) {
    if color_stderr() {
        eprintln!("{BLUE}::{RESET} {BOLD}{msg}{RESET}");
    } else {
        eprintln!(":: {msg}");
    }
}

/// An indented status line on stderr, such as ` (2/5) Git.Git  installed`.
pub fn status(counter: &str, msg: &str) {
    if color_stderr() {
        eprintln!(" {GREEN}{counter}{RESET} {msg}");
    } else {
        eprintln!(" {counter} {msg}");
    }
}

pub fn error(msg: &str) {
    if color_stderr() {
        eprintln!("{RED}error:{RESET} {msg}");
    } else {
        eprintln!("error: {msg}");
    }
}

/// Read one line from stdin. `None` at end of input.
pub fn read_line() -> Result<Option<String>> {
    let mut line = String::new();
    let n = io::stdin().lock().read_line(&mut line)?;
    Ok((n > 0).then_some(line))
}

/// Ask a yes/no question on stdout; Enter (or end of input) means yes, as in pacman.
pub fn ask_yes(question: &str) -> Result<bool> {
    if color_stdout() {
        print!("{BLUE}::{RESET} {BOLD}{question} [Y/n]{RESET} ");
    } else {
        print!(":: {question} [Y/n] ");
    }
    io::stdout().flush()?;
    let answer = read_line()?.unwrap_or_default();
    Ok(matches!(
        answer.trim().to_ascii_lowercase().as_str(),
        "" | "y" | "yes"
    ))
}

/// Before a full upgrade: list what would change and ask, like pacman.
/// Returns the upgrades to go ahead with: none when there is nothing to do,
/// and [`RayError::Aborted`] when the answer is no.
pub fn confirm_upgrade(backend: Backend) -> Result<Vec<Upgrade>> {
    progress("Starting full system upgrade...");
    let upgrades = query::upgrades(backend)?;
    if upgrades.is_empty() {
        println!(" there is nothing to do");
        return Ok(upgrades);
    }
    let width = upgrades.iter().map(|u| u.id.len()).max().unwrap_or(0);
    let color = color_stdout();
    println!();
    if color {
        println!("{BOLD}Packages ({}){RESET}", upgrades.len());
    } else {
        println!("Packages ({})", upgrades.len());
    }
    for u in &upgrades {
        let change = match (u.from.is_empty(), u.to.is_empty()) {
            (false, false) => format!("{} -> {}", u.from, u.to),
            (false, true) => u.from.clone(),
            _ => String::new(),
        };
        if color {
            println!("    {BOLD}{:<width$}{RESET}  {GREEN}{change}{RESET}", u.id);
        } else {
            println!("    {:<width$}  {change}", u.id);
        }
    }
    println!();
    if ask_yes("Proceed with installation?")? {
        Ok(upgrades)
    } else {
        Err(RayError::Aborted)
    }
}

/// `-Qq` and friends.
pub fn print_names(backend: Backend, query: NameQuery, args: &[String]) -> Result<()> {
    let names = query::names(backend, query, args)?;
    if names.is_empty() && query != NameQuery::Installed {
        // pacman -Quq / -Ssq exit 1 when nothing matches.
        return Err(RayError::Quiet);
    }
    let stdout = io::stdout();
    let mut out = stdout.lock();
    for n in names {
        writeln!(out, "{n}")?;
    }
    Ok(())
}

/// `-Ps`, after yay's: a short summary of the installation.
pub fn print_stats(backend: Backend) -> Result<()> {
    let installed = query::names(backend, NameQuery::Installed, &[])?;
    let upgrades = query::upgrades(backend)?;
    let sources = query::sources(backend)?;
    let version = query::version(backend)?;
    let line = |label: &str, value: String| {
        if color_stdout() {
            println!("{BLUE}==>{RESET} {BOLD}{label}:{RESET} {value}");
        } else {
            println!("==> {label}: {value}");
        }
    };
    line("ray version", env!("CARGO_PKG_VERSION").to_string());
    line("Backend", format!("{} {version}", backend.name()));
    line("Total installed packages", installed.len().to_string());
    line("Packages with upgrades", upgrades.len().to_string());
    line("Sources", sources.join(", "));
    Ok(())
}
