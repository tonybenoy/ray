# Troubleshooting

**See what ray would run.** `--dry-run` prints the commands without running
them, and `RUST_LOG=info` logs each step:

```powershell
ray --dry-run -Syyu --noconfirm
$env:RUST_LOG = 'info'; ray -S vim
```

### "winget was not found"

winget comes with the *App Installer* package. Install or update it from the
[Microsoft Store](https://apps.microsoft.com/detail/9NBLGGH4NNS1), then open a
new terminal. With `--backend scoop` or `choco`, the message names that
manager instead, with a link to install it.

### Windows blocks ray.exe ("Smart App Control blocked an app")

Install with the [install script](installation.md#install-script), which signs
the binary locally so Smart App Control will run it. If you installed by hand,
run the script once over the top. Building from source also works. See
[Smart App Control and signing](installation.md#smart-app-control-and-signing).

### "No ray.exe.sha256 for v0.x; refusing to install unverified"

Releases before v0.4.0 publish no checksum. Install a newer version, or pass
`-SkipChecksum` if you really want the old one.

### Self-update: "Get-FileHash is not recognized"

ray v0.5.0 and older fail this way when `ray --self-update` runs in a
PowerShell 7 terminal: the updater runs in Windows PowerShell, which picks up
PowerShell 7's modules from the inherited `PSModulePath`. v0.5.1 fixes it.
Nothing is changed when it fails. To update an older ray, clear the variable
for that one command:

```powershell
$env:PSModulePath = $null; ray --self-update
```

That only affects the current terminal; open a new one afterwards. Running
`ray --self-update` from Windows PowerShell or `cmd` works too, as does
running the [install script](installation.md#install-script) again.

### `ray -syu` says "did you mean -Syu?"

pacman operations are case-sensitive. The operation letter is upper-case
(`-S`, `-R`, `-Q`) and the modifiers lower-case.

### A search term runs a winget command instead

`ray list` runs `winget list`, because the first word is one of winget's
commands. To search for that word, use `ray -Ss list`.

### `-Syu` says "there is nothing to do", but winget lists upgrades

Packages that are pinned, or that "require explicit targeting", aren't part
of `winget upgrade --all`, so ray doesn't offer them either. Upgrade them by
name with `ray -S <id>` or `winget upgrade --id <id>`.

### `-Qo` says "No package owns ..."

Windows has no file database, so ray can only infer ownership from install
folders (see [-Qo](usage.md#who-owns-a-file--qo)). Files from programs that
register no install folder, or that live outside it, can't be traced.

### Tab completion doesn't complete `-Sy...`

Windows PowerShell 5.1 never asks completers about words starting with `-`.
Package names still complete. Use PowerShell 7 (`winget install
Microsoft.PowerShell`) to complete operations too.

### winget prints in another language

That's fine: ray reads winget's tables by column position, not header text.
If a translated table still parses wrongly, please open an issue with the
output of `winget list` and your Windows display language.

### A command failed with a code like `0x8A150014`

That's winget's own error code, which ray also exits with. Look it up in
winget's
[return codes](https://github.com/microsoft/winget-cli/blob/master/doc/windows/package-manager/winget/returnCodes.md).

### Chocolatey says it needs administrator rights

Most `choco` changes need an elevated shell. Run ray from an administrator
terminal (or with `sudo` on Windows 11 24H2 and later).
