//! Self-update: replace the running ray.exe with the latest GitHub release.
//!
//! The download-verify-sign-swap logic lives in `self-update.ps1`, embedded at
//! compile time, so the binary carries its own updater and needs no HTTP or
//! crypto crates.

use crate::{RayError, Result};
use log::info;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const SCRIPT: &str = include_str!("../self-update.ps1");

pub fn run() -> Result<()> {
    let exe = std::env::current_exe()?;
    let script_path = write_script()?;

    info!("running self-update for {}", exe.display());
    let status = Command::new("powershell")
        // Run from a PowerShell 7 terminal, ray inherits a PSModulePath that
        // lists PowerShell 7's modules first. Windows PowerShell 5.1 would
        // then load 7's Microsoft.PowerShell.Utility, which lacks
        // Get-FileHash. (pwsh clears it when it starts powershell.exe itself;
        // ray must do the same.) Without it, 5.1 uses its own default.
        .env_remove("PSModulePath")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script_path)
        .arg("-TargetPath")
        .arg(&exe)
        .args(["-CurrentVersion", env!("CARGO_PKG_VERSION")])
        .status();
    let _ = fs::remove_file(&script_path);

    let status = status?;
    if !status.success() {
        return Err(RayError::ExecutionFailed {
            command: "self-update".into(),
            code: status.code(),
        });
    }
    Ok(())
}

/// Write the script to a fresh, unpredictable file. `create_new` refuses to
/// reuse a file that already exists, so nothing can be planted in advance.
fn write_script() -> Result<PathBuf> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let path = std::env::temp_dir().join(format!(
        "ray-self-update-{}-{nanos}.ps1",
        std::process::id()
    ));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)?;
    file.write_all(SCRIPT.as_bytes())?;
    Ok(path)
}
