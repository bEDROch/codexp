# Contribute to Codexp

A small improvement to a recipe is a useful first contribution. English and Italian issue reports are welcome.

1. Fork the repository and create a branch for one change.
2. Explain the task you are trying to solve, the relevant CLI version and what you tested. For UI changes include terminal dimensions. Replace any account names, local paths and private content in screenshots.
3. Run the relevant checks below and open a pull request against main.

## Recipes and translations

Start with [TRANSLATING.md](TRANSLATING.md). For a new recipe choose a short, stable ID and describe one concrete task. Include the expected effect, a runnable example with placeholders, and a constraint worth knowing. Never include credentials or real user data. Keep sample commands independent of production systems. Contributions are distributed under the repository MIT license.

## Development

Linux, Rust 1.91+, rustfmt, Clippy, Python 3, a C compiler, Bash and tmux. No Codex login is needed for the tests.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
python3 tests/catalogs.py
cargo build --locked
python3 tests/terminal.py target/debug/codexp en
python3 tests/terminal.py target/debug/codexp it
```

The maintenance fixtures use a temporary HOME, fake npm responses, a compiled test server, real local sockets and a PTY. The terminal smoke test uses a private tmux socket and fake commands on PATH. System package and user service checks may read the local environment. Keep real update or login operations out of automation. For Arch packaging install makepkg and texinfo, run `cargo fetch --locked` and then `bash packaging/build.sh`. It builds an unsigned local package.
