# sudok

[![CI](https://github.com/amine-creator103/sudok/actions/workflows/ci.yml/badge.svg)](https://github.com/amine-creator103/sudok/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/amine-creator103/sudok)](https://github.com/amine-creator103/sudok/releases/latest)
[![MIT](https://img.shields.io/badge/license-MIT-16806a)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.85%2B-b7410e)](Cargo.toml)

Short commands for native `sudo`, APT and opt-in boot maintenance on Debian and Ubuntu. The Rust binary uses only the standard library. No background process runs between maintenance jobs.

```bash
sudok --dry-run up
sudok i curl git
sudok status
sudok systemctl status ssh
```

## Install

Run these commands as your regular user on Debian or Ubuntu.

```bash
git clone https://github.com/amine-creator103/sudok.git
cd sudok
bash install.sh
```

The installer checks the Rust minimum in [Cargo.toml](Cargo.toml), Cargo and the system linker, then runs `cargo build --release --locked`. If a tool is missing, follow the printed instructions and rerun `bash install.sh`. For a fresh development environment, install [Rust with Cargo](https://rustup.rs) and the `build-essential` package.

Only the file installation and systemd reload use `sudo`. The installer verifies `/usr/local/bin/sudok --version`. Rerunning it updates the binary, Bash and Zsh completions and systemd units. **Boot maintenance stays opt-in.** Existing timer settings are preserved.

### Prebuilt binaries

Download the archive for your architecture from [Releases](https://github.com/amine-creator103/sudok/releases), verify it against the accompanying `SHA256SUMS` and extract it. Pass the verified executable to this checkout's installer to skip compilation, including for v0.1.0.

```bash
bash install.sh /path/to/extracted/sudok
```

Release archives containing the updated installer also support `bash install.sh` directly beside the bundled binary. Neither prebuilt route needs Rust or Cargo.

### Staging and shell setup

From any working directory, use an absolute staging root to install without privileges or systemd changes.

```bash
DESTDIR="$PWD/stage" bash /path/to/sudok/install.sh
```

Completions go under `/usr/local/share` and units under `/etc/systemd/system`. Start a new shell with bash-completion or Zsh's compinit enabled. Set `NO_COLOR=1` to disable colors.

## Commands

| Command | Behavior |
| --- | --- |
| `sudok up` | Refresh APT indexes. Only after success, run a conservative upgrade with package removals disabled. |
| `sudok i <pkg>...` | Install one or more packages. Architecture qualifiers such as `libc6:amd64` are supported. |
| `sudok r <pkg>...` | Request package removal without purging configuration or running autoremove. Review APT's proposed changes. |
| `sudok rm <path>` | Confirm and remove one regular file. |
| `sudok rf <path>` | Confirm recursive removal of one directory or file. |
| `sudok clean` | Explicitly clear downloaded APT package archives. |
| `sudok auto on` | Enable the maintenance timer for the next boot. |
| `sudok auto off` | Disable and stop the timer. An existing APT job can finish. |
| `sudok status` | Simulate an upgrade from cached indexes and show timer and service state. |
| `sudok logs` | Read up to 100 visible journal entries tagged `sudok`. |
| `sudok help` | Display usage. Use `--version` for the build version. |
| `sudok <command> [args...]` | Forward unrecognized commands and their arguments to native sudo. |
| `sudok -- <command> [args...]` | Force native delegation for a command that shares a shortcut name. |

Put **`--dry-run` first** to validate and preview the exact argument lists without starting child processes, requesting credentials, writing history or making changes. Paths must exist for the removal checks. The preview shows arguments on screen.

```bash
sudok --dry-run i git curl
sudok --dry-run rf "$HOME/old-build"
sudok --dry-run auto on
sudok --dry-run -u nobody id
```

## Safety and permissions

- Run `sudok` as your regular user. Privileged shortcuts invoke `/usr/bin/sudo` with fixed program paths and separate arguments. Native sudo handles authentication and policy. The installer never replaces sudo, grants setuid permissions or edits sudoers. No credentials are collected or stored by sudok.
- Both removal commands require a terminal and the exact word `REMOVE`. They reject protected system trees, top-level directories, home roots, the working directory and its ancestors, symlinks, mount points and their parents. Paths containing `..`, control characters or non-UTF-8 names are rejected. The path and device/inode are checked again after confirmation. Avoid shared or changing paths. Checks cannot prevent every concurrent rename during authentication.
- Guards apply only to built-in shortcuts. Delegated commands, including `sudok -- ...`, follow native sudo policy. They can perform destructive actions. Treat the shortcuts as convenience checks.
- Interactive package commands retain APT prompts. The progress bar counts completed steps. Native tools display their own progress. A failed step stops the sequence and returns its exit status.
- Manual operations send fixed action labels and results to the local journal when available. Delegation records only a handoff. The systemd service logs APT output. Journal permissions and retention determine what `sudok logs` can show. Native sudo and APT have their own logging policies.

## Boot maintenance

```bash
sudok auto on
sudok status
sudok logs
sudok auto off
```

The [timer](systemd/sudok.timer) runs once per boot, approximately three to five minutes after startup. The [service](systemd/sudok.service) orders itself after network readiness and scheduled APT jobs. It retries downloads and requires a complete index refresh before upgrading.

The upgrade waits up to 120 seconds for the dpkg lock. Failures including index lock contention trigger another attempt after two minutes, limited to three starts in 24 hours. No lock files are deleted. The service keeps local configuration when dpkg asks, disallows package removal and runs no file cleanup, cache cleaning or autoremove. Package upgrades themselves can change installed files and restart services.

## Uninstall

From the extracted archive or source checkout, run `sudo ./uninstall.sh`. It disables the timer and removes the installed binary, shell completions and units. If maintenance is still running, retry after it finishes. Package upgrades and journal history remain in place.

## Development

```bash
cargo fmt --check
cargo clippy --locked --offline --all-targets -- -D warnings
cargo test --locked --offline --all-targets
bash tests/completions.sh
sh tests/packaging.sh
```

Tests use dry runs, rejected input, mocked completions and temporary staging directories. They never require root. Zsh and systemd checks run when the tools are available. [CI](.github/workflows/ci.yml) tests both architectures on native runners. Version tags publish the tested archives and SHA-256 checksums.

[MIT license](LICENSE)
