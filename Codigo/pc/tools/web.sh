#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname -- "$0")/.."
. ./env.sh
export RAYON_NUM_THREADS=1 GOMAXPROCS=2
export CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="${CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS:-} --remap-path-prefix=$HOME=/build"
bindgen=${WASM_BINDGEN:-"$BROTO_CACHE/web/bin/wasm-bindgen"}
if [[ ! -x "$bindgen" ]]; then bindgen=wasm-bindgen; fi
# Leave the target feature list intact for wasm-bindgen.
CARGO_PROFILE_RELEASE_STRIP=false cargo build --offline --locked -j1 --release --target wasm32-unknown-unknown --bin broto-bravo
stage="$CARGO_TARGET_DIR/wasm32-unknown-unknown/release"
"$bindgen" "$stage/broto-bravo.wasm" --target no-modules --no-typescript --out-dir "$stage/web" --out-name game
dest=${1:-../../Navegador}
python3 tools/licencas.py --web > "$stage/web/avisos.txt"
node tools/empacotar-web.mjs "$stage/web" "$dest"
install -m 0644 "$stage/web/avisos.txt" "$dest/dados/avisos.txt"
install -m 0644 "$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html" "$dest/dados/rust-COPYRIGHT-library.html"
