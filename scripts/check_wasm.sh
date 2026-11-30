#!/usr/bin/env bash
# The browser build's compile gate: the application, its web entry and the shared crates beneath
# them must keep compiling, linting clean and linking for wasm32-unknown-unknown, without the gate
# feature and with it, so a native change cannot silently break either browser build. The shared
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

packages=(-p midi-evil -p evil-web)
shared_libraries=(-p evil-project -p evil-performance -p evil-synth -p evil-beats -p evil-imports
    -p evil-exports -p evil-render)
target=(--target wasm32-unknown-unknown)

# Each feature set in its own cargo target directory: the visitor's build in the default one, and
# the gate's, which compiles the gate's tracked projects in, in one of its own, as
# scripts/build_wasm.sh --gate keeps it.
check() {
    local name=$1
    shift
    echo "==> $name: cargo check ${packages[*]} ${target[*]} $*"
    cargo check --locked "${packages[@]}" "${target[@]}" "$@"

    echo "==> $name: cargo clippy ${packages[*]} --no-deps ${target[*]} $* -- -D warnings"
    cargo clippy --locked "${packages[@]}" --no-deps "${target[@]}" "$@" -- -D warnings

    # The entry is selected beside the shared crates so the gate's feature names a package in
    # the run; it changes nothing in them.
    echo "==> $name: cargo check and clippy ${shared_libraries[*]} --lib ${target[*]} $*"
    cargo check --locked -p evil-web "${shared_libraries[@]}" --lib "${target[@]}" "$@"
    cargo clippy --locked -p evil-web "${shared_libraries[@]}" --lib --no-deps "${target[@]}" \
        "$@" -- -D warnings

    # A type check never runs the linker; building the entry does.
    echo "==> $name: cargo build -p evil-web ${target[*]} $*"
    cargo build --locked -p evil-web "${target[@]}" "$@"
}

check "the visitor's build"
check "the gate's build" --features evil-web/gate --target-dir target/wasm-check-gate

echo "wasm gate: clean, both feature sets"
