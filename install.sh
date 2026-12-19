#!/bin/bash
set -euo pipefail

blue='' red='' reset=''
if [[ -t 2 && -z ${NO_COLOR+x} && ${TERM:-} != dumb ]]; then
    blue=$'\033[1;36m' red=$'\033[1;31m' reset=$'\033[0m'
fi
info() { printf '%s==>%s %s\n' "$blue" "$reset" "$*" >&2; }
fail() { printf '%serror:%s %s\n' "$red" "$reset" "$*" >&2; exit 1; }

(( $# <= 1 )) || fail "Usage: bash install.sh [path/to/sudok]"
[[ -x /usr/bin/realpath && -x /usr/bin/install ]] || fail "Install coreutils with 'sudo apt install coreutils'."
script=$(/usr/bin/realpath -- "${BASH_SOURCE[0]}") || fail "Cannot locate install.sh."
root=${DESTDIR:-}
priv=()
if [[ -n $root ]]; then
    [[ $root == /* ]] || fail "DESTDIR must be an absolute staging path."
    root=$(/usr/bin/realpath -m -- "$root") || fail "Cannot resolve DESTDIR."
    [[ $root != / ]] || fail "DESTDIR must not be /."
elif (( EUID != 0 )); then
    [[ -x /usr/bin/sudo ]] || fail "Ask your administrator to install sudo or use DESTDIR for staging."
    priv=(/usr/bin/sudo --)
fi

# Resolve explicit paths relative to the caller before entering the checkout.
if (( $# )); then
    binary=$(/usr/bin/realpath -e -- "$1") || fail "Cannot find the supplied binary."
fi
cd -- "${script%/*}" || fail "Cannot enter the installer directory."
units=("$PWD/systemd/sudok.service" "$PWD/systemd/sudok.timer")
for asset in completions/sudok.bash completions/_sudok "${units[@]}"; do
    [[ -f $asset && -r $asset ]] || fail "Missing $asset. Use a complete checkout or release archive."
done
if [[ -z $root && -d /run/systemd/system && ! -x /usr/bin/systemctl ]]; then
    fail "Install systemd with 'sudo apt install systemd' to reload the units."
fi

if (( $# == 0 )) && [[ -f Cargo.toml ]]; then
    (( EUID != 0 )) || fail "Build as your regular user with 'bash install.sh' without sudo."
    [[ -f Cargo.lock ]] || fail "Missing Cargo.lock. Restore it from the repository."
    for tool in sed dpkg; do
        command -v "$tool" >/dev/null || fail "Missing $tool. Run 'sudo apt install $tool'."
    done
    minimum=$(sed -nE 's/^[[:space:]]*rust-version[[:space:]]*=[[:space:]]*"([0-9.]+)".*/\1/p' Cargo.toml)
    [[ $minimum =~ ^[0-9]+\.[0-9]+(\.[0-9]+)?$ ]] || fail "Cannot read rust-version from Cargo.toml."
    export PATH="$PATH:${CARGO_HOME:-${HOME:-}/.cargo}/bin"
    rust_help="Install Rust $minimum or newer with Cargo from https://rustup.rs or run 'rustup update stable'."
    version=$(rustc --version 2>/dev/null) || fail "rustc is unavailable. $rust_help"
    [[ $version =~ ^rustc[[:space:]]+([0-9]+\.[0-9]+\.[0-9]+) ]] || fail "Cannot identify the Rust version."
    dpkg --compare-versions "${BASH_REMATCH[1]}" ge "$minimum" || fail "Found $version. $rust_help"
    cargo --version >/dev/null 2>&1 || fail "Cargo is unavailable. $rust_help"
    command -v cc >/dev/null || fail "A C linker is required. Run 'sudo apt install build-essential'."

    info "Building sudok with $version"
    export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
    [[ $CARGO_TARGET_DIR == /* ]] || CARGO_TARGET_DIR="$PWD/$CARGO_TARGET_DIR"
    cargo build --release --locked || fail "Compilation failed. Resolve the Cargo error above and rerun bash install.sh."
    binary="$CARGO_TARGET_DIR/${CARGO_BUILD_TARGET:+$CARGO_BUILD_TARGET/}release/sudok"
elif (( $# == 0 )); then
    binary="$PWD/sudok"
fi

[[ -f $binary && -x $binary ]] || fail "Expected an executable sudok binary at $binary."
version=$("$binary" --version) || fail "Cannot run $binary. Check the binary and CPU architecture."
[[ $version == 'sudok '* ]] || fail "The binary did not identify itself as sudok."

# Only the fixed installation commands may request privileges. Staging never does.
bin="$root/usr/local/bin/sudok"
bash_file="$root/usr/local/share/bash-completion/completions/sudok"
zsh_file="$root/usr/local/share/zsh/site-functions/_sudok"
unit_dir="$root/etc/systemd/system"
if [[ -n $root ]]; then
    for dest in "$bin" "$bash_file" "$zsh_file" "$unit_dir"/sudok.{service,timer}; do
        [[ $(/usr/bin/realpath -m -- "$dest") == "$root/"* ]] || fail "Install path escapes DESTDIR."
    done
fi
info "Installing $version, shell completions and systemd units"
"${priv[@]}" /usr/bin/install -DTm 0755 -- "$binary" "$bin"
"${priv[@]}" /usr/bin/install -DTm 0644 -- "$PWD/completions/sudok.bash" "$bash_file"
"${priv[@]}" /usr/bin/install -DTm 0644 -- "$PWD/completions/_sudok" "$zsh_file"
"${priv[@]}" /usr/bin/install -Dm 0644 -t "$unit_dir" -- "${units[@]}"
if [[ -z $root && -d /run/systemd/system ]]; then
    "${priv[@]}" /usr/bin/systemctl daemon-reload
fi

installed=$("$bin" --version) || fail "Installed binary failed verification at $bin."
[[ $installed == "$version" ]] || fail "Installed version does not match the selected binary."
info "Verified $installed at $bin"
if [[ -z $root ]]; then
    info "Boot maintenance is unchanged. Enable it with 'sudok auto on'."
fi
