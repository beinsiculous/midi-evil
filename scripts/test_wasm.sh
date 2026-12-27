#!/usr/bin/env bash
# Runs the shared crates in wasm, not only compiles them for it: the crate in wasm-tests/, which
# is not a member of the workspace and which only this script builds, run under Node by
# wasm-bindgen-test-runner, with no browser and no page — the shared crates' byte forms, and the
# render worker's entry called as its script calls it. Then the probe: the shared crates' forms
# that take a path must exist on the desktop and must not exist on wasm32.
#
# In order, and failing at the first that fails:
#   1. the runner: this repository's own, at the version Cargo.lock resolves;
#   2. the locks: every package wasm-tests/Cargo.lock shares with Cargo.lock is at a version the
#      root lock holds, so the one runner serves both and the bytes under test are made by the code
#      the application ships;
#   3. the format and lints of wasm-tests, its tests for wasm32, its probe for the desktop, and
#      midi-evil with its gate feature;
#   4. the tests, in wasm. The render's hash is asserted only under the compiler that recorded it;
#      under another, the test says both hashes in a line this script repeats at its end. Then
#      the worker's gate build, which compiles in its one test of a panic and nothing else, and
#      midi-evil's native gate fixture tests;
#   5. the probe, built for the desktop, where it must compile, and for wasm32, where every form
#      listed below must be reported as not found on its own line of the probe.
#
# Needs the target installed (rustup target add wasm32-unknown-unknown), Node on PATH, and the
# network the first time, when the runner is installed.
set -euo pipefail

repository=$(cd "$(dirname "$0")/.." && pwd)
cd "$repository"
# shellcheck source=lib/wasm-bindgen-tools.sh
source "$repository/scripts/lib/wasm-bindgen-tools.sh"

manifest=(--manifest-path wasm-tests/Cargo.toml)
target_directory=(--target-dir target/wasm-tests)
wasm=(--target wasm32-unknown-unknown)
probe=wasm-tests/src/bin/native_only_probe.rs

# Every form this batch's crates keep to the desktop, exactly as the probe names it.
native_only_forms=(
    evil_synth::read_wav
    evil_synth::read_mono_wav
    evil_synth::read_aiff
    evil_synth::read_mono_aiff
    evil_synth::read_audio
    evil_synth::RenderedSound::write_wav
    evil_synth::RenderedSound::write_wav_with_cancellation
    evil_synth::StereoSound::write_wav
    evil_synth::StereoSound::write_wav_with_cancellation
    evil_synth::SampleOscillator::read
    evil_synth::SampleOscillator::read_wav
    evil_synth::SampleOscillator::read_aiff
    evil_beats::DrumKit::read
    evil_beats::DrumPad::read
    evil_beats::DrumPad::read_wav
    evil_beats::DrumPad::read_aiff
    evil_project::Project::load
    evil_project::Project::save
    evil_project::atomic_write
    evil_imports::import_midi_file
    evil_imports::append_midi_file
    evil_imports::read_wav
    evil_imports::analyze_file
    evil_imports::create_draft
    evil_render::load_patch_file
    "<Path as evil_render::InstrumentSources>::read"
    "<PathBuf as evil_render::InstrumentSources>::read"
    evil_exports::export_native_project_to_path
)

echo "==> the runner"
wasm_bindgen_tools_ensure "$repository"
export CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=$wasm_bindgen_test_runner
echo "runner: $("$wasm_bindgen_test_runner" --version) under Node $(node --version)"

echo "==> the locks"
python3 -I - Cargo.lock wasm-tests/Cargo.lock << 'PY'
import sys
import tomllib


def versions(path):
    with open(path, "rb") as lock:
        packages = tomllib.load(lock)["package"]
    found = {}
    for package in packages:
        found.setdefault(package["name"], set()).add(package["version"])
    return found


root, tests = versions(sys.argv[1]), versions(sys.argv[2])
disagreements = [
    f"{name}: the root lock has {sorted(root[name])}, wasm-tests has {sorted(tests[name])}"
    for name in sorted(root.keys() & tests.keys())
    if not tests[name] <= root[name]
]
if disagreements:
    print("FAIL: the two locks disagree:\n  " + "\n  ".join(disagreements), file=sys.stderr)
    sys.exit(1)
print(f"{len(root.keys() & tests.keys())} shared packages, each at a version the root lock holds")
PY

echo "==> format and lints"
cargo fmt "${manifest[@]}" -- --check
cargo clippy --locked "${manifest[@]}" "${target_directory[@]}" "${wasm[@]}" --lib --tests \
    -- -D warnings
cargo clippy --locked "${manifest[@]}" "${target_directory[@]}" "${wasm[@]}" --features gate \
    --lib --tests -- -D warnings
cargo clippy --locked "${manifest[@]}" "${target_directory[@]}" --bin native-only-probe \
    -- -D warnings
cargo clippy --locked -p midi-evil --features gate --lib --tests -- -D warnings

echo "==> the tests, in wasm under Node"
test_output=$(mktemp)
trap 'rm -f -- "$test_output"' EXIT
cargo test --locked "${manifest[@]}" "${target_directory[@]}" "${wasm[@]}" --lib \
    -- --nocapture 2>&1 | tee "$test_output"
cargo test --locked "${manifest[@]}" "${target_directory[@]}" "${wasm[@]}" --features gate --lib

echo "==> the workstation's own gate tests"
cargo test --locked -p midi-evil --features gate --lib app::fixture_tests

echo "==> the probe"
declared=$(grep -c '^ *let _: ' "$probe")
if [ "$declared" -ne ${#native_only_forms[@]} ]; then
    echo "FAIL: $probe names $declared forms; this script lists ${#native_only_forms[@]}." >&2
    exit 1
fi
lines=()
for form in "${native_only_forms[@]}"; do
    line=$(grep -nF "= $form;" "$probe" | cut -d: -f1)
    if [ "$(printf '%s\n' "$line" | grep -c .)" -ne 1 ]; then
        echo "FAIL: $probe does not name $form exactly once." >&2
        exit 1
    fi
    lines+=("$line")
done

cargo build --locked "${manifest[@]}" "${target_directory[@]}" --bin native-only-probe
echo "every listed form exists on the desktop"

probe_output=$(mktemp)
trap 'rm -f -- "$test_output" "$probe_output"' EXIT
# Read below line by line, so without the colour a workflow may ask cargo for.
if cargo build --color never --locked "${manifest[@]}" "${target_directory[@]}" "${wasm[@]}" \
    --bin native-only-probe > "$probe_output" 2>&1; then
    echo "FAIL: the probe compiled for wasm32; every form it names is still there." >&2
    exit 1
fi
# Each error is reported as a line `error[CODE]: message` and, a line or two on, its place: the
# probe's file name, however cargo prints the path before it, then its line and column. A form is
# not found when an error of a not-found kind is at its line.
reported=$(awk '
    /^error\[E[0-9]+\]/ { code = substr($1, 7, 5); next }
    /--> / && code != "" && match($0, /native_only_probe\.rs:[0-9]+:/) {
        place = substr($0, RSTART, RLENGTH - 1); sub(/.*:/, "", place)
        print place, code; code = ""
    }' "$probe_output")
for index in "${!native_only_forms[@]}"; do
    form=${native_only_forms[$index]}
    line=${lines[$index]}
    # E0425: no such function; E0599: no such associated function; E0277: no such trait impl.
    if ! printf '%s\n' "$reported" | grep -qE "^$line (E0425|E0599|E0277)$"; then
        echo "FAIL: $form is still there on wasm32 (no not-found error at $probe:$line)." >&2
        cat "$probe_output" >&2
        exit 1
    fi
done
echo "every listed form (${#native_only_forms[@]}) is reported as not found on wasm32"

unchecked=$(grep -F "render hash not checked" "$test_output" || true)
if [ -n "$unchecked" ]; then
    echo "NOTE: $unchecked"
fi
echo "wasm tests: passed"
