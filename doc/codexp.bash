_codexp_complete() {
    local choices='' cur=${COMP_WORDS[COMP_CWORD]}
    local pos=$COMP_CWORD
    if [[ ${COMP_WORDS[0]##*/} == codex-update ]]; then
        choices='check plan boot status confirm restart --help'
        if ((pos>1)); then
            choices='--json'
            [[ ${COMP_WORDS[1]} == status ]] && choices+=' --watch'
        fi
    else
    case $COMP_CWORD in
        1) choices='list search recipe example status doctor update plugin mcp skill sources --lang --md --json --help --version' ;;
        2) case ${COMP_WORDS[1]} in
            doctor) choices='network' ;;
            update) choices='check plan boot status confirm restart' ;;
            recipe|example|ricetta|esempio) choices=$(command codexp list 2>/dev/null | awk '{print $1}') ;;
            *) choices='--md --json' ;;
           esac ;;
        3|4) if [[ ${COMP_WORDS[1]} == update ]]; then
                choices='--json'
                [[ ${COMP_WORDS[2]} == status ]] && choices+=' --watch'
             fi ;;
    esac
    fi
    mapfile -t COMPREPLY < <(compgen -W "$choices" -- "$cur")
}
complete -F _codexp_complete codexp xp codex-update
