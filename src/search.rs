//! yay-style interactive install: `ray <term>` searches, lists numbered results
//! and installs the ones you pick.

use crate::backend::{Backend, NameQuery};
use crate::exec::{self, color_stdout};
use crate::plan::Step;
use crate::query::{self, Package};
use crate::{ui, RayError, Result};
use std::collections::HashSet;
use std::io::{self, Write};
use std::thread;

/// Search, let the user pick, then install the picks.
pub fn interactive(backend: Backend, terms: &[String], dry_run: bool, jobs: usize) -> Result<()> {
    // Look up what is installed while the search runs, to mark it like yay.
    let installed = thread::spawn(move || query::names(backend, NameQuery::Installed, &[]));
    let packages = query::search(backend, terms)?;
    let installed: HashSet<String> = installed
        .join()
        .ok()
        .and_then(|r| r.ok())
        .unwrap_or_default()
        .into_iter()
        .map(|id| id.to_ascii_lowercase())
        .collect();

    if packages.is_empty() {
        return Err(RayError::NotFound(format!(
            "no packages found matching '{}'",
            terms.join(" ")
        )));
    }

    print_results(&packages, &installed);
    print!("==> Packages to install (eg: 1 2 3, 1-3 or ^4): ");
    io::stdout().flush()?;
    let line = ui::read_line()?.unwrap_or_default();

    let picks = parse_selection(&line, packages.len())?;
    if picks.is_empty() {
        println!(" there is nothing to do");
        return Ok(());
    }
    let commands: Vec<Vec<String>> = picks
        .iter()
        .map(|&n| {
            let p = &packages[n - 1];
            backend.install_exact(&p.id, &p.source)
        })
        .collect();
    // Several picks install side by side with winget, like `ray -S a b`.
    let steps = if backend == Backend::Winget && jobs > 1 && commands.len() > 1 {
        vec![Step::Parallel { jobs, commands }]
    } else {
        commands.into_iter().map(Step::Exec).collect()
    };
    exec::run_all(backend, &steps, dry_run)
}

/// yay lists the best match last, right above the prompt, numbered 1.
fn print_results(packages: &[Package], installed: &HashSet<String>) {
    let color = color_stdout();
    for (i, p) in packages.iter().enumerate().rev() {
        let n = i + 1;
        let is_installed = installed.contains(&p.id.to_ascii_lowercase());
        let source = if p.source.is_empty() {
            String::new()
        } else {
            format!("{}/", p.source)
        };
        if color {
            let mark = if is_installed {
                " \x1b[1;36m(Installed)\x1b[0m"
            } else {
                ""
            };
            println!(
                "\x1b[35m{n}\x1b[0m \x1b[1;34m{source}\x1b[0m\x1b[1m{}\x1b[0m \x1b[1;32m{}\x1b[0m{mark}",
                p.id, p.version
            );
        } else {
            let mark = if is_installed { " (Installed)" } else { "" };
            println!("{n} {source}{} {}{mark}", p.id, p.version);
        }
        if p.name != p.id {
            println!("    {}", p.name);
        }
    }
}

/// Parse a yay-style selection: numbers, ranges (`1-3`) and exclusions (`^4`,
/// `^2-3`), separated by spaces or commas. Only exclusions means "all but".
/// Returns 1-based indices in ascending order.
pub fn parse_selection(input: &str, count: usize) -> Result<Vec<usize>> {
    let mut include = Vec::new();
    let mut exclude = Vec::new();
    for token in input
        .split([' ', ',', '\t', '\r', '\n'])
        .filter(|t| !t.is_empty())
    {
        let (list, spec) = match token.strip_prefix('^') {
            Some(rest) => (&mut exclude, rest),
            None => (&mut include, token),
        };
        let bad = || RayError::InvalidArguments(format!("invalid selection '{token}'"));
        let (lo, hi) = match spec.split_once('-') {
            Some((a, b)) => (a.parse().map_err(|_| bad())?, b.parse().map_err(|_| bad())?),
            None => {
                let n: usize = spec.parse().map_err(|_| bad())?;
                (n, n)
            }
        };
        if lo == 0 || hi > count || lo > hi {
            return Err(RayError::InvalidArguments(format!(
                "'{token}' is out of range 1-{count}"
            )));
        }
        list.extend(lo..=hi);
    }
    if include.is_empty() && !exclude.is_empty() {
        include.extend(1..=count);
    }
    include.sort_unstable();
    include.dedup();
    include.retain(|n| !exclude.contains(n));
    Ok(include)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection() {
        assert_eq!(parse_selection("1 3", 5).unwrap(), [1, 3]);
        assert_eq!(parse_selection("1-3,5", 5).unwrap(), [1, 2, 3, 5]);
        assert_eq!(parse_selection("^2", 4).unwrap(), [1, 3, 4]);
        assert_eq!(parse_selection("1-4 ^2-3", 5).unwrap(), [1, 4]);
        assert_eq!(parse_selection("\n", 5).unwrap(), Vec::<usize>::new());
        assert!(parse_selection("6", 5).is_err());
        assert!(parse_selection("0", 5).is_err());
        assert!(parse_selection("a", 5).is_err());
    }
}
