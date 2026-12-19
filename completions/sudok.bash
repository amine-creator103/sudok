_sudok() {
    local cur=${COMP_WORDS[COMP_CWORD]} index=1
    local choices='up i r rm rf clean auto status logs help --'
    COMPREPLY=()
    if (( COMP_CWORD > 1 )) && [[ ${COMP_WORDS[1]} == --dry-run ]]; then
        index=2
    else
        choices+=' --dry-run --help --version'
    fi

    if (( COMP_CWORD == index )); then
        mapfile -t COMPREPLY < <(compgen -W "$choices" -- "$cur")
        return
    fi

    case ${COMP_WORDS[index]} in
        i)
            [[ $cur == -* ]] && return 0
            mapfile -t COMPREPLY < <(apt-cache pkgnames "$cur" 2>/dev/null)
            ;;
        r)
            mapfile -t COMPREPLY < <(dpkg-query -W -f='${db:Status-Status} ${Package}\n' 2>/dev/null |
                awk -v p="$cur" '$1 == "installed" && index($2,p) == 1 { print $2 }')
            ;;
        auto)
            if (( COMP_CWORD == index + 1 )); then
                mapfile -t COMPREPLY < <(compgen -W 'on off' -- "$cur")
            fi
            ;;
        up|clean|status|logs|help|--help|--version) ;;
        rm|rf)
            (( COMP_CWORD == index + 1 )) || return 0
            ;&
        *)
            if [[ ${COMP_WORDS[index]} == -- ]] && (( COMP_CWORD == index + 1 )); then
                mapfile -t COMPREPLY < <(compgen -c -- "$cur")
            else
                compopt -o filenames 2>/dev/null || :
                mapfile -t COMPREPLY < <(compgen -f -- "$cur")
            fi
            ;;
    esac
}
complete -F _sudok sudok
