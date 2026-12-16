#!/bin/sh
# Builds the website into site/dist: the static pages, origami compiled to
# WebAssembly, and the code views the page shows without scripting (filled
# from that WebAssembly by site/fill.mjs, so they always match the
# formatter). Serve it with any static server, e.g.
#   sh site/build.sh && python3 -m http.server -d site/dist 8000
# The link preview image (docs/assets/social-preview.png) is rendered from
# site/og/og.html with a headless browser at 1280x640.
set -eu
cd "$(dirname "$0")/.."
rustup target add wasm32-unknown-unknown >/dev/null 2>&1 || true
# Two modules from one crate: origami.wasm formats (the hero and the
# playground in Format mode); origami-fix.wasm adds `origami fix` and is
# loaded by the playground only when a visitor switches to Fix.
cargo build --release -p origami_wasm --no-default-features --target wasm32-unknown-unknown
rm -rf site/dist
mkdir -p site/dist/assets site/dist/samples site/dist/fonts
cp site/index.html site/abap-cleaner.html site/style.css site/compare.css site/head.js site/dist/
cp site/app.js site/compare.js site/format.js site/hero.js site/render.js site/samples.js site/worker.js site/dist/
cp site/samples/zcl_flight_check.clas.abap site/dist/samples/
# Host Grotesk and JetBrains Mono (SIL OFL 1.1, see THIRD_PARTY_NOTICES.md).
cp site/fonts/*.woff2 site/dist/fonts/
# The design system the pages are built with (system.css and system.js, the
# motion layer, the hero layouts, the UI fragments, the grounds, the moments
# and the icons; see THIRD_PARTY_NOTICES.md for the icons' licences).
cp -R site/assets/. site/dist/assets/
cp target/wasm32-unknown-unknown/release/origami_wasm.wasm site/dist/origami.wasm
cargo build --release -p origami_wasm --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/origami_wasm.wasm site/dist/origami-fix.wasm
# Keywords for the highlighting: the words origami's parsers know.
abap=$(grep -rohE '"[A-Z][A-Z-]*[A-Z]"' crates/origami_abap/src | tr -d '"' | sort -u | tr '\n' ' ')
cds=$(grep -rohE '"[a-z][a-z_]*[a-z]"' crates/origami_cds/src | tr -d '"' | sort -u | tr '\n' ' ')
# The pipelines above have no pipefail: a moved source directory would give
# an empty list and an unhighlighted playground, so stop here instead.
[ -n "${abap% }" ] || { echo "build.sh: no ABAP keywords found in crates/origami_abap/src" >&2; exit 1; }
[ -n "${cds% }" ] || { echo "build.sh: no CDS keywords found in crates/origami_cds/src" >&2; exit 1; }
printf 'self.KEYWORDS = { abap: "%s", cds: "%s" };\n' "$abap" "$cds" > site/dist/keywords.js
# The logo files sit next to the design system's folders in dist/assets (no
# name is shared with them).
for f in logo-dark logo-lockup-dark favicon; do
  cp "docs/assets/$f.svg" site/dist/assets/
done
cp docs/assets/social-preview.png docs/assets/apple-touch-icon.png site/dist/assets/
# The formatted code the page shows without scripting, from origami.wasm.
node site/fill.mjs site/dist
echo "site/dist: $(du -sh site/dist | cut -f1)"
