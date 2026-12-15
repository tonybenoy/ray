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
- [yay-style search and upgrade](#yay-style-search-and-upgrade)
- [Options](#options)
- [Passing commands to winget](#passing-commands-to-winget)
- [Exit codes](#exit-codes)
- [Coming from Arch](#coming-from-arch)

## Writing operations

An operation is one upper-case letter (`S`, `R`, `Q` or `P`) followed by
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
and then `winget install vim --scope user`. With a single package, the
arguments go through untouched and in order.

## Sync (-S)

| Command               | Runs                                          |
|-----------------------|-----------------------------------------------|
| `-S <pkg>...`         | `winget install <pkg>`, once per package      |
| `-Ss <term>`          | `winget search <term>`                        |
| `-Ssq <term>`         | the ids of the search results, one per line   |
| `-Si <pkg>...`        | `winget show <pkg>`                           |
| `-Sw <pkg>...`        | `winget download <pkg>` (the installer only)  |
| `-Sy`                 | `winget source update`                        |
| `-Sy <pkg>...`        | the refresh, then the installs                |
| `-Syu`, `-Su`         | a full upgrade, after confirming (see below)  |
| `-Syyu`               | `winget source update`, then a full upgrade   |
| `-Syu <pkg>...`       | a full upgrade, then the installs             |

A full upgrade lists the pending upgrades and asks
`Proceed with installation? [Y/n]`. It then runs
`winget upgrade --all --include-unknown`. `--include-unknown` also upgrades
programs whose installed version winget can't read, which matches pacman's
"upgrade everything". If nothing needs upgrading, ray prints
`there is nothing to do` and skips the upgrade.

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
| `--completions powershell` | print the tab-completion script                    |
| `--self-update`     | update ray to the latest release                          |
| `-V`, `-v`, `--version` | print ray's version and the backend's                 |
| `-h`, `--help`      | print the summary (only as the first argument; after an operation, `-h` is winget's `--silent`) |

Environment variables:

| Variable       | Effect                                                 |
|----------------|--------------------------------------------------------|
| `RAY_BACKEND`  | the default backend; `--backend` overrides it          |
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
| winget's code   | a winget command failed; ray stops and exits with winget's code |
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
| `yay -Ps`                     | `ray -Ps`                         |                                        |
| `--noconfirm`                 | `--noconfirm`                     |                                        |

Not supported, because winget has no equivalent:

- `-U`: there are no local package files.
- `-Sc`, `-Scc`: winget keeps no package cache to clean.
- `-Ql`, `-Qk`: winget keeps no file lists.
- `-Qdt`, `-Qm`: no dependency tracking, and every package is "foreign".
- `-F`, `-D`, `-T`.
- `-Sg`: there are no package groups.
- `--ignore`: use `winget pin add <id>` (`ray pin add <id>`) instead.

ray stops with an error for these rather than doing something different.
