//! `-Qo`: which package owns a file.
//!
//! Windows keeps no file database, so ownership is inferred from where the file
//! lives: winget's portable package folders (named after the package id),
//! scoop's apps and shims, Chocolatey's lib folder, and otherwise the install
//! locations programs register for Add/Remove Programs.

use crate::{RayError, Result};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owner {
    pub name: String,
    pub version: String,
    /// Which package manager or registry the answer came from.
    pub via: &'static str,
}

impl std::fmt::Display for Owner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name)?;
        if !self.version.is_empty() {
            write!(f, " {}", self.version)?;
        }
        write!(f, " ({})", self.via)
    }
}

/// A registered install location, from the Uninstall registry keys.
#[derive(Debug, Clone)]
pub struct Installed {
    pub dir: String, // lower-case, no trailing separator
    pub name: String,
    pub version: String,
}

pub fn run(paths: &[String]) -> Result<()> {
    let registry = registry_entries();
    let mut missing = false;
    for p in paths {
        let Some(full) = resolve(p) else {
            crate::ui::error(&format!(
                "failed to find '{p}' in PATH: No such file or directory"
            ));
            missing = true;
            continue;
        };
        let shown = display_path(&full);
        match owner(&full, &registry) {
            Some(o) => println!("{shown} is owned by {o}"),
            None => {
                crate::ui::error(&format!("No package owns {shown}"));
                missing = true;
            }
        }
    }
    if missing {
        Err(RayError::Quiet)
    } else {
        Ok(())
    }
}

/// An existing file, or like pacman a command name looked up on PATH.
fn resolve(arg: &str) -> Option<PathBuf> {
    let path = Path::new(arg);
    if path.exists() {
        return Some(canonical(path));
    }
    if arg.contains(['\\', '/']) {
        return None;
    }
    let exts: Vec<String> = std::env::var("PATHEXT")
        .unwrap_or_else(|_| ".EXE;.CMD;.BAT;.COM".into())
        .split(';')
        .map(|e| e.to_ascii_lowercase())
        .collect();
    for dir in std::env::split_paths(&std::env::var_os("PATH")?) {
        let direct = dir.join(arg);
        if direct.is_file() {
            return Some(canonical(&direct));
        }
        for ext in &exts {
            let candidate = dir.join(format!("{arg}{ext}"));
            if candidate.is_file() {
                return Some(canonical(&candidate));
            }
        }
    }
    None
}

/// Follow links (winget's Links folder holds symlinks), keep a plain path.
fn canonical(path: &Path) -> PathBuf {
    let full = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    PathBuf::from(display_path(&full))
}

fn display_path(path: &Path) -> String {
    let s = path.to_string_lossy();
    s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
}

/// The package owning `path`, from its location.
pub fn owner(path: &Path, registry: &[Installed]) -> Option<Owner> {
    let lower = display_path(path).to_ascii_lowercase().replace('/', "\\");

    // winget portable: ...\Microsoft\WinGet\Packages\<Id>_<Source>_<hash>\...
    if let Some(dir) = component_after(&lower, r"\microsoft\winget\packages\") {
        let original = &display_path(path)[lower.find(&dir).unwrap_or(0)..][..dir.len()];
        let id = original.split('_').next().unwrap_or(original);
        return Some(Owner {
            name: id.to_string(),
            version: String::new(),
            via: "winget",
        });
    }
    // scoop: ...\scoop\apps\<app>\<version>\...; shims point into apps.
    if let Some(target) = scoop_shim_target(path) {
        return owner(&target, registry);
    }
    if let Some(app) = component_after(&lower, r"\scoop\apps\") {
        let rest = &lower[lower.find(&format!(r"\scoop\apps\{app}\")).unwrap_or(0)..];
        let version = rest.split('\\').nth(4).unwrap_or("");
        return Some(Owner {
            name: app,
            version: if version == "current" {
                String::new()
            } else {
                version.to_string()
            },
            via: "scoop",
        });
    }
    // Chocolatey: C:\ProgramData\chocolatey\lib\<package>\...
    if let Some(pkg) = component_after(&lower, r"\chocolatey\lib\") {
        return Some(Owner {
            name: pkg,
            version: String::new(),
            via: "choco",
        });
    }
    // Otherwise the most specific registered install location containing it.
    registry
        .iter()
        .filter(|e| lower.starts_with(&e.dir) && lower[e.dir.len()..].starts_with('\\'))
        .max_by_key(|e| e.dir.len())
        .map(|e| Owner {
            name: e.name.clone(),
            version: e.version.clone(),
            via: "installed program",
        })
}

/// The path component right after `marker`, if `path` contains it and continues.
fn component_after(path: &str, marker: &str) -> Option<String> {
    let start = path.find(marker)? + marker.len();
    let rest = &path[start..];
    let end = rest.find('\\')?;
    (end > 0).then(|| rest[..end].to_string())
}

/// scoop's shims are small launchers next to a `<name>.shim` file whose
/// `path = "..."` line names the real executable.
fn scoop_shim_target(path: &Path) -> Option<PathBuf> {
    let lower = path.to_string_lossy().to_ascii_lowercase();
    if !lower.contains(r"\scoop\shims\") {
        return None;
    }
    let shim = path.with_extension("shim");
    let text = std::fs::read_to_string(shim).ok()?;
    let line = text.lines().find(|l| l.trim_start().starts_with("path"))?;
    let value = line.split_once('=')?.1.trim().trim_matches('"');
    Some(PathBuf::from(value))
}

/// Folders too broad to say a program owns everything in them.
fn too_broad(dir: &str) -> bool {
    let env = |k: &str| std::env::var(k).unwrap_or_default().to_ascii_lowercase();
    let system_root = env("SystemRoot");
    let broad = [
        env("ProgramFiles"),
        env("ProgramFiles(x86)"),
        env("ProgramData"),
        env("LOCALAPPDATA"),
        env("APPDATA"),
        env("USERPROFILE"),
        format!("{}\\programs", env("LOCALAPPDATA")),
    ];
    dir.len() <= 3 // drive root
        || broad.iter().any(|b| !b.is_empty() && dir == b)
        || (!system_root.is_empty() && dir.starts_with(&system_root))
}

/// A directory from a registry value: InstallLocation as is, or the folder of
/// a DisplayIcon such as `"C:\App\app.exe",0`.
pub fn normalise_dir(value: &str, is_file: bool) -> Option<String> {
    let mut v = value.trim().trim_matches('"').to_string();
    if is_file {
        if let Some((path, index)) = v.rsplit_once(',') {
            if index.trim().parse::<i32>().is_ok() {
                v = path.trim().trim_matches('"').to_string();
            }
        }
        v = Path::new(&v).parent()?.to_string_lossy().into_owned();
    }
    let dir = v
        .trim_end_matches(['\\', '/'])
        .replace('/', "\\")
        .to_ascii_lowercase();
    (!dir.is_empty() && !too_broad(&dir)).then_some(dir)
}

#[cfg(windows)]
fn registry_entries() -> Vec<Installed> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;

    const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
    const UNINSTALL_32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";

    let mut out = Vec::new();
    for (hive, path) in [
        (HKEY_LOCAL_MACHINE, UNINSTALL),
        (HKEY_LOCAL_MACHINE, UNINSTALL_32),
        (HKEY_CURRENT_USER, UNINSTALL),
    ] {
        let Ok(root) = RegKey::predef(hive).open_subkey(path) else {
            continue;
        };
        for name in root.enum_keys().flatten() {
            let Ok(key) = root.open_subkey(&name) else {
                continue;
            };
            let get = |v: &str| key.get_value::<String, _>(v).unwrap_or_default();
            let display = get("DisplayName");
            if display.is_empty() {
                continue;
            }
            let dir = normalise_dir(&get("InstallLocation"), false)
                .or_else(|| normalise_dir(&get("DisplayIcon"), true));
            if let Some(dir) = dir {
                out.push(Installed {
                    dir,
                    name: display,
                    version: get("DisplayVersion"),
                });
            }
        }
    }
    out
}

#[cfg(not(windows))]
fn registry_entries() -> Vec<Installed> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> PathBuf {
        PathBuf::from(s)
    }

    #[test]
    fn winget_portable_id_keeps_case() {
        let o = owner(
            &p(r"C:\Users\me\AppData\Local\Microsoft\WinGet\Packages\Neovim.Neovim_Microsoft.Winget.Source_8wekyb3d8bbwe\bin\nvim.exe"),
            &[],
        )
        .unwrap();
        assert_eq!(o.name, "Neovim.Neovim");
        assert_eq!(o.via, "winget");
    }

    #[test]
    fn scoop_and_choco_paths() {
        let o = owner(&p(r"C:\Users\me\scoop\apps\git\2.46.0\bin\git.exe"), &[]).unwrap();
        assert_eq!(
            (o.name.as_str(), o.version.as_str(), o.via),
            ("git", "2.46.0", "scoop")
        );
        let o = owner(&p(r"C:\Users\me\scoop\apps\git\current\bin\git.exe"), &[]).unwrap();
        assert_eq!(o.version, "");
        let o = owner(
            &p(r"C:\ProgramData\chocolatey\lib\ripgrep\tools\rg.exe"),
            &[],
        )
        .unwrap();
        assert_eq!((o.name.as_str(), o.via), ("ripgrep", "choco"));
    }

    #[test]
    fn registry_longest_prefix_wins() {
        let reg = vec![
            Installed {
                dir: r"c:\tools".into(),
                name: "Tools".into(),
                version: "1".into(),
            },
            Installed {
                dir: r"c:\tools\git".into(),
                name: "Git".into(),
                version: "2.46".into(),
            },
        ];
        let o = owner(&p(r"C:\Tools\Git\bin\git.exe"), &reg).unwrap();
        assert_eq!(o.to_string(), "Git 2.46 (installed program)");
        // A sibling folder that merely shares a prefix is not inside it.
        assert_eq!(
            owner(&p(r"C:\Tools\Gitea\gitea.exe"), &reg).unwrap().name,
            "Tools"
        );
        assert!(owner(&p(r"D:\elsewhere\x.exe"), &reg).is_none());
    }

    #[test]
    fn registry_dirs() {
        assert_eq!(
            normalise_dir(r#""C:\Program Files\Git\git-bash.exe",0"#, true).as_deref(),
            Some(r"c:\program files\git")
        );
        assert_eq!(
            normalise_dir(r"C:\Program Files\Git\", false).as_deref(),
            Some(r"c:\program files\git")
        );
        assert_eq!(normalise_dir(r"C:\", false), None);
        assert_eq!(normalise_dir("", false), None);
    }
}
