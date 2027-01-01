#!/bin/bash
# Makes the files in dist. Needs the wasm32-unknown-unknown target of Rust, and
# uses wasm-opt (from Binaryen) if there is one.
#
# The choice of stems is in tools/{greek,latin}.lemmas.gz. To make it again from
# texts, set CORPUS as described in count.py.
set -euo pipefail
cd "$(dirname "$0")/.."
web=$PWD
root=$(dirname "$web")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

(cd "$root" && cargo build --release --bins --examples)
bin=$root/target/release
"$bin/morpheus" build --lib "$root/stemlib"
"$bin/morpheus" build -L --lib "$root/stemlib"

if [ -n "${CORPUS:-}" ]; then
  (cd "$work" && python3 "$web/tools/count.py")
  for choice in greek:Greek:105000 latin:Latin:67500; do
    IFS=: read -r language folder budget <<< "$choice"
    cut -f1 "$work/$language.train" "$work/$language.test" | sort -u | split -l 20000 - "$work/$language.part."
    ls "$work/$language.part."* | xargs -P 6 -I{} \
      sh -c '"$0" "$1" "$2" < "$3" > "$3.needs" 2> /dev/null' "$bin/examples/entries" "$root/stemlib" "$language" {}
    cat "$work/$language".part.*.needs |
      (cd "$work" && python3 "$web/tools/select_stems.py" "$language" "$root/stemlib/$folder/steminds" "$budget") |
      gzip -9n > "$web/tools/$language.lemmas.gz"
  done
fi

mkdir -p dist
for language in greek latin; do
  gunzip -c "tools/$language.lemmas.gz" > "$work/$language.lemmas"
  "$bin/examples/pack" "$root/stemlib" "$language" "$work/$language.lemmas" "dist/$language"
done

# Keep the paths of this computer out of the module.
export RUSTFLAGS="--remap-path-prefix=$root=. --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo"
(cd wasm && cargo build --release --target wasm32-unknown-unknown)
module=wasm/target/wasm32-unknown-unknown/release/morpheus_wasm.wasm
if command -v wasm-opt > /dev/null; then
  wasm-opt -Oz --all-features "$module" -o dist/morpheus.wasm
else
  echo "wasm-opt not found: dist/morpheus.wasm will be a little larger" >&2
  cp "$module" dist/morpheus.wasm
fi
wc -c dist/*
