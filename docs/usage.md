# Usage

```text
ray                      upgrade everything (like yay)
ray <term>...            search, pick by number, install (like yay)
ray <operation> [...]    pacman-style operation
ray <command> [...]      passed straight to the package manager
```

`ray -h` prints the same summary. This page uses winget, the default; see
[backends.md](backends.md) for scoop and Chocolatey.

- [Writing operations](#writing-operations)
- [Sync (-S)](#sync--s)
- [Remove (-R)](#remove--r)
- [Query (-Q)](#query--q)
- [Stats (-Ps)](#stats--ps)
- [Parallel installs and upgrades](#parallel-installs-and-upgrades)
- [Cleaning up (-Sc, -Yc)](#cleaning-up--sc--yc)
- [yay-style search and upgrade](#yay-style-search-and-upgrade)
- [Options](#options)
- [Passing commands to winget](#passing-commands-to-winget)
- [Exit codes](#exit-codes)
- [Coming from Arch](#coming-from-arch)

## Writing operations

An operation is one upper-case letter (`S`, `R`, `Q`, `P`, or yay's `Y`) followed by
lower-case modifiers, as in pacman. Modifiers can come in any order, be split
into separate words, or be written as long options. These are all the same:

```powershell
ray -Syu
ray -Suy
ray -S -y -u
ray --sync --refresh --sysupgrade
```

Operations are case-sensitive, as in pacman: `-S` is sync, and `-s` is not an
operation. `ray -syu` stops with "did you mean -Syu?" rather than guessing.

Modifiers end at the first package name. Options for winget itself go after
the package name, so that a short winget option such as `-e` or `-i` isn't
read as a pacman modifier:

```powershell
ray -S vim -e --scope user     # winget install vim -e --scope user
```

With several packages, each gets its own winget command and they all share the
options: `ray -S git vim --scope user` runs `winget install git --scope user`
and `winget install vim --scope user`, side by side (see
[parallel installs](#parallel-installs-and-upgrades)). With a single package,
the arguments go through untouched and in order.

## Sync (-S)

| Command               | Runs                                          |
|-----------------------|-----------------------------------------------|
| `-S <pkg>...`         | `winget install <pkg>`, once per package, side by side |
| `-Ss <term>`          | `winget search <term>`                        |
| `-Ssq <term>`         | the ids of the search results, one per line   |
| `-Si <pkg>...`        | `winget show <pkg>`                           |
| `-Sw <pkg>...`        | `winget download <pkg>` (the installer only)  |
| `-Sy`                 | `winget source update`                        |
| `-Sy <pkg>...`        | the refresh, then the installs                |
| `-Syu`, `-Su`         | a full upgrade, after confirming (see below)  |
| `-Syyu`               | `winget source update`, then a full upgrade   |
| `-Syu <pkg>...`       | a full upgrade, then the installs             |
| `-Sc`, `-Scc`         | delete leftover downloaded installers (see [cleaning up](#cleaning-up--sc--yc)) |

A full upgrade lists the pending upgrades and asks
`Proceed with installation? [Y/n]`. It then runs
`winget upgrade --id <id> --exact --include-unknown` for each of them, side by
side (with `--parallel 1`, one `winget upgrade --all --include-unknown`
instead). `--include-unknown` also upgrades programs whose installed version
winget can't read, which matches pacman's "upgrade everything". If nothing
needs upgrading, ray prints `there is nothing to do` and skips the upgrade.

winget refreshes stale sources by itself, so `-Syu` doesn't force a refresh.
Use `-Syy` (or `-Syyu`) to force one, as you would with pacman.

`--needed` is accepted and does nothing, since winget already skips packages
that are installed.

## Remove (-R)

| Command               | Runs                                          |
|-----------------------|-----------------------------------------------|
| `-R <pkg>...`         | `winget uninstall <pkg>`, once per package    |
| `-Rn <pkg>...`        | `winget uninstall --purge <pkg>`              |
| `-Rns <pkg>...`       | the same as `-Rn`                             |

`--purge` deletes the package's folder. winget only does this for portable
packages; installers that ship their own uninstaller decide for themselves.
`-Rs` is accepted because winget tracks no dependencies, so there is nothing
extra to remove.

## Query (-Q)

| Command               | Runs                                          |
|-----------------------|-----------------------------------------------|
| `-Q [term]`           | `winget list [term]`                          |
| `-Qs <term>`          | `winget list <term>`                          |
| `-Qe`                 | the same as `-Q`                              |
| `-Qi <pkg>...`        | `winget show <pkg>`                           |
| `-Qu`                 | `winget list --upgrade-available`             |
| `-Qq`, `-Qqs <term>`  | the ids of installed packages, one per line   |
| `-Quq`                | the ids of packages with upgrades, one per line |
| `-Qo <file\|cmd>...`  | the package that owns each file or command    |

`-Qi` shows the catalogue entry. winget has no command for the details of an
installed copy.

`-Qe` lists everything, because every program winget lists counts as
explicitly installed.

The `q` forms are meant for scripts:

```powershell
ray -Quq | ForEach-Object { ray -S $_ --noconfirm }
```

### Who owns a file: -Qo

Windows keeps no database of which package installed which file, so ray works
out the owner from where the file is:

- **winget portable packages** live in
  `%LOCALAPPDATA%\Microsoft\WinGet\Packages\<Id>_<source>_<hash>`, which gives
  the exact winget id. ray follows the links in `WinGet\Links` to get there.
- **scoop apps** (`scoop\apps\<app>\<version>`) and **scoop shims** (via their
  `.shim` files) give the app and its version.
- **Chocolatey packages** under `chocolatey\lib\<package>` give the package.
- **Anything else** is matched against the install folders that programs
  register in Add/Remove Programs. The most specific folder wins.

```text
> ray -Qo uv
C:\Users\me\AppData\Local\Microsoft\WinGet\Packages\astral-sh.uv_Microsoft.Winget.Source_8wekyb3d8bbwe\uv.exe is owned by astral-sh.uv (winget)
> ray -Qo git
C:\Program Files\Git\cmd\git.exe is owned by Git 2.56.1 (installed program)
```

As in pacman, an argument that isn't a path is looked up on `PATH`, trying
each extension in `PATHEXT`. ray exits with 1 if any file has no owner.

## Stats (-Ps)

`-Ps` (or `--show --stats`) gives a short summary, after `yay -Ps`:

```text
==> ray version: 0.4.0
==> Backend: winget v1.30.320
==> Total installed packages: 185
==> Packages with upgrades: 13
==> Sources: msstore, winget, winget-font
```

## Parallel installs and upgrades

With winget, ray runs up to 4 commands at a time when several packages
install (`-S a b c`, or several picks in `ray <term>`), download (`-Sw a b`)
or upgrade (`-Syu`):

```text
> ray -S jqlang.jq sharkdp.fd sharkdp.bat
:: Installing 3 packages, 3 at a time...
 (1/3) jqlang.jq    installed (6s)
 (2/3) sharkdp.bat  installed (6s)
 (3/3) sharkdp.fd   installed (6s)
```

This is safe because winget coordinates itself: every winget process takes a
machine-wide lock before it runs an installer, so installers still run one at a
time ("Waiting for another install/uninstall to complete"). What overlaps is
downloading and checking each installer, which is where most of the time goes
for large packages. MSIX and Microsoft Store packages skip that lock and also
install together.

While running side by side, winget can't prompt or show its progress bars, so
ray runs each command with `--disable-interactivity`, keeps its output out of
the way, and prints one line per package as it finishes:

- **already up to date** and **not found** are reported and not retried.
- A package that needs a **licence agreement** accepted (Microsoft Store apps
  always do, unless you pass `--noconfirm`), or that **failed**, is run again
  on its own after the rest, the normal way: you see winget's prompt or its
  error. winget reuses the installer it already downloaded.

One package failing doesn't stop the others. ray exits with the last failing
package's exit code.

`--parallel <n>` (1 to 16) or the `RAY_PARALLEL` environment variable change
how many run at once. `--parallel 1` runs one at a time with winget's full
output, exactly as before. Removals always run one at a time (uninstallers
take turns anyway), and so do scoop and Chocolatey, which lock themselves.

## Cleaning up (-Sc, -Yc)

### Downloaded installers: -Sc

When an install fails or is cancelled, winget keeps the installer in
`%TEMP%\WinGet\<Id>.<Version>` to reuse next time. `ray -Sc` lists those
folders with their sizes and asks before deleting them, like
`pacman -Sc`. `-Scc` does the same. winget's own `cache` folder there is kept.

With scoop it runs `scoop cache rm *`; with Chocolatey, `choco cache remove`.

ray never touches `C:\ProgramData\Package Cache`. Installers keep copies there
that Windows needs to repair or uninstall the programs, and deleting them can
leave programs you can't uninstall.

### Old versions installed side by side: -Yc

Some programs install each new release beside the old one instead of
replacing it: NVIDIA's Nsight tools are a common case, and after a few updates
Add/Remove Programs lists several copies. `ray -Yc` (named after yay's cleanup
operation) finds them and lets you pick which to uninstall:

```text
> ray -Yc
:: Old versions installed beside a newer one:
 1 NVIDIA Nsight Compute 2025.1.0  2025.1.0   newer: 2026.4.1      1.2 GiB
 2 NVIDIA Nsight Compute 2026.3.0  2026.3.0   newer: 2026.4.1      1.3 GiB
 3 Python 3.12.4 (64-bit)          3.12.4150.0 newer: 3.13.1150.0  98.0 MiB  (often kept on purpose)
==> Versions to remove (eg: 1 2 3, 1-3 or ^4): 1 2
```

- Two entries count as versions of one program when they have the same
  publisher and the same name once version numbers are removed. `x86` and
  `x64` builds stay separate. The newest is never listed.
- **Never listed:** things built to sit side by side, which other programs
  need by exact version: Visual C++ redistributables, .NET, Windows SDKs,
  DirectX, WebView2, and anything named a runtime.
- **Marked "often kept on purpose":** toolkits like CUDA, Python, Java and
  Visual Studio, where several versions are usually installed deliberately.
  They're listed, but think before picking them.
- Selection works as in the search picker; Enter alone removes nothing.
  `--dry-run` lists the old versions and the commands without asking.
- Each pick is removed with `winget uninstall --product-code <key> --exact`,
  which works for programs winget didn't install. If winget can't find one,
  ray runs the uninstall command the program registered with Windows.

With scoop, `-Yc` runs `scoop cleanup *`, which removes the old versions scoop
keeps of every app. Chocolatey keeps one version per package, so there's
nothing to clean.

## yay-style search and upgrade

As in yay, **`ray` on its own** does a full upgrade (`-Syu`), and
**`ray <term>`** searches and lets you choose what to install:

```text
> ray neovim
3 winget/equalsraf.neovim-qt 0.2.19
    neovim-qt
2 winget/Neovim.Neovim.Nightly 0.14.0
    Neovim Nightly
1 winget/Neovim.Neovim 0.13.0 (Installed)
    Neovim
==> Packages to install (eg: 1 2 3, 1-3 or ^4): 2
```

- The best match is numbered 1 and printed last, right above the prompt.
- `(Installed)` marks packages you already have.
- Choose with numbers (`1 3`), ranges (`1-3`) and exclusions (`^2`, `^2-3`).
  Exclusions on their own mean "all but these". Press Enter alone to install
  nothing.
- Each pick is installed by its exact id and source
  (`winget install --id Neovim.Neovim --exact --source winget`), so a search
  term that matches several packages can't install the wrong one.

If the first word is one of winget's own commands (`list`, `pin`, ...), it goes
to winget instead of to search. To search for such a word, use `ray -Ss list`.

## Options

These work anywhere on the command line.

| Option              | Effect                                                    |
|---------------------|-----------------------------------------------------------|
| `--noconfirm`       | never prompt: skip the upgrade confirmation, and pass `--accept-package-agreements --accept-source-agreements --disable-interactivity` (each only where winget accepts it) |
| `--dry-run`         | print the commands instead of running them                |
| `--backend <name>`  | `winget` (default), `scoop` or `choco`                    |
| `--parallel <n>`    | run up to `n` winget commands at once (default 4; 1 = one at a time) |
| `--completions powershell` | print the tab-completion script                    |
| `--self-update`     | update ray to the latest release                          |
| `-V`, `-v`, `--version` | print ray's version and the backend's                 |
| `-h`, `--help`      | print the summary (only as the first argument; after an operation, `-h` is winget's `--silent`) |

Environment variables:

| Variable       | Effect                                                 |
|----------------|--------------------------------------------------------|
| `RAY_BACKEND`  | the default backend; `--backend` overrides it          |
| `RAY_PARALLEL` | the default for `--parallel`                           |
| `NO_COLOR`     | turn off colours                                       |
| `RUST_LOG`     | `RUST_LOG=info` logs what ray runs and why             |

The confirmation prompt reads stdin, and Enter or end of input mean yes, as in
pacman. In scripts, pass `--noconfirm` instead of relying on that.

Progress lines (`:: winget install vim`) go to stderr, so stdout carries only
winget's output. `ray -Q | findstr git` works as expected.

### Tab completion

```powershell
# Add to your $PROFILE:
ray --completions powershell | Out-String | Invoke-Expression
```

| You type               | Completes                                             |
|------------------------|-------------------------------------------------------|
| `ray -Sy<Tab>`         | operations: `-Sy`, `-Syu`, `-Syyu`                    |
| `ray -S neov<Tab>`     | package names, from winget's own completer            |
| `ray -S --sc<Tab>`     | winget options (`--scope`) and ray's long options     |
| `ray -Qo <Tab>`        | file paths                                            |
| `ray --backend <Tab>`  | `winget`, `scoop`, `choco`                            |
| `ray -Y<Tab>`          | `-Yc`                                                 |

Completing operations needs PowerShell 7. Windows PowerShell 5.1 never asks a
completer about words that start with `-`. Package names complete in both.
Package names complete only with the winget backend, because scoop and
Chocolatey offer no completion interface.

## Passing commands to winget

Anything that isn't a pacman operation goes to winget unchanged:

```powershell
ray pin add Git.Git        # winget pin add Git.Git
ray export -o pkgs.json    # winget export -o pkgs.json
ray --info                 # winget --info
```

## Exit codes

| Code            | Meaning                                                   |
|-----------------|-----------------------------------------------------------|
| 0               | success                                                   |
| winget's code   | a winget command failed; ray stops and exits with winget's code. With packages run side by side, ray finishes the others first and exits with the last failure's code |
| 1               | a ray error (bad arguments, upgrade declined, nothing found, a file with no owner) |

winget's codes are HRESULTs such as `0x8A150014` (no package found). ray prints
the code in hex; the meanings are listed in winget's
[return codes](https://github.com/microsoft/winget-cli/blob/master/doc/windows/package-manager/winget/returnCodes.md).

## Coming from Arch

| On Arch                       | With ray                          | Notes                                  |
|-------------------------------|-----------------------------------|----------------------------------------|
| `yay`                         | `ray`                             |                                        |
| `yay <term>`                  | `ray <term>`                      |                                        |
| `pacman -Syu`                 | `ray -Syu`                        |                                        |
| `pacman -S <pkg>`             | `ray -S <pkg>`                    | `--needed` accepted                    |
| `pacman -Rns <pkg>`           | `ray -Rns <pkg>`                  | purges portable packages               |
| `pacman -Ss <term>`           | `ray -Ss <term>`                  |                                        |
| `pacman -Si` / `-Qi <pkg>`    | `ray -Si` / `-Qi <pkg>`           | both show the catalogue entry          |
| `pacman -Q`, `-Qe`, `-Qs`     | `ray -Q`, `-Qe`, `-Qs`            |                                        |
| `pacman -Qu`, `checkupdates`  | `ray -Qu`                         |                                        |
| `pacman -Qq`, `-Quq`          | `ray -Qq`, `-Quq`                 | prints winget ids                      |
| `pacman -Qo <file>`           | `ray -Qo <file>`                  | inferred from the location; see above  |
| `pacman -Sw <pkg>`            | `ray -Sw <pkg>`                   |                                        |
| `pacman -Sc`, `-Scc`          | `ray -Sc`                         | leftover installers; see above         |
| `yay -Yc`                     | `ray -Yc`                         | old versions installed side by side    |
| `ParallelDownloads`           | `--parallel <n>`                  | on by default (4)                      |
| `yay -Ps`                     | `ray -Ps`                         |                                        |
| `--noconfirm`                 | `--noconfirm`                     |                                        |

Not supported, because winget has no equivalent:

- `-U`: there are no local package files.
- `-Ql`, `-Qk`: winget keeps no file lists.
- `-Qdt`, `-Qm`: no dependency tracking, and every package is "foreign".
- `-F`, `-D`, `-T`.
- `-Sg`: there are no package groups.
- `--ignore`: use `winget pin add <id>` (`ray pin add <id>`) instead.

ray stops with an error for these rather than doing something different.
