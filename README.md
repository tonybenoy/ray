# Ray

pacman and yay muscle memory for Windows. Ray translates pacman-style commands
into [winget](https://learn.microsoft.com/windows/package-manager/winget/) commands,
so coming from Arch you can keep typing `-Syu`.

```powershell
ray                  # upgrade everything, like `yay`
ray neovim           # search, pick by number, install, like `yay neovim`
ray -S git           # install
ray -Syu             # upgrade all packages
ray -Rns git         # uninstall
ray -Qu              # what has updates?
```

## Usage

Modifiers combine in any order and may be split up, as in pacman:
`-Syu`, `-Suy`, `-S -y -u` and `--sync --refresh --sysupgrade` are the same.
Operations are case-sensitive, as in pacman: `-S`, not `-s`.

| pacman / yay           | winget                                            |
|------------------------|---------------------------------------------------|
| `ray`                  | `upgrade --all --include-unknown`                 |
| `ray <term>`           | `search <term>`, then `install --id <pick> --exact` for each pick |
| `-S <pkg>...`          | `install <pkg>` (once per package)                |
| `-Ss <term>`           | `search <term>`                                   |
| `-Si <pkg>...`         | `show <pkg>`                                      |
| `-Sy`                  | `source update`                                   |
| `-Syu`                 | `upgrade --all --include-unknown`                 |
| `-Syyu`                | `source update`, then the upgrade                 |
| `-Syu <pkg>...`        | the upgrade, then `install <pkg>`                 |
| `-R <pkg>...`          | `uninstall <pkg>`                                 |
| `-Rn`, `-Rns <pkg>...` | `uninstall --purge <pkg>` (portable packages)     |
| `-Q [term]`            | `list [term]`                                     |
| `-Qs <term>`           | `list <term>`                                     |
| `-Qi <pkg>...`         | `show <pkg>`                                      |
| `-Qu`                  | `list --upgrade-available`                        |
| `--noconfirm`          | `--accept-package-agreements --accept-source-agreements --disable-interactivity` |

The interactive picker takes yay's syntax: `1 2 3`, `1-3`, or `^4` to exclude.

Accepted for muscle memory but with no winget counterpart: `-Rs` (winget tracks no
dependencies), `-Qe` (everything winget lists counts as explicit) and `--needed`
(winget skips installed packages anyway). `-Qi` shows the catalogue entry, since
winget has no "details of the installed copy" command.

Other options:

- `--dry-run` prints the winget commands instead of running them.
- winget's own options go after the package name: `ray -S vim -e --scope user`.
- Any winget command passes straight through: `ray pin list`, `ray export -o pkgs.json`.
- ray exits with winget's exit code, so scripts can check `$LASTEXITCODE`.
- Progress lines (`:: winget ...`) go to stderr, so `ray -Q | findstr git` stays clean.
- Set `NO_COLOR` to turn off colours, and `RUST_LOG=info` for debug logging.

## Installation

### Install script (recommended)

Run this in PowerShell. It downloads the latest release into `%USERPROFILE%\.local\bin`,
verifies its SHA-256, adds that directory to your PATH, and works entirely in user
scope (no admin required):

```powershell
irm https://raw.githubusercontent.com/tonybenoy/ray/main/install.ps1 | iex
```

By default the script also **self-signs** the binary with a per-user certificate, so it
runs under [Smart App Control](https://support.microsoft.com/windows/smart-app-control).
This is required because release binaries are currently unsigned, and Smart App Control
(on by default on many clean Windows 11 installs) blocks unsigned executables. The
certificate is local to your machine and grants no trust to anyone else. Be aware
that any program running as you can use it to sign code, so pass `-NoSign` if Smart
App Control is off.

Options:

```powershell
.\install.ps1 -Version v0.4.0   # pin a version
.\install.ps1 -NoSign           # skip signing if Smart App Control is off
.\install.ps1 -SkipChecksum     # releases before v0.4.0 publish no checksum
```

### Verifying a release

Every release ships `ray.exe.sha256`, which the scripts check. Releases are also
built with [artifact attestations](https://docs.github.com/actions/security-for-github-actions/using-artifact-attestations),
which prove that a binary was built by this repository's CI:

```powershell
gh attestation verify ray.exe --repo tonybenoy/ray
```

### Manual install

Download `ray.exe` from the [latest release](https://github.com/tonybenoy/ray/releases/latest),
check it with `(Get-FileHash ray.exe).Hash` against `ray.exe.sha256`, and put it on your PATH.

### Build from source

```sh
git clone https://github.com/tonybenoy/ray.git
cd ray
cargo build --release   # target/release/ray.exe
```

## Updating

```sh
ray --self-update
```

This downloads the newest release, verifies its checksum, re-signs it locally (so
Smart App Control keeps allowing it) and swaps it into place, restoring the old
binary if the swap fails. If you are already on the latest version it does nothing.

## Releasing

Bump `version` in `Cargo.toml` and merge to `main`. CI publishes `v<version>` with
the binary, its checksum and a provenance attestation. A version is never
re-published: merging without a bump builds and tests, but does not change the release.
