#!/bin/sh
set -eu
repo=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd -P)
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
cd "$tmp"
export DESTDIR="$tmp/stage directory" CARGO_TARGET_DIR="$tmp/build directory"
export CARGO_NET_OFFLINE=true
bin="$DESTDIR/usr/local/bin/sudok"
pkg="$tmp/release archive"
mkdir -p "$pkg" stubs "$CARGO_TARGET_DIR/release"
cp -R "$repo/install.sh" "$repo/completions" "$repo/systemd" "$pkg/"

reject() {
    if bash "$@" >output 2>&1; then
        echo "Unexpected installation success: $*" >&2
        exit 1
    fi
}

# A missing binary prevents writes even if path validation regresses.
for invalid in relative /; do
    DESTDIR="$invalid" reject "$pkg/install.sh" missing
    grep -qi DESTDIR output
done

# Source build and reinstall from outside the checkout, entirely in staging.
if command -v cargo >/dev/null && command -v rustc >/dev/null; then
    bash "$repo/install.sh"
    bash "$repo/install.sh"
    cmp "$bin" "$CARGO_TARGET_DIR/release/sudok"
    "$bin" --version | grep '^sudok '
fi

# Prebuilt files must not invoke Cargo, even when the caller has no toolchain.
cat > stubs/cargo <<'EOF'
#!/bin/sh
if [ "$1" = --version ]; then echo 'cargo 1.100.0'; exit 0; fi
printf '%s\n' "$PWD" "$*" > "$CARGO_TARGET_DIR/attempt"
exit 73
EOF
printf '%s\n' '#!/bin/sh' 'echo "rustc 1.100.0"' > stubs/rustc
cat > "$pkg/sudok" <<'EOF'
#!/bin/sh
[ "$*" = --version ] || exit 1
echo 'sudok 0.1.0'
if [ "$0" = "$DESTDIR/usr/local/bin/sudok" ]; then touch "$DESTDIR/../verified"; fi
EOF
chmod +x stubs/* "$pkg/sudok"
export PATH="$tmp/stubs:$PATH"
mkdir escape outside
ln -s "$tmp/outside" escape/usr
DESTDIR="$tmp/escape" reject "$pkg/install.sh"
test ! -e outside/local
bash "$pkg/install.sh"
test -f "$tmp/verified"
cmp "$bin" "$pkg/sudok"
bash "$repo/install.sh" "release archive/sudok"
test "$(stat -c %a "$bin")" = 755
test ! -f "$CARGO_TARGET_DIR/attempt"
printf '%s\n' '#!/bin/sh' 'echo "other 1.0.0"' > wrong
chmod +x wrong
reject "$repo/install.sh" "$tmp/wrong"
cmp "$bin" "$pkg/sudok"
cmp "$repo/completions/sudok.bash" "$DESTDIR/usr/local/share/bash-completion/completions/sudok"
cmp "$repo/completions/_sudok" "$DESTDIR/usr/local/share/zsh/site-functions/_sudok"
for unit in sudok.service sudok.timer; do
    cmp "$repo/systemd/$unit" "$DESTDIR/etc/systemd/system/$unit"
done
test ! -e "$DESTDIR/etc/systemd/system/timers.target.wants/sudok.timer"

# Detect missing tools and read the minimum from the manifest.
mkdir missing
for tool in rustc cargo; do
    printf '%s\n' '#!/bin/sh' 'exit 127' > "missing/$tool"
    chmod +x "missing/$tool"
    PATH="$tmp/missing:$PATH" reject "$repo/install.sh"
    grep -qi "$tool" output
    rm "missing/$tool"
done
printf '%s\n' '[package]' 'rust-version = "1.101"' > "$pkg/Cargo.toml"
touch "$pkg/Cargo.lock"
reject "$pkg/install.sh"
grep -q '1.101' output
test ! -f "$CARGO_TARGET_DIR/attempt"

# A failed build must never replace a working install with a stale binary.
stale="$CARGO_TARGET_DIR/release/sudok"
printf '%s\n' '#!/bin/sh' 'echo "sudok 0.0.1"' > "$stale"
chmod +x "$stale"
printf '%s\n' '#!/bin/sh' 'echo "rustc 1.50.0"' > stubs/rustc
reject "$repo/install.sh"
grep -qi 'rust' output
test ! -f "$CARGO_TARGET_DIR/attempt"
printf '%s\n' '#!/bin/sh' 'echo "rustc 1.100.0"' > stubs/rustc
reject "$repo/install.sh"
printf '%s\n' "$repo" 'build --release --locked' | cmp - "$CARGO_TARGET_DIR/attempt"
cmp "$bin" "$pkg/sudok"

touch "$DESTDIR/usr/local/bin/keep"
"$repo/uninstall.sh"
"$repo/uninstall.sh"
test -f "$DESTDIR/usr/local/bin/keep"
test "$(find "$DESTDIR" ! -type d | wc -l)" -eq 1
if command -v systemd-analyze >/dev/null; then
    systemd-analyze verify --man=no "$repo/systemd/sudok.service" "$repo/systemd/sudok.timer"
fi
