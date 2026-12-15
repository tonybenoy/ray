# Contributing to ray

Issues and pull requests are welcome. For a bigger change, please open an issue
first so we can agree on the approach.

## Setup

You need [Rust](https://rustup.rs) (stable). ray targets Windows, but almost all
of it is pure logic, so `cargo test` passes on any platform.

```powershell
cargo test                                  # unit tests
cargo fmt                                   # formatting (CI runs fmt --check)
cargo clippy --all-targets -- -D warnings   # lints, as CI runs them
cargo run -- --dry-run -Syu                 # print what a command would run
```

`--dry-run` is the quickest way to check a mapping against a real terminal
without changing anything.

## How the code fits together

```text
main.rs         reads arguments, calls plan(), runs the Action
plan.rs         pure: command line -> Action (operations, modifiers, global options)
backend.rs      pure: backend-neutral Task -> winget / scoop / choco command line
exec.rs         runs the package manager (streamed, captured for parsing, or
                several side by side for --parallel)
query.rs        asks the package manager questions and parses the answers
table.rs        pure: parses winget's fixed-width tables, scoop's tables, choco's -r output
ui.rs           pacman-style output: progress lines, prompts, -Qq, -Ps
search.rs       the yay-style picker (ray <term>)
owns.rs         -Qo
clean.rs        -Sc and -Yc (old side-by-side versions, from the registry)
completions.rs  the PowerShell completion script and `ray __complete`
self_update.rs  --self-update (runs the embedded self-update.ps1)
```

A command line goes through two layers. `plan` turns, say, `-Syu vim` into
`[ConfirmUpgrade, UpgradeAll, Install vim]`. Each backend then spells those
tasks as its own command lines. All of that is pure, so nearly every behaviour
can be unit-tested without running a package manager. Side effects are kept to
`exec`, `query`, `ui`, `search`, `owns` and `self_update`.

### Rules worth keeping

- **Keep `plan`, `backend` and `table` pure.** No I/O in them, so tests stay fast and
  run anywhere.
- **Parse winget output by column position, never by header text.** winget
  translates its headers.
- **Progress goes to stderr; stdout is the package manager's output**, so pipes
  keep working.
- **Unknown or unsupported pacman flags are errors**, not silent guesses.
- **Exit with the package manager's exit code** when it fails.

## Adding an operation or modifier

1. `plan.rs`: allow the modifier in `is_modifier`, add any long form in
   `Operation::parse`, record it on `Operation`, and handle it in
   `Operation::action`. That usually means emitting a `Task` or a new
   `Action`.
2. `backend.rs`: if it needs a new `Task`, spell it for each backend in
   `Backend::command`. The compiler will point at every match to update.
3. Tests: add cases to `plan.rs` (and `backend.rs`) covering the mapping and
   the error cases.
4. Docs: update `HELP` in `lib.rs`, [docs/usage.md](docs/usage.md),
   the `FIRST` and `LONG` lists in `completions.rs`, and `CHANGELOG.md`.

## Adding a backend

1. Add a variant to `Backend` and follow the compiler errors: `from_name`,
   `name`, `program`, `install_hint`, `command`, `noconfirm_options`,
   `names_command` and `install_exact`.
2. List its own commands in `Backend::is_passthrough` (`plan.rs`).
3. Teach `query.rs` to parse its output, and add a parser to `table.rs` if
   none of the existing ones fit.
4. Add tests with real captured output, plus a column in
   [docs/backends.md](docs/backends.md).

## Pull requests

- CI must pass: format, clippy, tests and the release build.
- Keep changes focused, and describe what you checked against the real package
  manager (dry runs, or real runs on your machine).
- Don't bump the version in a PR; releases are cut by the maintainer (see
  [docs/maintainers.md](docs/maintainers.md)).

By contributing you agree that your contributions are licensed under the
[MIT License](LICENSE).
