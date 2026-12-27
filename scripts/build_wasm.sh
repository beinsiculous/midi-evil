#!/usr/bin/env bash
# Builds MIDI Evil's browser bundle into target/web/dist/: the web entry compiled with the
# wasm-release profile, bound by the wasm-bindgen CLI, beside crates/evil-web/index.html; and its
# render worker — the render crates alone, crates/evil-render-worker, bound the same way — beside
# crates/evil-web/worker.js; and its live sound — the synth and the drum machine alone, crates/evil-live-worklet, whose
# module has plain exports, needs no glue and is copied as it was linked — beside
# crates/evil-web/live-worklet.js. Both scripts are stamped with the build's identity. Then it
# prints each wasm's size, raw and gzipped, and fails when one is over its budget below.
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
# page's ?fixture= and ?shows=, and the worker with its own, which adds the requests only the gate
# makes; the live sound's module has nothing of the gate's and is the same in both. A visitor never gets that bundle, so it is compiled in a cargo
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
# It was 7 until the pinned compiler: the tree the Mixer view was added to measured 7.19 with that
# compiler, and the view added 0.03.
SIZE_BUDGET_MEBIBYTES=8
# The same for the visitor's render worker, in kibibytes: a mebibyte and a half, half a mebibyte
# over the first measured worker of the render crates alone, which was 0.99 MiB. It was 1536 until
# the factory drum kits went from two to twelve: the worker synthesizes them, and grew by 94 KiB
# to 1582.
WORKER_BUDGET_KIBIBYTES=1792
# The most memory a render worker may grow to, in mebibytes. Without a maximum a worker grows to
# four gibibytes, and a browser that cannot give that much ends the page rather than refuse the
# allocation; at this maximum, filled a mebibyte at a time with every page written beside the
# application at its largest and a download at its limit kept, the page lives in both browsers,
# and an allocation past it fails inside the worker, which the page hears as its stopping.
WORKER_MAXIMUM_MEBIBYTES=2048
# The visitor's live sound, in kibibytes: a quarter of a mebibyte over the first measured module,
# which was 0.45 MiB.
LIVE_BUDGET_KIBIBYTES=768
# The most memory the live sound may take, in mebibytes: enough for a sound whose samples are at
# the application's limit to be taken up beside another that sounds.
LIVE_MAXIMUM_MEBIBYTES=256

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
        worker_features=()
        dist=$web_directory/dist
        ;;
    --gate)
        bundle="the gate's"
        target_directory=$repository/target/gate
        features=(--features gate)
        worker_features=(--features gate)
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
# The worker's maximum is given to its link alone, through `cargo rustc`, so the application's
# module and the crates beneath both are built as they always are.
worker_maximum=(-C "link-arg=--max-memory=$((WORKER_MAXIMUM_MEBIBYTES * 1048576))")
echo "==> $bundle worker: cargo rustc -p evil-render-worker --lib ${worker_features[*]} --profile wasm-release --target wasm32-unknown-unknown -- ${worker_maximum[*]}"
cargo rustc --locked -p evil-render-worker --lib "${worker_features[@]}" --profile wasm-release \
    --target wasm32-unknown-unknown --manifest-path "$repository/Cargo.toml" \
    --target-dir "$target_directory" -- "${worker_maximum[@]}"
worker_wasm=$target_directory/wasm32-unknown-unknown/wasm-release/evil_render_worker.wasm
worker_script=$repository/crates/evil-web/worker.js
live_maximum=(-C "link-arg=--max-memory=$((LIVE_MAXIMUM_MEBIBYTES * 1048576))")
echo "==> $bundle live sound: cargo rustc -p evil-live-worklet --lib --profile wasm-release --target wasm32-unknown-unknown -- ${live_maximum[*]}"
cargo rustc --locked -p evil-live-worklet --lib --profile wasm-release \
    --target wasm32-unknown-unknown --manifest-path "$repository/Cargo.toml" \
    --target-dir "$target_directory" -- "${live_maximum[@]}"
live_wasm=$target_directory/wasm32-unknown-unknown/wasm-release/evil_live_worklet.wasm
# The worklet instantiates it with nothing: an import would end every start in every browser.
imported=$(python3 -I "$repository/scripts/lib/wasm-imports.py" "$live_wasm")
if [ -n "$imported" ]; then
    echo "ERROR: the live sound's module must import nothing, and imports $imported; $dist is as it was." >&2
    exit 1
fi
live_script=$repository/crates/evil-web/live-worklet.js
unstamped=midi-evil-build-unstamped
for script in "$worker_script" "$live_script"; do
    if [ "$(grep -c -F -- "$unstamped" "$script")" -ne 1 ]; then
        echo "ERROR: $script must name $unstamped exactly once, for its stamp; $dist is as it was." >&2
        exit 1
    fi
done

mkdir -p "$web_directory"
# One build at a time from here on: two that reached the swap together could each see the other's
# half-moved bundle, and the later one would report success having published nothing. And -T on
# every move below: a bundle is never moved *into* a directory that turned up under its name.
exec 9>"$web_directory/.build.lock"
flock 9
staging=$(mktemp -d "$web_directory/.dist-staging.XXXXXX")
trap 'rm -rf -- "$staging"' EXIT
"$wasm_bindgen" --target web --no-typescript --out-dir "$staging" "$wasm"
"$wasm_bindgen" --target web --no-typescript --out-dir "$staging" "$worker_wasm"
cp -- "$page" "$staging/index.html"
for script in "$worker_script" "$live_script"; do
    sed "s/$unstamped/$MIDI_EVIL_BUILD_IDENTITY/" "$script" > "$staging/$(basename -- "$script")"
done
# Not with the mode cargo links with: every other file of the bundle can only be read.
install -m 644 -- "$live_wasm" "$staging/evil_live_worklet.wasm"
chmod 755 "$staging"

mebibytes() { awk -v bytes="$1" 'BEGIN { printf "%.2f MiB", bytes / 1048576 }'; }
# Prints an artifact's sizes, and fails when the visitor's is over `budget` bytes.
measure() {
    local name=$1 bound=$2 budget=$3 what=$4
    local raw gzipped
    raw=$(stat -c %s "$bound")
    gzipped=$(gzip -9 -c "$bound" | wc -c)
    echo "$name size: $(mebibytes "$raw") raw ($raw bytes)," \
        "$(mebibytes "$gzipped") gzipped ($gzipped bytes)"
    if [ ${#features[@]} -eq 0 ] && [ "$raw" -gt "$budget" ]; then
        echo "FAIL: the $name is over its budget of $what; $dist is as it was. Raise its budget" \
            "at the top of this script only with a stated reason." >&2
        exit 1
    fi
}
measure wasm "$staging/evil_web_bg.wasm" $((SIZE_BUDGET_MEBIBYTES * 1048576)) \
    "$SIZE_BUDGET_MEBIBYTES MiB"
measure "worker's wasm" "$staging/evil_render_worker_bg.wasm" \
    $((WORKER_BUDGET_KIBIBYTES * 1024)) "$WORKER_BUDGET_KIBIBYTES KiB"
measure "live sound's wasm" "$staging/evil_live_worklet.wasm" \
    $((LIVE_BUDGET_KIBIBYTES * 1024)) "$LIVE_BUDGET_KIBIBYTES KiB"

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
