//! ray: pacman/yay-style commands for winget.

use std::{fmt, io};

pub mod exec;
pub mod plan;
pub mod search;
pub mod self_update;

#[derive(Debug)]
pub enum RayError {
    /// The command line cannot be mapped to winget.
    InvalidArguments(String),
    /// A search found nothing.
    NotFound(String),
    /// winget is not on PATH.
    WingetMissing,
    /// A command ran and exited non-zero; `code` is its exit code, if any.
    ExecutionFailed {
        command: String,
        code: Option<i32>,
    },
    Io(io::Error),
}

impl RayError {
    /// The exit code ray should end with: winget's own when it failed, so
    /// scripts can tell its failures apart.
    pub fn exit_code(&self) -> i32 {
        match self {
            RayError::ExecutionFailed { code: Some(c), .. } => *c,
            _ => 1,
        }
    }
}

impl fmt::Display for RayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RayError::InvalidArguments(msg) => write!(f, "{msg}"),
            RayError::NotFound(msg) => write!(f, "{msg}"),
            RayError::WingetMissing => write!(
                f,
                "winget was not found. Install \"App Installer\" from the Microsoft Store: \
                 https://apps.microsoft.com/detail/9NBLGGH4NNS1"
            ),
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
        ray <winget command>     passed straight to winget

operations (modifiers combine in any order, e.g. -Syu, -Suy, -S -y -u):
    -S  <pkg>...       install packages
    -Ss <term>         search the catalogue
    -Si <pkg>...       show package details
    -Sy                refresh sources
    -Syu               upgrade all packages (-Syyu: force a source refresh first)
    -Syu <pkg>...      upgrade all, then install packages
    -R  <pkg>...       uninstall packages (-Rs accepted; winget tracks no dependencies)
    -Rn <pkg>...       uninstall and purge package files (portable packages)
    -Q  [term]         list installed packages (-Qe accepted)
    -Qs <term>         search installed packages
    -Qi <pkg>...       show package details
    -Qu                list packages with upgrades available

long forms: --sync --remove --query --refresh --sysupgrade --search --info
            --nosave --recursive --upgrades --explicit --needed

options:
    --noconfirm        accept agreements and never prompt
    --dry-run          print the winget commands instead of running them
    --self-update      update ray to the latest release
    -V, --version      show ray's version
    -h, --help         show this help

winget options go after the package name: ray -S vim -e --scope user
";
