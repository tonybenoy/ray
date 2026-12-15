# ray

**pacman and yay for Windows.** ray turns pacman commands into
[winget](https://learn.microsoft.com/windows/package-manager/winget/) commands,
so coming from Arch you can keep typing `-Syu`. It can drive
[scoop](https://scoop.sh) or [Chocolatey](https://chocolatey.org) instead.

```powershell
ray                  # upgrade everything (after showing what, and asking), like yay
ray neovim           # search, pick by number, install, like `yay neovim`
ray -S git vim       # install (side by side, so downloads overlap)
ray -Rns git         # uninstall and purge
ray -Yc              # remove old versions left beside newer ones, like yay -Yc
ray -Ss ripgrep      # search
ray -Qu              # what has updates?
ray -Qo nvim         # which package owns this command?
ray -Ps              # stats, like `yay -Ps`
```

Modifiers combine in any order and form, as in pacman: `-Syu`, `-Suy`,
`-S -y -u` and `--sync --refresh --sysupgrade` all do the same thing.

## Install

In PowerShell (no administrator rights needed):

```powershell
irm https://raw.githubusercontent.com/tonybenoy/ray/main/install.ps1 | iex
```

The script installs `ray.exe` into `%USERPROFILE%\.local\bin` and adds that to
your PATH. It verifies the download's checksum, and signs the binary locally so Smart App
Control will run it.

With Scoop, run `scoop install https://github.com/tonybenoy/ray/releases/latest/download/ray.json`.

[Installation details](docs/installation.md) covers options, verification,
building from source and uninstalling. To update later, run `ray --self-update`.

## Commands

| ray                    | does                                            |
|------------------------|-------------------------------------------------|
| `ray`                  | full upgrade, after confirming (like yay)       |
| `ray <term>`           | search, pick by number, install (like yay)      |
| `-S <pkg>...`          | install, several at once                        |
| `-Ss <term>`           | search                                          |
| `-Si`, `-Qi <pkg>`     | package details                                 |
| `-Sw <pkg>...`         | download the installer only                     |
| `-Sy`                  | refresh sources                                 |
| `-Syu` / `-Syyu`       | full upgrade, after confirming / refresh first  |
| `-Sc`                  | delete leftover downloaded installers           |
| `-Yc`                  | uninstall old versions left beside newer ones   |
| `-R <pkg>...`          | uninstall                                       |
| `-Rn`, `-Rns <pkg>...` | uninstall and purge files                       |
| `-Q [term]`, `-Qs`     | list installed packages                         |
| `-Qu`                  | list available upgrades                         |
| `-Qq`, `-Quq`, `-Ssq`  | bare package ids, for scripts                   |
| `-Qo <file\|cmd>`      | which package owns a file                       |
| `-Ps`                  | stats                                           |
| `--noconfirm`          | never prompt                                    |
| `--dry-run`            | show the commands instead of running them       |
| `--parallel <n>`       | how many winget commands run at once (default 4) |
| `--backend scoop\|choco` | use scoop or Chocolatey (or set `RAY_BACKEND`) |

Anything else goes straight to winget: `ray pin list`, `ray export -o pkgs.json`.
Options for winget itself go after the package name:
`ray -S vim -e --scope user`.

The [usage guide](docs/usage.md) covers every operation, the yay-style picker,
how `-Qo` works, exit codes, and an Arch-to-ray cheat sheet.

### Tab completion

```powershell
# Add to your $PROFILE:
ray --completions powershell | Out-String | Invoke-Expression
```

`ray -S neov<Tab>` completes package names. Completing operations
(`ray -Sy<Tab>`) needs PowerShell 7.

## Documentation

- [Usage](docs/usage.md): every command, option and exit code, plus a cheat sheet for Arch users
- [Backends](docs/backends.md): using scoop or Chocolatey instead of winget
- [Installation](docs/installation.md): installing, Smart App Control, verifying, updating, uninstalling
- [Troubleshooting](docs/troubleshooting.md)
- [Contributing](CONTRIBUTING.md): development setup and how the code fits together
- [Maintaining](docs/maintainers.md): releasing, publishing to package managers
- [Changelog](CHANGELOG.md)

## License

[MIT](LICENSE)
