#!/usr/bin/env bash
# Builds MIDI Evil's browser bundle into target/web/dist/: the web entry compiled with the
# wasm-release profile, bound by the wasm-bindgen CLI, beside crates/evil-web/index.html; then
# prints the wasm's size, raw and gzipped, and fails when it is over the budget below.
#
# The CLI is this repository's own, at the version Cargo.lock resolves, provisioned by
# scripts/lib/wasm-bindgen-tools.sh, which says why; the wasm-bindgen on PATH is never called.
#
# The bundle is made in a directory of its own and replaces target/web/dist/ only once the build,
# the binding, the copy of the page and the size budget have all passed, so a failed run leaves
# the last good bundle as it was.
#
# It deliberately does not serve the bundle, open a browser, or copy the bundle anywhere else —
# in particular not into the site: the smoke test serves its own copy, and the site receives a
# bundle in a later, separate step.
#
# With --gate it builds the browser gate's own bundle instead, into target/web/dist-gate/: the
# entry with its `gate` feature, which compiles the gate's tracked projects in and reads the
# page's ?fixture= and ?shows=. A visitor never gets that bundle, so it is compiled in a cargo
# target directory of its own, target/gate/, and a gate build can never leave its wasm where the
# visitor's build picks one up. Both builds take the same lock and the same swap.
#
#   scripts/build_wasm.sh
#   scripts/build_wasm.sh --gate
#
# Needs the target installed (rustup target add wasm32-unknown-unknown), and the network the first
# time, when the CLI is installed.
set -euo pipefail

# The ceiling for the visitor's raw wasm, in mebibytes: the first good build's size rounded up to
# the next mebibyte, plus one; that build was 5.94 MiB. A batch that needs more raises this number
# and says why; it is never only a warning. The gate's bundle is measured and not held to it.
SIZE_BUDGET_MEBIBYTES=7

repository=$(cd "$(dirname "$0")/.." && pwd)
# shellcheck source=lib/wasm-bindgen-tools.sh
source "$repository/scripts/lib/wasm-bindgen-tools.sh"
web_directory=$repository/target/web
page=$repository/crates/evil-web/index.html
case "${1:-}" in
    "")
        bundle="the visitor's"
        target_directory=$repository/target
        features=()
        dist=$web_directory/dist
        ;;
    --gate)
        bundle="the gate's"
        target_directory=$repository/target/gate
        features=(--features gate)
        dist=$web_directory/dist-gate
        ;;
    *)
        echo "usage: scripts/build_wasm.sh [--gate]" >&2
        exit 2
        ;;
esac

if ! wasm_bindgen_tools_ensure "$repository"; then
    echo "ERROR: nothing was built and $dist is as it was." >&2
    exit 1
fi

# Both bundles carry the identity of the tree they were built from, which the browser gate
# compares with the other bundle's and with the tree's own.
MIDI_EVIL_BUILD_IDENTITY=$("$repository/scripts/build_identity.sh")
export MIDI_EVIL_BUILD_IDENTITY
echo "==> build identity: $MIDI_EVIL_BUILD_IDENTITY"

# An explicit target directory, so a CARGO_TARGET_DIR in the environment cannot send the wasm
# somewhere this script does not look.
echo "==> $bundle bundle: cargo build -p evil-web ${features[*]} --profile wasm-release --target wasm32-unknown-unknown"
cargo build --locked -p evil-web "${features[@]}" --profile wasm-release \
    --target wasm32-unknown-unknown --manifest-path "$repository/Cargo.toml" \
    --target-dir "$target_directory"
wasm=$target_directory/wasm32-unknown-unknown/wasm-release/evil_web.wasm

mkdir -p "$web_directory"
# One build at a time from here on: two that reached the swap together could each see the other's
# half-moved bundle, and the later one would report success having published nothing. And -T on
# every move below: a bundle is never moved *into* a directory that turned up under its name.
exec 9>"$web_directory/.build.lock"
flock 9
staging=$(mktemp -d "$web_directory/.dist-staging.XXXXXX")
trap 'rm -rf -- "$staging"' EXIT
"$wasm_bindgen" --target web --no-typescript --out-dir "$staging" "$wasm"
cp -- "$page" "$staging/index.html"
chmod 755 "$staging"

bound_wasm=$staging/evil_web_bg.wasm
raw_bytes=$(stat -c %s "$bound_wasm")
gzipped_bytes=$(gzip -9 -c "$bound_wasm" | wc -c)
mebibytes() { awk -v bytes="$1" 'BEGIN { printf "%.2f MiB", bytes / 1048576 }'; }
echo "wasm size: $(mebibytes "$raw_bytes") raw ($raw_bytes bytes)," \
    "$(mebibytes "$gzipped_bytes") gzipped ($gzipped_bytes bytes)"
if [ ${#features[@]} -eq 0 ] && [ "$raw_bytes" -gt $((SIZE_BUDGET_MEBIBYTES * 1048576)) ]; then
    echo "FAIL: the wasm is over its budget of $SIZE_BUDGET_MEBIBYTES MiB; $dist is as" \
        "it was. Raise SIZE_BUDGET_MEBIBYTES at the top of this script only with a stated reason." >&2
    exit 1
fi

# The last good bundle is set aside, never deleted, until the new one is in place, and put back if
# it cannot be. A swap that failed in an earlier run left it aside with no dist/: it goes back
# first, so that only a stale copy is ever removed.
if [ -e "$dist.previous" ] && [ ! -e "$dist" ]; then
    mv -T -- "$dist.previous" "$dist"
fi
rm -rf -- "$dist.previous"
if [ -e "$dist" ]; then
    mv -T -- "$dist" "$dist.previous"
fi
if ! mv -T -- "$staging" "$dist"; then
    if [ -e "$dist.previous" ]; then
        mv -T -- "$dist.previous" "$dist"
    fi
    echo "ERROR: the new bundle could not be moved into place; $dist is as it was." >&2
    exit 1
fi
rm -rf -- "$dist.previous"
echo "bundle: $dist"
ls -l "$dist"
