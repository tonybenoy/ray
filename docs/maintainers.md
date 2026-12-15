# Maintaining ray

## CI

`.github/workflows/build.yaml` runs on every pull request and every push to `main`.

| Job          | Runs                    | Does                                                         |
|--------------|-------------------------|--------------------------------------------------------------|
| `build`      | always                  | `cargo fmt --check`, `clippy -D warnings`, tests, release build, SHA-256. On `main` it also signs (if set up) and records a build attestation |
| `release`    | on `main`               | publishes `v<version>` if that release doesn't exist yet      |
| `winget`     | after a new release     | opens a PR to `microsoft/winget-pkgs`, if enabled            |
| `chocolatey` | after a new release     | packs and pushes to the Chocolatey community repository, if enabled |

## Releasing

1. Bump `version` in `Cargo.toml`, run `cargo build` to update `Cargo.lock`, and
   add the release to `CHANGELOG.md`.
2. Merge to `main`.

CI creates the `v<version>` tag at that commit and a release with:

- `ray.exe`
- `ray.exe.sha256`: checked by the install script and `--self-update`
- `ray.json`: the Scoop manifest
- generated release notes

A release is never replaced. Merging without a version bump runs the checks and
skips publishing, so a tag always matches the binary built from it. To fix a bad
release, bump the version and release again.

## Publishing to package managers

Each step is skipped until its repository variable is set (*Settings > Secrets
and variables > Actions*), so the workflow runs as before until you're ready.

| To enable    | Variables                                     | Secrets              |
|--------------|-----------------------------------------------|----------------------|
| Code signing | `SIGNPATH_ORGANIZATION_ID`, optionally `SIGNPATH_PROJECT_SLUG` (default `ray`) and `SIGNPATH_POLICY_SLUG` (default `release-signing`) | `SIGNPATH_API_TOKEN` |
| winget       | `WINGET_PUBLISH=true`                         | `WINGET_TOKEN`       |
| Chocolatey   | `CHOCO_PUBLISH=true`                          | `CHOCO_API_KEY`      |

### Code signing

Real signing removes the need for local self-signing and stops Smart App
Control and SmartScreen warnings for everyone.

1. Apply to the [SignPath Foundation](https://signpath.org), which signs open
   source projects for free. Approval is manual and requires a public repository
   with an OSI license (MIT qualifies).
2. In SignPath, create a project (slug `ray`) with the GitHub Actions
   integration and a release signing policy (slug `release-signing`).
3. Set the variables and secret above.

From the next release on, CI uploads the unsigned `ray.exe` to SignPath and
waits for the signed file. It then checks that the signature verifies before
computing the checksum, so the checksum is of the signed binary.

### winget

winget-pkgs only accepts automated updates for packages that already exist, so
the first version is submitted by hand:

```powershell
winget install Microsoft.WingetCreate
wingetcreate new https://github.com/tonybenoy/ray/releases/download/v0.4.0/ray.exe
```

Use the identifier `TonyBenoy.Ray`, installer type `portable`, and command alias
`ray`. Once that PR is merged:

1. Fork `microsoft/winget-pkgs` under your account.
2. Create a classic personal access token with the `public_repo` scope.
3. Save it as the `WINGET_TOKEN` secret, and set `WINGET_PUBLISH=true`.

Each release then opens an update PR through
[winget-releaser](https://github.com/vedantmgoyal9/winget-releaser).

### Chocolatey

1. Create an account at [community.chocolatey.org](https://community.chocolatey.org)
   and copy your API key.
2. Save it as the `CHOCO_API_KEY` secret, and set `CHOCO_PUBLISH=true`.

Each release fills in `packaging/chocolatey` (version and checksum), packs it
and pushes it. New packages and versions go through Chocolatey's moderation
before they appear. The package downloads `ray.exe` from the GitHub release at
install time and checks its SHA-256.

### Scoop

There's nothing to set up: every release carries `ray.json`, installable by URL.
To be listed in a public bucket, submit that manifest to
[ScoopInstaller/Extras](https://github.com/ScoopInstaller/Extras). Its
`checkver` and `autoupdate` fields let the bucket's bot pick up new releases.
