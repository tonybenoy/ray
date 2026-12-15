//! yay-style interactive install: `ray <term>` searches, lists numbered results
//! and installs the ones you pick.

use crate::{exec, RayError, Result};
use std::io::{self, BufRead, Write};

/// One row of `winget search` output.
#[derive(Debug, PartialEq, Eq, Clone)]
pub struct Package {
    pub name: String,
    pub id: String,
    pub version: String,
    pub source: String,
}

/// Search, let the user pick, then install the picks.
pub fn interactive(terms: &[String], dry_run: bool) -> Result<()> {
    let mut args = vec!["search".to_string()];
    args.extend(terms.iter().cloned());
    args.push("--accept-source-agreements".into());
    let output = exec::capture(&args)?;

    let packages = parse_table(&output);
    if packages.is_empty() {
        return Err(RayError::NotFound(format!(
            "no packages found matching '{}'",
            terms.join(" ")
        )));
    }

    print_results(&packages);
    print!("==> Packages to install (eg: 1 2 3, 1-3 or ^4): ");
    io::stdout().flush()?;
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line)?;

    let picks = parse_selection(&line, packages.len())?;
    if picks.is_empty() {
        println!(" there is nothing to do");
        return Ok(());
    }
    let invocations: Vec<Vec<String>> = picks
        .iter()
        .map(|&n| {
            let p = &packages[n - 1];
            let mut inv = vec![
                "install".into(),
                "--id".into(),
                p.id.clone(),
                "--exact".into(),
            ];
            if !p.source.is_empty() {
                inv.extend(["--source".into(), p.source.clone()]);
            }
            inv
        })
        .collect();
    exec::run_all(&invocations, dry_run)
}

/// yay lists the best match last, right above the prompt, numbered 1.
fn print_results(packages: &[Package]) {
    let color = exec::color_stdout();
    for (i, p) in packages.iter().enumerate().rev() {
        let n = i + 1;
        if color {
            println!(
                "\x1b[35m{n}\x1b[0m \x1b[1;34m{}/\x1b[0m\x1b[1m{}\x1b[0m \x1b[1;32m{}\x1b[0m",
                p.source, p.id, p.version
            );
        } else {
            println!("{n} {}/{} {}", p.source, p.id, p.version);
        }
        println!("    {}", p.name);
    }
}

/// Parse winget's fixed-width table. Columns are found from the header line
/// (the one directly above the `-----` rule), measured in display columns so
/// that names with wide characters do not shift the columns after them.
pub fn parse_table(output: &str) -> Vec<Package> {
    let lines: Vec<&str> = output.lines().map(|l| l.trim_end_matches('\r')).collect();
    let Some(rule) = lines
        .iter()
        .position(|l| l.len() >= 10 && l.chars().all(|c| c == '-'))
    else {
        return Vec::new();
    };
    let Some(header) = rule.checked_sub(1).map(|i| lines[i]) else {
        return Vec::new();
    };
    // The header may follow progress-spinner noise on the same line.
    let header = header.rsplit('\r').next().unwrap_or(header);
    let columns = header_columns(header);
    let col = |name: &str| columns.iter().position(|(n, _)| n == name);
    let (Some(id_col), Some(ver_col)) = (col("Id"), col("Version")) else {
        return Vec::new();
    };
    let source_col = col("Source");

    lines[rule + 1..]
        .iter()
        .filter(|l| !l.trim().is_empty())
        .filter_map(|line| {
            let cells = split_by_width(line, &columns);
            let id = cells[id_col].clone();
            if id.is_empty() || id.contains(' ') {
                return None; // footer text such as "<n> upgrades available."
            }
            Some(Package {
                name: cells[0].clone(),
                id,
                version: cells[ver_col].clone(),
                source: source_col.map(|i| cells[i].clone()).unwrap_or_default(),
            })
        })
        .collect()
}

/// (column name, starting display column) for each header word.
fn header_columns(header: &str) -> Vec<(String, usize)> {
    let mut cols = Vec::new();
    let mut width = 0;
    let mut start: Option<(usize, String)> = None;
    for c in header.chars() {
        if c == ' ' {
            if let Some((s, name)) = start.take() {
                cols.push((name, s));
            }
        } else {
            start
                .get_or_insert_with(|| (width, String::new()))
                .1
                .push(c);
        }
        width += char_width(c);
    }
    if let Some((s, name)) = start {
        cols.push((name, s));
    }
    cols
}

fn split_by_width(line: &str, columns: &[(String, usize)]) -> Vec<String> {
    let mut cells = vec![String::new(); columns.len()];
    let mut width = 0;
    for c in line.chars() {
        let idx = columns
            .iter()
            .rposition(|(_, start)| *start <= width)
            .unwrap_or(0);
        cells[idx].push(c);
        width += char_width(c);
    }
    cells.iter().map(|s| s.trim().to_string()).collect()
}

/// Terminal width of a character: 2 for East Asian wide/fullwidth and emoji.
fn char_width(c: char) -> usize {
    match c as u32 {
        0x1100..=0x115F
        | 0x2E80..=0x303E
        | 0x3041..=0x33FF
        | 0x3400..=0x4DBF
        | 0x4E00..=0x9FFF
        | 0xA000..=0xA4CF
        | 0xAC00..=0xD7A3
        | 0xF900..=0xFAFF
        | 0xFE30..=0xFE4F
        | 0xFF00..=0xFF60
        | 0xFFE0..=0xFFE6
        | 0x1F300..=0x1F64F
        | 0x1F900..=0x1F9FF
        | 0x20000..=0x3FFFD => 2,
        _ => 1,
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

    const SAMPLE: &str =
        "Name                     Id                   Version  Match            Source\r\n\
---------------------------------------------------------------------------------\r\n\
Mozilla Firefox (en-US)  Mozilla.Firefox      162.0    Moniker: firefox winget\r\n\
Firefox Nightly          Mozilla.Firefox.Nig… 163.0a1                   winget\r\n\
火狐浏览器               Mozilla.Firefox.zh   162.0                     winget\r\n";

    #[test]
    fn parses_winget_table() {
        let pkgs = parse_table(SAMPLE);
        assert_eq!(pkgs.len(), 3);
        assert_eq!(
            pkgs[0],
            Package {
                name: "Mozilla Firefox (en-US)".into(),
                id: "Mozilla.Firefox".into(),
                version: "162.0".into(),
                source: "winget".into(),
            }
        );
        assert_eq!(pkgs[1].version, "163.0a1");
        // Wide characters in the name must not shift the Id column.
        assert_eq!(pkgs[2].name, "火狐浏览器");
        assert_eq!(pkgs[2].id, "Mozilla.Firefox.zh");
    }

    #[test]
    fn parses_header_after_spinner_noise() {
        let noisy = format!("   - \r   \\ \r{SAMPLE}");
        assert_eq!(parse_table(&noisy).len(), 3);
    }

    #[test]
    fn no_table_means_no_results() {
        assert!(parse_table("No package found matching input criteria.\r\n").is_empty());
    }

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
