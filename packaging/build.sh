#!/usr/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked --release --offline
mkdir -p dist
staging=$(mktemp -d "$PWD/target/pkg-XXXXXX")
install -m755 target/release/codexp dist/codexp
install -m644 LICENSE README.md README.it.md dist/
install -m755 'mac/Codex Experience.command' dist/
ln -sfn codexp dist/xp
ln -sfn codexp dist/codex-update
dist/codexp --lang en --md > dist/guide.md
dist/codexp --lang it --md > dist/guida.md
cp dist/codexp LICENSE doc/codexp.* doc/_codexp README.md "$staging/"
cp doc/it/codexp.1 "$staging/it.1"
hashes=$(cd "$staging" && sha256sum codexp LICENSE it.1 codexp.1 codexp.texi codexp.bash codexp.fish _codexp README.md | awk '{printf "%s ",$1}')
sed "s/@HASHES@/$hashes/" packaging/PKGBUILD.in > "$staging/PKGBUILD"
(cd "$staging" && makepkg --nosign)
cp "$staging"/*.pkg.tar.zst dist/
