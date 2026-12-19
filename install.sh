#!/bin/sh
set -eu
PATH=/usr/sbin:/usr/bin:/sbin:/bin
base=$(dirname -- "$0")
binary=${1:-"$base/target/release/sudok"}
if [ "$#" -gt 1 ] || [ ! -f "$binary" ]; then
    echo "Usage: $0 [path/to/sudok] (default: target/release/sudok)" >&2
    exit 2
fi

root=${DESTDIR:-}
case "$root" in
    '') [ "$(id -u)" = 0 ] || { echo "Run as root or set DESTDIR for staging." >&2; exit 1; } ;;
    /*) root=$(realpath -m -- "$root"); [ "$root" != / ] || exit 2 ;;
    *) echo "DESTDIR must be an absolute staging path." >&2; exit 2 ;;
esac

install -DTm 0755 -- "$binary" "$root/usr/local/bin/sudok"
install -DTm 0644 -- "$base/completions/sudok.bash" "$root/usr/local/share/bash-completion/completions/sudok"
install -DTm 0644 -- "$base/completions/_sudok" "$root/usr/local/share/zsh/site-functions/_sudok"
for unit in sudok.service sudok.timer; do
    install -DTm 0644 -- "$base/systemd/$unit" "$root/etc/systemd/system/$unit"
done
if [ -z "$root" ] && [ -d /run/systemd/system ]; then
    systemctl daemon-reload
fi
echo "Installed sudok. Use 'sudok auto on' to enable boot maintenance."
