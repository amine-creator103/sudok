#!/bin/sh
set -eu
cd "$(dirname -- "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
export DESTDIR="$tmp/stage directory"
printf '#!/bin/sh\nexit 0\n' > "$tmp/test binary"
./install.sh "$tmp/test binary"
bin="$DESTDIR/usr/local/bin/sudok"
test "$(stat -c %a "$bin")" = 755
cmp "$bin" "$tmp/test binary"
cmp completions/sudok.bash "$DESTDIR/usr/local/share/bash-completion/completions/sudok"
cmp completions/_sudok "$DESTDIR/usr/local/share/zsh/site-functions/_sudok"
for unit in sudok.service sudok.timer; do
    cmp "systemd/$unit" "$DESTDIR/etc/systemd/system/$unit"
done
test ! -e "$DESTDIR/etc/systemd/system/timers.target.wants/sudok.timer"
touch "$DESTDIR/usr/local/bin/keep"
./uninstall.sh
./uninstall.sh
test -f "$DESTDIR/usr/local/bin/keep"
test "$(find "$DESTDIR" ! -type d | wc -l)" -eq 1
if command -v systemd-analyze >/dev/null; then
    systemd-analyze verify --man=no systemd/sudok.service systemd/sudok.timer
fi
