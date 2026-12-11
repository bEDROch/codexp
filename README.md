# Codexp · Codex Experience

[Italiano](README.it.md) · [Contributing](CONTRIBUTING.md) · [Translation guide](TRANSLATING.md) · [MIT](LICENSE)

Find a Codex CLI command by what you want to do. Browse 34 recipes, inspect local tools and run diagnostics from a Linux terminal, including over SSH.

**0.2.0 — Open Source Foundation** is an early preview. This independent community project is not affiliated with or endorsed by OpenAI.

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
| Update | Tab 5 | Inspect native update help. Optional integration details below. |
| Commands | Tab 6 | Read help from your installed CLI. |

Doctor and plugin discovery can contact configured services. The skills view looks for SKILL.md under user and project skill directories, up to four levels deep. Use /skills and /mcp inside Codex to confirm session availability. Native command output keeps its original language.

### Optional maintenance helper

If you already use a trusted `codex-update` executable on PATH, Codexp offers its check, status, restart, confirm and update operations. This separate helper is not distributed here. Without it, the Update tab offers `codex update --help`. The shell command `codexp update` only requests a check.

For maintenance, use a separate terminal and finish active work first. A restart can disconnect clients. The TUI asks before handing the terminal to the helper, which retains its own prompts. Codexp does not install system packages.

## Languages and contributions

English is the default and fallback. Try `codexp --lang it` or `CODEXP_LANG=en codexp`. Add a recipe, translate a few strings or report a terminal issue. Start with [CONTRIBUTING.md](CONTRIBUTING.md) and [TRANSLATING.md](TRANSLATING.md). See [changes](CHANGELOG.md) and [security reporting](SECURITY.md).
