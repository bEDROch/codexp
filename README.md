# Codexp · Codex Experience

[Italiano](README.it.md) · [Contributing](CONTRIBUTING.md) · [Translation guide](TRANSLATING.md) · [MIT](LICENSE)

Find a Codex CLI command by what you want to do. Browse 34 recipes, inspect local tools and run diagnostics from a Linux terminal, including over SSH.

**0.3.1 — Built-in Update Manager** is an early preview. This independent community project is not affiliated with or endorsed by OpenAI.

```text
 XP    Codex Experience   demo
 1 Status  2 Recipes  3 Extensions  4 Doctor  5 Update  6 Commands

 / schema
 ▸ schema      Get structured JSON for a script

 Shell / schema   ·   Bash
 Ask for the test command in a specific format.
 Save the final object separately from the event stream.
```

## Try it

**Portable for Linux x86_64.** Download and extract the archive, then run Codexp from the extracted directory. Requires glibc 2.39 or newer and libgcc. [Download the archive](https://github.com/bEDROch/codexp/releases/download/v0.3.1/codexp-0.3.1-linux-x86_64.tar.gz)

```sh
tar -xzf codexp-0.3.1-linux-x86_64.tar.gz
cd codexp-0.3.1-linux-x86_64
./codexp
```

**Arch Linux x86_64 package.** Download the unsigned package and install it from your downloads directory. [Download the package](https://github.com/bEDROch/codexp/releases/download/v0.3.1/codexp-0.3.1-1-x86_64.pkg.tar.zst)

```sh
sudo pacman -U ./codexp-0.3.1-1-x86_64.pkg.tar.zst
codexp
```

To verify a download, save SHA256SUMS in the same directory and run `sha256sum --ignore-missing -c SHA256SUMS`. [Download SHA256SUMS](https://github.com/bEDROch/codexp/releases/download/v0.3.1/SHA256SUMS)

### Build from source

On Linux with Rust 1.91 or newer, Cargo, a C linker and GNU coreutils:

```sh
git clone https://github.com/bEDROch/codexp.git
cd codexp
cargo run --locked --release -- search json
cargo run --locked --release
```

To install for your user, run `cargo install --locked --path .`. To use the short name in your shell, add `alias xp=codexp` if the name is available. The Arch package already ships an `xp` symlink.

The cookbook works offline without Codex. For live checks, put the Codex CLI you want to inspect on PATH. The recipes and command index target **Codex CLI 0.177.1**. Other versions may expose different flags.

## Find a recipe

```sh
codexp recipe tab          # try completion for your active CLI
codexp example tab-script # add Tab completion to a Bash function
codexp search worktree
codexp schema --md        # one card to paste into a conversation
codexp --json > my-book.json
CODEXP_BOOK="$PWD/my-book.json" codexp
```

Recipes are displayed as text. Review a command before running it. To browse from a Mac, use `ssh -t dev@example.org codexp` with your own SSH destination, or open the [Terminal launcher](mac/Codex%20Experience.command) from a local checkout. It runs the Linux executable on the remote host.

## Navigate

Use 1–6 or Tab, arrows to select, Enter to open, Page Up/Down to scroll, Esc to return and q to quit. Press / and type a task. The layout stacks panels on narrower screens. Minimum size is 45×14. Try 75×29 or larger.

| Tab | Try | What happens |
| --- | --- | --- |
| Status | `codexp status` | Compare the active CLI and server versions. Also reports Arch packages when available. |
| Recipes | `codexp search shell` | Find examples by task, code or keyword. |
| Extensions | `codexp mcp`, `codexp plugin`, `codexp skill` | Inspect configured MCP names, installed plugin names, local skills and feature flags. |
| Doctor | `codexp doctor` | Run the summary or use `codexp doctor network` to check connectivity. |
| Update | Tab 5 | Compare installations, preview npm, review startup and manage updates. |
| Commands | Tab 6 | Read help from your installed CLI. |

Doctor and plugin discovery can contact configured services. The skills view looks for SKILL.md under user and project skill directories, up to four levels deep. Use /skills and /mcp inside Codex to confirm session availability. Native command output keeps its original language.

## Why use the update manager?

The executable your shell finds, the daemon installed on disk and the server handling your chats can be on different versions. A second system copy may also appear on PATH. Start with a local check. A separate system version can stay behind even when your personal installation is current.

| Command | Use it to |
| --- | --- |
| `xp update check` | See the active launcher, versions, Remote Control connection and startup state. |
| `xp update plan` | Ask npm for the latest stable target and preview the next step. No install or restart. |
| `xp update` or `xp update X.Y.Z` | Prepare a release and confirm the switch from a separate terminal. |
| `xp update restart` | Restart a recognized running server after confirmation. |
| `xp update boot` | Inspect the user service and linger. No changes to startup settings. |
| `xp update status [ID] [--watch]` | Read a receipt or follow one request after reconnecting. |
| `xp update confirm [ID]` | Return to the prompt for a pending managed request. |

**Change from 0.2.0** — use `xp update check` in monitoring scripts. Bare `xp update` now starts a guided update. Use `--json` for check, plan, boot or one status.

### Scope and recovery

* Linux x86_64, standard HOME and CODEX_HOME, GNU coreutils and /usr/bin/npm. Only the current user's recognized npm launcher in ~/.local/bin is managed. A system CLI in /usr/bin with a personal profile can be used to create a newer personal copy with consent. Other layouts are inspection only. Codexp never upgrades the system package or changes boot or Remote Control settings.
* A managed update requires a running, aligned PID-based daemon, its native auto-updater disabled and a working systemd user manager. A transient service prepares the package even when the terminal disconnects. Finish work and answer `no` to the open-chats question within ten minutes of preparation. A direct local server instead uses a foreground flow and separate restart confirmation. Save work before disconnecting clients.
* The manager checks stable versions, registry metadata, npm lock integrity, executable versions and process identity. It rejects downgrades. Review `xp update check` after reconnecting. Remote Control is a connection state. Boot detection covers systemd user units with codex in their name that start the personal daemon. Unknown means unverified.
* The command output shows the directory containing the maintenance receipt. **Keep the active stage directory**. A failed switch may leave components at different versions. Check the receipt and commands.log before retrying. There is no automatic rollback.

## Languages and contributions

English is the default and fallback. Try `codexp --lang it` or `CODEXP_LANG=en codexp`. Add a recipe, translate a few strings or report a terminal issue. Start with [CONTRIBUTING.md](CONTRIBUTING.md) and [TRANSLATING.md](TRANSLATING.md). See [changes](CHANGELOG.md) and [security reporting](SECURITY.md).
