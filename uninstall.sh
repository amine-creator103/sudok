#!/bin/sh
set -eu
PATH=/usr/sbin:/usr/bin:/sbin:/bin
root=${DESTDIR:-}
case "$root" in
    '') [ "$(id -u)" = 0 ] || { echo "Run as root or set DESTDIR for staging." >&2; exit 1; } ;;
    /*) root=$(realpath -m -- "$root"); [ "$root" != / ] || exit 2 ;;
    *) echo "DESTDIR must be an absolute staging path." >&2; exit 2 ;;
esac

if [ -z "$root" ] && [ -d /run/systemd/system ]; then
    if [ -f /etc/systemd/system/sudok.timer ]; then
        systemctl disable --now sudok.timer
    fi
    # A running oneshot service is usually "activating". Never interrupt dpkg.
    state=$(systemctl show -p ActiveState --value sudok.service)
    case "$state" in
        inactive|failed) ;;
        *) echo "Maintenance is $state. Retry when it has finished." >&2; exit 1 ;;
    esac
fi

rm -f -- "$root/usr/local/bin/sudok" \
    "$root/usr/local/share/bash-completion/completions/sudok" \
    "$root/usr/local/share/zsh/site-functions/_sudok" \
    "$root/etc/systemd/system/sudok.timer" "$root/etc/systemd/system/sudok.service"
if [ -z "$root" ] && [ -d /run/systemd/system ]; then
    systemctl daemon-reload
fi
