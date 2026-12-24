#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname -- "$0")/.."
. ./env.sh
export RAYON_NUM_THREADS=1
export CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="${CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS:-} --remap-path-prefix=$HOME=/build"
bindgen=${WASM_BINDGEN:-"$BROTO_CACHE/web/bin/wasm-bindgen"}
if [[ ! -x "$bindgen" ]]; then bindgen=wasm-bindgen; fi
CARGO_PROFILE_RELEASE_STRIP=false cargo build --offline --locked -j1 --release --target wasm32-unknown-unknown --example vitrine
stage="$CARGO_TARGET_DIR/wasm32-unknown-unknown/release"
"$bindgen" "$stage/examples/vitrine.wasm" --target no-modules --no-modules-global sproutViewer \
    --no-typescript --out-dir "$stage/vitrine" --out-name vitrine
# Match the preview's file:// packaging. Reuse identical models so the site
# and demo share the browser cache, and load only the selected character.
node --input-type=module - "$stage/vitrine" "${1:-../../Site/Proposta/Elenco}" <<'JS'
import {existsSync, mkdirSync, readFileSync, writeFileSync} from 'node:fs';
import {join} from 'node:path';
const [stage, out] = process.argv.slice(2);
const {plants, fighters} = JSON.parse(readFileSync('assets/data.json', 'utf8'));
mkdirSync(out, {recursive:true});
const paths = {};
for (const [team, items] of [['plant', plants], ['zombie', fighters]]) {
    for (const {id} of items) {
        const file = team+'-'+id;
        const raw = readFileSync('cast/assets/'+file+'.bin.gz');
        const script = 'sproutData("'+raw.toString('base64')+'");\n';
        const demo = '../Navegador/dados/cast-'+file+'-bin-gz.js';
        if (existsSync('../../Site/'+demo) && readFileSync('../../Site/'+demo, 'utf8') === script) {
            paths[id] = demo;
        } else {
            paths[id] = 'Proposta/Elenco/'+file+'.js';
            writeFileSync(join(out,file+'.js'),script);
        }
    }
}
writeFileSync(join(out,'modelos.js'), 'const actorFiles = '+JSON.stringify(paths,null,2)+';\n');
const glue = readFileSync(join(stage,'vitrine.js'),'utf8');
const wasm = readFileSync(join(stage,'vitrine_bg.wasm')).toString('base64');
writeFileSync(join(out,'motor.js'),glue+'\nsproutData("'+wasm+'");\n');
JS
