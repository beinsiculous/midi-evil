# Provisions this repository's own wasm-bindgen command-line tools, sourced by
# scripts/build_wasm.sh and scripts/test_wasm.sh so the two use one CLI and one test runner.
#
# The tools must be the version Cargo.lock resolves for the wasm-bindgen crate, or the CLI binds
# the module wrongly without saying so and the runner cannot run what the crate made. They are
# kept under this repository's ignored target/tools/, installed there when they are absent or
# report any other version, and called only by their paths: the wasm-bindgen on PATH belongs to
# other projects with other pins, and is never called, replaced or installed over.
#
# `wasm_bindgen_tools_ensure REPOSITORY` sets `wasm_bindgen` and `wasm_bindgen_test_runner` to the
# two tools' paths, installing them when needed (the network is needed the first time), and
# returns non-zero, having said why, when they cannot be had at the lock's version.

wasm_bindgen_tools_ensure() {
    local repository=$1
    local tools_root=$repository/target/tools
    wasm_bindgen=$tools_root/bin/wasm-bindgen
    wasm_bindgen_test_runner=$tools_root/bin/wasm-bindgen-test-runner

    local lock_version
    lock_version=$(awk '/^name = "wasm-bindgen"$/ { getline; gsub(/"/, "", $3); print $3; exit }' \
        "$repository/Cargo.lock")
    if [ -z "$lock_version" ]; then
        echo "ERROR: Cargo.lock resolves no wasm-bindgen crate for the CLI to match." >&2
        return 1
    fi

    if [ "$(wasm_bindgen_tools_version)" != "$lock_version" ]; then
        echo "==> installing wasm-bindgen-cli $lock_version under $tools_root"
        # --force, or cargo refuses to replace a binary of another version that is already there.
        if ! cargo install wasm-bindgen-cli --version "$lock_version" --locked --force \
            --root "$tools_root"; then
            echo "ERROR: could not install wasm-bindgen-cli $lock_version under $tools_root." >&2
            return 1
        fi
    fi
    if [ "$(wasm_bindgen_tools_version)" != "$lock_version" ]; then
        echo "ERROR: the tools under $tools_root report '$(wasm_bindgen_tools_version)', not" \
            "$lock_version, the version Cargo.lock resolves." >&2
        return 1
    fi
}

# The version both tools report, or nothing when either is absent or they disagree.
wasm_bindgen_tools_version() {
    local cli_version="" runner_version=""
    if [ -x "$wasm_bindgen" ]; then
        cli_version=$("$wasm_bindgen" --version 2> /dev/null | awk '{ print $2 }' || true)
    fi
    if [ -x "$wasm_bindgen_test_runner" ]; then
        runner_version=$("$wasm_bindgen_test_runner" --version 2> /dev/null \
            | awk '{ print $2 }' || true)
    fi
    if [ -n "$cli_version" ] && [ "$cli_version" = "$runner_version" ]; then
        echo "$cli_version"
    fi
}
