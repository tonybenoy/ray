//! Shell completion. `ray --completions powershell` prints a script that calls
//! back into `ray __complete`, which completes pacman operations itself and
//! asks winget (`winget complete`) for package names and options.

use crate::backend::Backend;
use crate::plan::{plan, Action, Env, Step};
use crate::{exec, RayError, Result};

const POWERSHELL: &str = r#"# ray completion for PowerShell. Add to your profile:
#   ray --completions powershell | Out-String | Invoke-Expression
Register-ArgumentCompleter -Native -CommandName ray, ray.exe -ScriptBlock {
    param($wordToComplete, $commandAst, $cursorPosition)
    $line = $commandAst.Extent.Text
    $pos = $cursorPosition - $commandAst.Extent.StartOffset
    ray __complete $pos $line 2>$null | ForEach-Object {
        [System.Management.Automation.CompletionResult]::new($_, $_, 'ParameterValue', $_)
    }
}
"#;

/// Operations and ray options offered for the first argument.
const FIRST: &[&str] = &[
    "-S",
    "-Ss",
    "-Ssq",
    "-Si",
    "-Sw",
    "-Sy",
    "-Syu",
    "-Syyu",
    "-R",
    "-Rns",
    "-Q",
    "-Qs",
    "-Qi",
    "-Qu",
    "-Qq",
    "-Qo",
    "-Sc",
    "-Yc",
    "-Ps",
    "--sync",
    "--remove",
    "--query",
    "--show",
    "--help",
    "--version",
    "--self-update",
    "--completions",
    "--dry-run",
    "--backend",
    "--parallel",
];

/// Long options offered after an operation.
const LONG: &[&str] = &[
    "--noconfirm",
    "--needed",
    "--refresh",
    "--sysupgrade",
    "--search",
    "--info",
    "--quiet",
    "--downloadonly",
    "--nosave",
    "--recursive",
    "--upgrades",
    "--explicit",
    "--owns",
    "--stats",
    "--clean",
    "--dry-run",
    "--parallel",
];

pub fn script(shell: &str) -> Result<&'static str> {
    match shell.to_ascii_lowercase().as_str() {
        "powershell" | "pwsh" => Ok(POWERSHELL),
        other => Err(RayError::Unsupported(format!(
            "completions for '{other}': only powershell is supported"
        ))),
    }
}

/// Print completions for `line` (the whole command line) at `position`.
pub fn complete(position: usize, line: &str) -> Result<()> {
    let env = std::env::var("RAY_BACKEND").ok();
    for c in candidates(position, line, env.as_deref(), &winget_complete)? {
        println!("{c}");
    }
    Ok(())
}

fn winget_complete(word: &str, line: &str) -> Vec<String> {
    let args: Vec<String> = [
        "complete",
        "--word",
        word,
        "--commandline",
        line,
        "--position",
        &line.chars().count().to_string(),
    ]
    .map(String::from)
    .to_vec();
    exec::capture(Backend::Winget, &args)
        .map(|out| {
            out.lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// The completions, with winget's completer injected for testing.
fn candidates(
    position: usize,
    line: &str,
    env_backend: Option<&str>,
    winget: &dyn Fn(&str, &str) -> Vec<String>,
) -> Result<Vec<String>> {
    let mut before: String = line.chars().take(position).collect();
    // PowerShell hands over the command without trailing spaces; a cursor past
    // the end means a new, empty word.
    if position > line.chars().count() {
        before.push(' ');
    }
    let mut words: Vec<String> = before.split_whitespace().map(String::from).collect();
    let current = if before.ends_with(char::is_whitespace) || words.is_empty() {
        String::new()
    } else {
        words.pop().unwrap_or_default()
    };
    if !words.is_empty() {
        words.remove(0); // the program name
    }

    if words.last().map(String::as_str) == Some("--backend") {
        return Ok(["winget", "scoop", "choco"]
            .iter()
            .filter(|b| b.starts_with(current.as_str()))
            .map(|b| b.to_string())
            .collect());
    }

    // ray's own options may appear anywhere; drop them, noting the backend.
    let mut backend = env_backend
        .and_then(|b| Backend::from_name(b).ok())
        .unwrap_or_default();
    let mut rest = Vec::new();
    let mut iter = words.into_iter();
    while let Some(w) = iter.next() {
        match w.as_str() {
            "--dry-run" => {}
            "--parallel" => {
                iter.next();
            }
            _ if w.starts_with("--parallel=") => {}
            "--backend" => {
                if let Some(b) = iter.next().and_then(|b| Backend::from_name(&b).ok()) {
                    backend = b;
                }
            }
            _ => match w.strip_prefix("--backend=") {
                Some(b) => backend = Backend::from_name(b).unwrap_or(backend),
                None => rest.push(w),
            },
        }
    }
    let matching = |list: &[&str]| -> Vec<String> {
        list.iter()
            .filter(|c| c.starts_with(current.as_str()))
            .map(|c| c.to_string())
            .collect()
    };

    let Some(first) = rest.first() else {
        if current.starts_with('-') || current.is_empty() {
            return Ok(matching(FIRST));
        }
        return Ok(Vec::new());
    };
    if first == "--completions" {
        return Ok(vec!["powershell".into()]);
    }
    if backend != Backend::Winget {
        return Ok(Vec::new()); // scoop and choco have no completion protocol
    }

    // Which winget command this is: plan it with a stand-in package name.
    let probe = vec![first.clone(), "ray-completion-probe".into()];
    let winget_prefix = match plan(&probe, Env::default()) {
        Ok(Action::Run { steps, .. }) => steps.iter().rev().find_map(|s| match s {
            Step::Exec(args) => Some(args[..args.len() - 1].to_vec()),
            _ => None,
        }),
        // -Qo completes file paths: return nothing so the shell falls back to files.
        Ok(Action::Owns { .. }) => return Ok(Vec::new()),
        _ => None,
    };
    let Some(mut winget_args) = winget_prefix else {
        return Ok(Vec::new());
    };

    let mut out = Vec::new();
    if current.starts_with("--") && rest.len() == 1 {
        out.extend(matching(LONG));
    }
    winget_args.extend(rest[1..].iter().cloned());
    let mut winget_line = format!("winget {}", winget_args.join(" "));
    winget_line.push(' ');
    winget_line.push_str(&current);
    out.extend(winget(&current, &winget_line));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn complete_with(line: &str) -> (Vec<String>, Option<String>) {
        let seen = RefCell::new(None);
        let fake = |word: &str, l: &str| {
            *seen.borrow_mut() = Some(l.to_string());
            vec![format!("{word}-pkg")]
        };
        let got = candidates(line.chars().count(), line, None, &fake).unwrap();
        (got, seen.into_inner())
    }

    #[test]
    fn first_argument_offers_operations() {
        let (got, called) = complete_with("ray -S");
        assert!(got.contains(&"-Syu".to_string()));
        assert!(!got.contains(&"-R".to_string()));
        assert!(called.is_none());
        assert!(complete_with("ray ").0.contains(&"-Ps".to_string()));
    }

    #[test]
    fn packages_come_from_winget_with_the_mapped_command() {
        let (got, called) = complete_with("ray -S neov");
        assert_eq!(got, ["neov-pkg"]);
        assert_eq!(called.as_deref(), Some("winget install neov"));
        let (_, called) = complete_with("ray -Rns ");
        assert_eq!(called.as_deref(), Some("winget uninstall --purge "));
        let (_, called) = complete_with("ray --dry-run -Qi gi");
        assert_eq!(called.as_deref(), Some("winget show gi"));
        let (_, called) = complete_with("ray pin ");
        assert_eq!(called.as_deref(), Some("winget pin "));
    }

    #[test]
    fn long_options_and_files() {
        let (got, _) = complete_with("ray -S --noc");
        assert!(got.contains(&"--noconfirm".to_string()));
        assert_eq!(complete_with("ray -Qo C:\\").0, Vec::<String>::new());
        assert_eq!(complete_with("ray --backend sc").0, ["scoop"]);
    }

    #[test]
    fn cursor_past_the_end_starts_a_new_word() {
        let fake = |_: &str, l: &str| vec![l.to_string()];
        assert!(candidates(4, "ray", None, &fake)
            .unwrap()
            .contains(&"-Syu".to_string()));
        assert_eq!(
            candidates(7, "ray -S", None, &fake).unwrap(),
            ["winget install "]
        );
    }

    #[test]
    fn completion_stops_at_cursor() {
        let fake = |_: &str, l: &str| vec![l.to_string()];
        let got = candidates(9, "ray -S ne trailing", None, &fake).unwrap();
        assert_eq!(got, ["winget install ne"]);
    }
}
