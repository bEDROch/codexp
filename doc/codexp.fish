for cmd in codexp xp
    complete -c $cmd -f -n '__fish_use_subcommand' -a 'list search recipe example status doctor update plugin mcp skill sources'
    complete -c $cmd -f -n '__fish_seen_subcommand_from doctor' -a network
    complete -c $cmd -f -n '__fish_seen_subcommand_from update' -a 'check status'
    complete -c $cmd -f -n '__fish_seen_subcommand_from recipe example ricetta esempio' -a '(codexp list | string match -r "^\S+")'
    for opt in lang md json help version
        complete -c $cmd -f -l $opt
    end
end
