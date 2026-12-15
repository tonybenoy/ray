# Installing, updating and removing ray

- [Install script](#install-script)
- [Smart App Control and signing](#smart-app-control-and-signing)
- [Verifying a download](#verifying-a-download)
- [With a package manager](#with-a-package-manager)
- [Manually, or from source](#manually-or-from-source)
- [Updating](#updating)
- [Uninstalling](#uninstalling)

## Install script

```powershell
irm https://raw.githubusercontent.com/tonybenoy/ray/main/install.ps1 | iex
```

It runs entirely as you, with no administrator rights, and:

1. downloads `ray.exe` from the latest release (or `-Version`), with the
   release's `ray.exe.sha256`
2. checks the SHA-256 and stops if it doesn't match, before the file goes
   anywhere near your PATH
3. moves it to `%USERPROFILE%\.local\bin\ray.exe` (or `-InstallDir`) and removes
   the downloaded-from-the-internet mark
4. if the release isn't code-signed, signs it locally (see below), unless you
   pass `-NoSign`
5. adds the folder to your user PATH, unless you pass `-SkipPath`

| Option               | Effect                                                       |
|----------------------|--------------------------------------------------------------|
| `-Version v0.4.0`    | install that release instead of the latest                   |
| `-InstallDir <dir>`  | install somewhere else                                       |
| `-NoSign`            | don't sign locally (use this if Smart App Control is off)    |
| `-SkipPath`          | don't change PATH                                            |
| `-SkipChecksum`      | install without a checksum; only needed for releases before v0.4.0, which publish none |

To pass options, download the script first:

```powershell
irm https://raw.githubusercontent.com/tonybenoy/ray/main/install.ps1 -OutFile install.ps1
.\install.ps1 -NoSign
```

Open a new terminal afterwards so it picks up the new PATH.

## Smart App Control and signing

[Smart App Control](https://support.microsoft.com/en-us/topic/what-is-smart-app-control-285ea03d-fa88-4d56-882e-6698afdb7003)
is on by default on many clean Windows 11 installs, and it blocks executables
that are neither signed nor known to Microsoft. Releases will be code-signed
once signing is set up (see [maintainers.md](maintainers.md#code-signing)).
After that, the install script and `--self-update` notice the signature and
do nothing extra.

Until then, the script signs `ray.exe` locally:

- It creates a code-signing certificate, `CN=ray-local-signing`, in your user
  certificate store, with a key that can't be exported.
- It trusts that certificate as a publisher for your user account only.
- It signs `ray.exe` with it.

This grants no trust to anyone else's machine. One caveat: any program
running as you could use that certificate to sign other code that Smart App
Control would then allow. If Smart App Control is off (check *Windows
Security > App & browser control*), install with `-NoSign`.

## Verifying a download

Every release from v0.4.0 publishes `ray.exe.sha256`. The scripts check it
for you; to check by hand:

```powershell
(Get-FileHash ray.exe -Algorithm SHA256).Hash   # compare with ray.exe.sha256
```

A matching checksum shows the download wasn't corrupted. To prove the binary
was built from this repository by its CI, check its
[build attestation](https://docs.github.com/actions/security-for-github-actions/using-artifact-attestations)
with the GitHub CLI:

```powershell
gh attestation verify ray.exe --repo tonybenoy/ray
```

## With a package manager

```powershell
scoop install https://github.com/tonybenoy/ray/releases/latest/download/ray.json
```

Every release from v0.4.0 carries a Scoop manifest, so this works now.

Installing with `winget install TonyBenoy.Ray` and `choco install ray` will
work once ray is published to those repositories; see
[maintainers.md](maintainers.md#publishing-to-package-managers).

## Manually, or from source

Download `ray.exe` and `ray.exe.sha256` from the
[latest release](https://github.com/tonybenoy/ray/releases/latest), verify the
file as shown above, and put it in a folder on your PATH.

To build it yourself you need [Rust](https://rustup.rs):

```powershell
git clone https://github.com/tonybenoy/ray.git
cd ray
cargo build --release      # produces target\release\ray.exe
```

Building it yourself is the alternative to local signing if Smart App Control
blocks the release binary.

## Updating

If you installed with the install script or by hand:

```powershell
ray --self-update
```

This checks the latest release and does nothing if you're already up to date.
Otherwise it downloads the release and verifies its checksum, then signs it
locally if needed. It then swaps it in place of the running `ray.exe`, putting
the old one back if the swap fails.

If you installed with winget, scoop or Chocolatey, update with that package
manager instead (`ray -Syu` does it), so that it keeps track of the version.

## Uninstalling

If you used a package manager, uninstall with it (for example
`ray -R TonyBenoy.Ray`). Otherwise:

```powershell
# The program
Remove-Item "$env:USERPROFILE\.local\bin\ray.exe", "$env:USERPROFILE\.local\bin\ray.exe.old" -ErrorAction SilentlyContinue

# The local signing certificate, if the install script created one
Get-ChildItem Cert:\CurrentUser\My, Cert:\CurrentUser\TrustedPublisher |
    Where-Object Subject -eq 'CN=ray-local-signing' |
    Remove-Item

# The tab-completion line in your $PROFILE, if you added it
notepad $PROFILE
```

The install script may have added `%USERPROFILE%\.local\bin` to your user PATH.
Other tools, such as uv and pipx, install there too, so check before you remove
it (*Settings > System > About > Advanced system settings > Environment
Variables*).
