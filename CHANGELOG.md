# Changelog

All notable changes to ray. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/).

## [0.5.1] - 2026-12-15

### Fixed

- `ray --self-update` failed with "The term 'Get-FileHash' is not recognized"
  when run from a PowerShell 7 terminal. ray passed on PowerShell 7's module
  path to the Windows PowerShell that runs the updater, which then loaded
  PowerShell 7's incompatible modules. ray now clears it, and the install and
  update scripts fall back to .NET's SHA-256 if `Get-FileHash` is missing.
  Updating from v0.5.0 or older in PowerShell 7 still hits the old bug; see
  [troubleshooting](docs/troubleshooting.md#self-update-get-filehash-is-not-recognized).

## [0.5.0] - 2026-12-15

### Added

- **Parallel installs and upgrades.** With winget, `-S a b c`, several picks
  in the `ray <term>` picker, `-Sw a b` and `-Syu` run up to 4 winget commands
  at once, so downloads overlap; winget still makes installers take turns.
  ray prints one line per package as each finishes. A package that fails or
  needs an agreement accepted is run again on its own afterwards, the normal
  interactive way. `--parallel <n>` or `RAY_PARALLEL` sets how many run at
  once; `--parallel 1` runs one at a time, as before.
- **`-Yc`**, after yay's cleanup: finds old versions of a program installed
  beside a newer one (NVIDIA Nsight tools, for example), lists them with their
  sizes and uninstalls the ones you pick. Runtimes built to coexist (Visual C++,
  .NET, Windows SDKs) are never listed; toolkits such as CUDA and Python are
  marked as often kept on purpose. With scoop it runs `scoop cleanup *`.
- **`-Sc`** (and `-Scc`): deletes the installers winget leaves in
  `%TEMP%\WinGet` after failed or cancelled installs, after asking. With scoop
  and Chocolatey it runs their cache cleanup.

### Changed

- `-Syu` with winget upgrades each pending package with its own
  `winget upgrade --id <id> --exact`, side by side, instead of one
  `winget upgrade --all`. The packages are the ones the confirmation listed.
- With several packages, one failing no longer stops the rest: ray finishes
  them all and exits with the last failure's code.
- `ray -v` now prints ray's version, like `-V`, instead of passing `-v` to
  winget. Both also print the backend's version, as `yay -V` prints libalpm's.

## [0.4.0] - 2026-12-15

ray now works like pacman and yay, not only as a list of fixed flags.

### Added

- **pacman syntax.** Modifiers combine in any order (`-Syu` = `-Suy`), can be
  split into separate words (`-S -y -u`), and have long forms (`--sync
  --refresh --sysupgrade`).
- **yay behaviour.** `ray` on its own upgrades everything. `ray <term>`
  searches and installs the packages you pick by number (`1 2 3`, `1-3`,
  `^4`), marking those already installed.
- **Upgrade confirmation.** Full upgrades list what would change and ask
  `Proceed with installation? [Y/n]`.
- **New operations:**
  - `-Qu`: list available upgrades
  - `-Qo`: the package that owns a file or command
  - `-Qq`, `-Qqs`, `-Quq`, `-Ssq`: bare ids, for scripts
  - `-Sw`: download only
  - `-Rn`: uninstall and purge
  - `-Ps`: stats
  - `-Qe`, `-Rs` and `--needed`, accepted for muscle memory
- **Options:**
  - `--noconfirm`
  - `--dry-run`
  - `-V`/`--version`
  - `--backend scoop|choco` and `RAY_BACKEND`, to drive scoop or Chocolatey
- **Several packages per command:** `ray -S git vim`.
- **PowerShell tab completion:** `ray --completions powershell`. Package names
  come from winget's own completer.
- **Release downloads are verified.** Releases publish `ray.exe.sha256` and a
  build provenance attestation. The install script and `--self-update`
  refuse a download that doesn't match.
- **Scoop:** every release includes a Scoop manifest (`ray.json`).
- **CI support for publishing to winget and Chocolatey.** It's off until configured; see
  [docs/maintainers.md](docs/maintainers.md).
- **Documentation** in [docs/](docs/), plus this changelog and
  [CONTRIBUTING.md](CONTRIBUTING.md).

### Changed

- **Help flags:** `-h` and `--help` only show ray's help as the first argument.
  After an operation, `-h` goes to winget, where it means `--silent`.
- **Output:** progress lines (`:: winget ...`) go to stderr, keeping stdout
  clean for pipes.
- **Exit codes:** ray exits with the package manager's exit code when it fails.
- **Missing winget:** ray no longer runs `winget --version` before every
  command. If winget is missing, the error says how to install it.
- **Unsupported operations:** `-U`, `-F`, `-D`, `-T` and unsupported modifiers
  stop with an explanation instead of reaching winget.
- **Releases:** an existing release is never replaced. Releases happen when
  the version in `Cargo.toml` changes, not on every push.

### Fixed

- **Self-update** writes its script to a unique temp file, restores the old
  binary if the swap fails, and understands pre-release tags.
- **Re-releasing a version** left the tag on the old commit.

## [0.3.0] - 2026-07-03

### Added

- `ray --self-update`, which downloads the latest release and signs it locally
  for Smart App Control.
- `install.ps1`: a user-scope installer that downloads ray, signs it locally,
  and adds it to PATH.

### Changed

- `-Syu` and `-Syyu` upgrade with `--include-unknown`, to match pacman's
  "upgrade everything".

### Fixed

- `-Qs <term>` ignored its search term.

## [0.2.0] - 2025-08-03

### Added

- Error types, logging (`RUST_LOG`) and unit tests.
- Checks that winget is available, and that commands needing a package name
  get one.

## [0.1.0] - 2024-11-19

### Added

- First release: `-Syu`, `-Syyu`, `-Sy`, `-S`, `-Ss`, `-R`, `-Rns`, `-Q`,
  `-Qi`, `-Si` and `-Qs` mapped to winget. Anything else is passed through to
  winget.

[0.5.1]: https://github.com/tonybenoy/ray/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/tonybenoy/ray/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/tonybenoy/ray/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/tonybenoy/ray/releases/tag/v0.3.0
[0.2.0]: https://github.com/tonybenoy/ray/releases/tag/v0.2.0
[0.1.0]: https://github.com/tonybenoy/ray/releases/tag/v0.1.0
