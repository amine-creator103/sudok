#!/usr/bin/env bash
set -eu
cd "$(dirname "$0")/.."
source completions/sudok.bash
apt-cache() { [[ $1 == pkgnames && $2 == vim ]] && printf 'vim\nvim-common\n'; }
dpkg-query() { printf 'installed vim\nconfig-files vim-common\ninstalled nano\n'; }

check() {
    local expected=$1
    shift
    COMP_WORDS=(sudok "$@")
    COMP_CWORD=$((${#COMP_WORDS[@]} - 1))
    _sudok
    [[ ${COMPREPLY[*]} == "$expected" ]] || {
        printf 'Unexpected completions for %s: %s\n' "$*" "${COMPREPLY[*]}" >&2
        exit 1
    }
}
check --dry-run --d
check --dry-run --dry-run
check _sudok -- _sudok
check 'r rm rf' --dry-run r
check 'on off' auto o
check 'vim vim-common' --dry-run i git vim
check vim r v
check completions/_sudok rf completions/_
check '' clean ''

if command -v zsh >/dev/null; then
    zsh -fn completions/_sudok
    zsh -f <<'ZSH'
set -e
words=(sudok --dry-run auto o)
CURRENT=4
compadd() { [[ "$*" == '-- on off' ]]; }
source completions/_sudok
words=(sudok i vim)
CURRENT=3
PREFIX=vim
apt-cache() { print -l vim vim-common; }
compadd() { [[ "$*" == '-a packages' && "${packages[*]}" == 'vim vim-common' ]]; }
source completions/_sudok
ZSH
fi
