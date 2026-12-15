//! ray: pacman/yay-style commands for winget (or scoop, or Chocolatey).

use std::{fmt, io};

pub mod backend;
pub mod clean;
pub mod completions;
pub mod exec;
pub mod owns;
pub mod plan;
pub mod query;
pub mod search;
pub mod self_update;
pub mod table;
pub mod ui;

#[derive(Debug)]
pub enum RayError {
    /// The command line cannot be mapped.
    InvalidArguments(String),
    /// The request is understood but this backend or platform cannot do it.
    Unsupported(String),
    /// A search found nothing.
    NotFound(String),
    /// The package manager is not on PATH.
    BackendMissing(backend::Backend),
    /// A command ran and exited non-zero; `code` is its exit code, if any.
    ExecutionFailed {
        command: String,
        code: Option<i32>,
    },
    /// Some of several packages failed (each already reported); `code` is
    /// the last failure's exit code.
    PackagesFailed {
        failed: usize,
        total: usize,
        code: Option<i32>,
    },
    /// The user answered "no".
    Aborted,
    /// Exit 1 without a message (already reported, or pacman stays silent).
    Quiet,
    Io(io::Error),
}

impl RayError {
    /// The exit code ray should end with: the package manager's own when it
    /// failed, so scripts can tell its failures apart.
    pub fn exit_code(&self) -> i32 {
        match self {
            RayError::ExecutionFailed { code: Some(c), .. }
            | RayError::PackagesFailed { code: Some(c), .. } => *c,
            _ => 1,
        }
    }
}

impl fmt::Display for RayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RayError::InvalidArguments(msg)
            | RayError::Unsupported(msg)
            | RayError::NotFound(msg) => write!(f, "{msg}"),
            RayError::BackendMissing(b) => {
                write!(f, "{} was not found. {}", b.name(), b.install_hint())
            }
            RayError::ExecutionFailed {
                command,
                code: Some(c),
            } => write!(
                f,
                "'{command}' failed with exit code {c} (0x{:08X})",
                *c as u32
            ),
            RayError::ExecutionFailed {
                command,
                code: None,
            } => {
                write!(f, "'{command}' was terminated")
            }
            RayError::PackagesFailed { failed, total, .. } => {
                write!(f, "{failed} of {total} packages failed")
            }
            RayError::Aborted => write!(f, "aborted"),
            RayError::Quiet => Ok(()),
            RayError::Io(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for RayError {}

impl From<io::Error> for RayError {
    fn from(err: io::Error) -> Self {
        RayError::Io(err)
    }
}

pub type Result<T> = std::result::Result<T, RayError>;

pub const HELP: &str = "\
usage:  ray                      upgrade everything (like yay)
        ray <term>...            search, pick by number, install (like yay)
        ray <operation> [...]    pacman-style operation
        ray <command> [...]      passed straight to the package manager

operations (modifiers combine in any order, e.g. -Syu, -Suy, -S -y -u):
    -S  <pkg>...       install packages (several at once)
    -Ss <term>         search the catalogue
    -Si <pkg>...       show package details
    -Sw <pkg>...       download installers only
    -Sy                refresh sources
    -Syu               upgrade all packages, after confirming (-Syyu: refresh first)
    -Syu <pkg>...      upgrade all, then install packages
    -Sc                delete leftover downloaded installers
    -Yc                uninstall old versions left beside newer ones (like yay)
    -R  <pkg>...       uninstall packages (-Rs accepted; no dependency tracking)
    -Rn <pkg>...       uninstall and purge package files
    -Q  [term]         list installed packages (-Qe accepted)
    -Qs <term>         search installed packages
    -Qi <pkg>...       show package details
    -Qu                list packages with upgrades available
    -Qo <file|cmd>...  show which package owns a file or command
    -Qq, -Quq, -Ssq    print bare package ids, for scripts
    -Ps                show statistics (like yay)

long forms: --sync --remove --query --show --refresh --sysupgrade --search
            --info --quiet --downloadonly --nosave --recursive --upgrades
            --explicit --owns --stats --needed --clean

options:
    --noconfirm        accept agreements and never prompt
    --dry-run          print the commands instead of running them
    --backend <name>   winget (default), scoop or choco; or set RAY_BACKEND
    --parallel <n>     winget commands to run at once (default 4, 1 = one at a
                       time); or set RAY_PARALLEL
    --completions powershell
                       print a completion script for your $PROFILE
    --self-update      update ray to the latest release
    -V, -v, --version  show ray's and the backend's version
    -h, --help         show this help

package manager options go after the package name: ray -S vim -e --scope user
";
