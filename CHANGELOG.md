# Changelog

## 0.3.1 · Documentation update

- Refresh the English and Italian manuals, command help, recipes and download instructions.

## 0.3.0 · Built-in Update Manager

- Integrate Codex maintenance in Rust. Share one engine across tab 5, codexp update and xp update.
- Compare the active launcher, separate system package, daemon and running server. Preview npm and inspect Remote Control and boot status.
- Preserve personal staging, confirmation, managed background jobs and receipt compatibility. Record deferred direct restarts.
- **Behavior change** — use `xp update check` for local inspection. Bare `xp update` starts guided maintenance.

## 0.2.0 · Open Source Foundation

First public preview. Includes the Rust terminal companion, 34 English and Italian recipes, automatic locale selection, an SSH launcher, optional maintenance integration, packaging and contributor checks.

Compared to the early Italian prototype, exported JSON now uses English keys and stable recipe IDs. The reader accepts legacy Italian field names. Italian command aliases remain available. The public launcher asks for an SSH destination and requires Codexp on the remote machine.
