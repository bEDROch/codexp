_codexp_complete() {
    local choices='' cur=${COMP_WORDS[COMP_CWORD]}
    case $COMP_CWORD in
        1) choices='list search recipe example status doctor update plugin mcp skill sources --lang --md --json --help --version' ;;
        2) case ${COMP_WORDS[1]} in
            doctor) choices='network' ;;
            update) choices='check status' ;;
            recipe|example|ricetta|esempio) choices=$(command codexp list 2>/dev/null | awk '{print $1}') ;;
            *) choices='--md --json' ;;
           esac ;;
    esac
    mapfile -t COMPREPLY < <(compgen -W "$choices" -- "$cur")
}
complete -F _codexp_complete codexp xp
