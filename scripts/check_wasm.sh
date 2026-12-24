#!/usr/bin/env bash
# The browser build's compile gate: the application, its web entry, its render worker, its live
# sound's worklet and the shared crates beneath them must keep compiling, linting clean and linking for
# wasm32-unknown-unknown, without the gate feature and with it, so a native change cannot silently
# break either browser build. The shared
# crates are checked and linted as libraries: on this target their forms that take a path do not
# exist, so a call that would need a file system fails here rather than at run time. The workflow
# in .github/workflows/wasm-check.yml runs exactly this script, so the local command and the CI
# gate cannot drift.
#
# It deliberately does not:
#   - pass --all-targets: the tests are native, and their dev-dependencies are not the bundle;
#     scripts/test_wasm.sh runs the shared crates' byte forms in wasm;
#   - build the shared crates' binaries (`--lib`): evil-imports' command line is the desktop's;
#   - bind, bundle, measure or run anything in a browser: that is scripts/build_wasm.sh and the
#     smoke test, and neither runs in CI.
#
# Needs the target installed: rustup target add wasm32-unknown-unknown
set -euo pipefail
cd "$(dirname "$0")/.."

packages=(-p midi-evil -p evil-web -p evil-render-worker -p evil-live-worklet)
shared_libraries=(-p evil-project -p evil-performance -p evil-synth -p evil-beats -p evil-imports
    -p evil-exports -p evil-render)
target=(--target wasm32-unknown-unknown)

# Each feature set in its own cargo target directory: the visitor's build in the default one, and
# the gate's, which compiles the gate's tracked projects in, in one of its own, as
# scripts/build_wasm.sh --gate keeps it. `features` names the entry's feature and the worker's
# beside it; the worker built alone is given its own.
check() {
    local name=$1
    echo "==> $name: cargo check ${packages[*]} ${target[*]} ${features[*]} ${directory[*]}"
    cargo check --locked "${packages[@]}" "${target[@]}" "${features[@]}" "${directory[@]}"

    echo "==> $name: cargo clippy ${packages[*]} --no-deps ${target[*]} ${features[*]} ${directory[*]} -- -D warnings"
    cargo clippy --locked "${packages[@]}" --no-deps "${target[@]}" "${features[@]}" \
        "${directory[@]}" -- -D warnings

    # The entry is selected beside the shared crates so the gate's feature names a package in
    # the run; it changes nothing in them.
    echo "==> $name: cargo check and clippy ${shared_libraries[*]} --lib ${target[*]} ${features[*]} ${directory[*]}"
    cargo check --locked -p evil-web "${shared_libraries[@]}" --lib "${target[@]}" "${features[@]}" \
        "${directory[@]}"
    cargo clippy --locked -p evil-web "${shared_libraries[@]}" --lib --no-deps "${target[@]}" \
        "${features[@]}" "${directory[@]}" -- -D warnings

    # A type check never runs the linker; building the entry and the worker does, each alone, so
    # the page's module is linked without the worker's entry, as scripts/build_wasm.sh links it.
    echo "==> $name: cargo build -p evil-web ${target[*]} ${features[*]} ${directory[*]}"
    cargo build --locked -p evil-web "${target[@]}" "${features[@]}" "${directory[@]}"
    echo "==> $name: cargo build -p evil-render-worker ${target[*]} ${worker_features[*]} ${directory[*]}"
    cargo build --locked -p evil-render-worker "${target[@]}" "${worker_features[@]}" \
        "${directory[@]}"
    # Unoptimized and so not the bundle's module, but no import can hide in it: what the bundle's
    # drops, this one still names.
    echo "==> $name: cargo build -p evil-live-worklet ${target[*]} ${directory[*]}"
    cargo build --locked -p evil-live-worklet "${target[@]}" "${directory[@]}"
    local imported
    imported=$(python3 -I scripts/lib/wasm-imports.py \
        "${directory[1]:-target}/wasm32-unknown-unknown/debug/evil_live_worklet.wasm")
    if [ -n "$imported" ]; then
        echo "FAIL: the live sound's module must import nothing, and imports $imported." >&2
        exit 1
    fi
}

features=()
worker_features=()
directory=()
check "the visitor's build"
features=(--features evil-web/gate)
worker_features=(--features evil-render-worker/gate)
directory=(--target-dir target/wasm-check-gate)
check "the gate's build"

echo "wasm gate: clean, both feature sets"
