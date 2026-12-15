# Changelog

All notable changes to ray. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- **Code signing with SignPath** in CI. It stays off until
  `SIGNPATH_ORGANIZATION_ID` is set; see
  [docs/maintainers.md](docs/maintainers.md#code-signing). Signed releases
  stop Smart App Control and SmartScreen warnings for everyone.

### Changed

- **Install scripts:** `install.ps1` and `--self-update` skip local signing
  when a release is already code-signed.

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

[Unreleased]: https://github.com/tonybenoy/ray/compare/v0.4.0...HEAD
[0.4.0]: https://github.com/tonybenoy/ray/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/tonybenoy/ray/releases/tag/v0.3.0
[0.2.0]: https://github.com/tonybenoy/ray/releases/tag/v0.2.0
[0.1.0]: https://github.com/tonybenoy/ray/releases/tag/v0.1.0
