#!/bin/zsh
# Open the Linux TUI on a host already configured for SSH.
dest=${CODEXP_SSH:-}
printf 'Codexp · SSH\nuser@host or SSH alias [%s] › ' "$dest"
IFS= read -r choice || exit 1
dest=${choice:-$dest}
if [[ -z "$dest" || "$dest" == -* || "$dest" == *[^a-zA-Z0-9._@-]* ]]; then
  print -u2 'Enter an SSH alias or user@host.'
  exit 2
fi
exec /usr/bin/ssh -t "$dest" 'export PATH="$HOME/.local/bin:$HOME/.cargo/bin:$PATH"; exec codexp'
