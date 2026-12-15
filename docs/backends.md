# Backends: winget, scoop and Chocolatey

ray drives winget by default. The same pacman commands can drive
[scoop](https://scoop.sh) or [Chocolatey](https://chocolatey.org) instead:

```powershell
ray --backend scoop -Syu         # for one command
$env:RAY_BACKEND = 'choco'       # as the default; put it in your $PROFILE
ray --backend winget -Q          # --backend overrides RAY_BACKEND
```

Valid names are `winget`, `scoop`, and `choco` (or `chocolatey`).

## What each operation runs

| pacman             | winget                              | scoop                 | choco                       |
|--------------------|-------------------------------------|-----------------------|-----------------------------|
| `-S <pkg>`         | `install <pkg>`                     | `install <pkg>`       | `install <pkg>`             |
| `-Ss <term>`       | `search <term>`                     | `search <term>`       | `search <term>`             |
| `-Si`, `-Qi <pkg>` | `show <pkg>`                        | `info <pkg>`          | `info <pkg>`                |
| `-Sw <pkg>`        | `download <pkg>`                    | `download <pkg>`      | not available               |
| `-Sy`              | `source update`                     | `update`              | nothing (no local cache)    |
| `-Syu`             | `upgrade --id <id> --exact --include-unknown` per package, side by side (`upgrade --all --include-unknown` with `--parallel 1`) | `update *` | `upgrade all` |
| `-Sc`              | deletes `%TEMP%\WinGet\<package>` folders | `cache rm *`  | `cache remove`              |
| `-Yc`              | finds old side-by-side versions, uninstalls the picks | `cleanup *` | not needed (one version per package) |
| `-R <pkg>`         | `uninstall <pkg>`                   | `uninstall <pkg>`     | `uninstall <pkg>`           |
| `-Rn <pkg>`        | `uninstall --purge <pkg>`           | `uninstall --purge <pkg>` | `uninstall <pkg>`       |
| `-Q [term]`        | `list [term]`                       | `list [term]`         | `list [term]`               |
| `-Qu`              | `list --upgrade-available`          | `status`              | `outdated`                  |
| `-Qq`, `-Quq`, `-Ssq` | parsed from `list` / `search`    | parsed from `list` / `status` / `search` | from `list -r` / `outdated -r` / `search -r` |
| `--noconfirm`      | `--accept-*-agreements --disable-interactivity` | nothing (scoop doesn't prompt) | `-y`   |
| `-Ps` sources      | `source list`                       | `bucket list`         | `source list`               |

Everything else works the same way with every backend:

- `ray` and `ray <term>`: in the picker, scoop installs `bucket/app` and
  Chocolatey installs by package name.
- The upgrade confirmation.
- `-Qo`, which recognises all three managers' folders, whatever the backend.
- Passthrough, which uses the backend's own commands, such as
  `ray --backend scoop bucket add extras`.

## Notes

- **Parallel installs** are winget only. scoop and Chocolatey run one command
  at a time whatever `--parallel` says, since they lock against concurrent
  runs. For faster scoop downloads, use its own aria2 support:
  `scoop install aria2`, then `scoop config aria2-enabled true`.
- **Chocolatey** needs an elevated shell for most changes. ray doesn't elevate
  for you; run it from an administrator terminal, or use `sudo` on Windows 11
  24H2 and later.
- **`-Sw` with Chocolatey** isn't available: `choco download` needs a licensed
  edition.
- **Tab completion** only completes package names with winget. scoop and
  Chocolatey have no completion interface to ask.
- ray finds scoop through its `scoop.cmd` shim, so scoop's `shims` folder must
  be on `PATH`. The scoop installer puts it there.
