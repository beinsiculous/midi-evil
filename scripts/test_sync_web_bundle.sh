#!/usr/bin/env bash
# Tests scripts/sync_web_bundle.sh against a site of its own: a temporary repository holding a
# bundle-versions.json and public/, whose origin is a temporary bare repository with a reservation
# branch, and a bundle made here, without a build, from the tracked page and the two scripts: its
# wasm files are a few bytes that carry, or do not carry, the identity and the markers each case
# needs. Each case runs the sync and checks what it left in the site.
#
#   scripts/test_sync_web_bundle.sh
set -euo pipefail

repository=$(cd "$(dirname "$0")/.." && pwd)
sync=$repository/scripts/sync_web_bundle.sh
# shellcheck source=lib/gate-markers.sh
source "$repository/scripts/lib/gate-markers.sh"
gate_markers_read "$repository"
identity=$("$repository/scripts/build_identity.sh")
other_identity=midi-evil-build-00000000000000000000000000000000
page=$repository/crates/evil-web/index.html

work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
failures=0

fail() {
    echo "FAILED: $1"
    failures=$((failures + 1))
}

# A bundle as scripts/build_wasm.sh leaves one, every file carrying `stamp`; the application's
# wasm carries `extra` too, and the worker's `worker_extra`.
make_bundle() {
    local directory=$1 stamp=$2 extra=${3:-} worker_extra=${4:-}
    rm -rf -- "$directory"
    mkdir -p -- "$directory"
    cp -- "$page" "$directory/index.html"
    printf 'export default async function init() {}\n' > "$directory/evil_web.js"
    printf 'export default async function init() {}\n' > "$directory/evil_render_worker.js"
    printf '\0asm%s%s\0' "$stamp" "$extra" > "$directory/evil_web_bg.wasm"
    printf '\0asm%s%s\0' "$stamp" "$worker_extra" > "$directory/evil_render_worker_bg.wasm"
    printf '\0asm%s\0' "$stamp" > "$directory/evil_live_worklet.wasm"
    local script
    for script in worker.js live-worklet.js; do
        sed "s/midi-evil-build-unstamped/$stamp/" "$repository/crates/evil-web/$script" > "$directory/$script"
    done
}

# A checkout of the site with nothing synced, whose origin's reservation branch holds `reserved`.
make_site() {
    local reserved=$1
    rm -rf -- "$work/site" "$work/origin.git" "$work/seed"
    git init --quiet --bare "$work/origin.git"
    git init --quiet "$work/seed"
    printf '{\n  "%s": "%s"\n}\n' "$reserved" "$(printf 'a%.0s' {1..64})" > "$work/seed/bundle-versions.json"
    git -C "$work/seed" add bundle-versions.json
    git -C "$work/seed" -c user.name=test -c user.email=test@example.invalid commit --quiet -m seed
    git -C "$work/seed" push --quiet "$work/origin.git" HEAD:refs/heads/bundle-reservations
    git init --quiet "$work/site"
    git -C "$work/site" remote add origin "$work/origin.git"
    mkdir -p "$work/site/public"
    printf '{\n  "games/tong/v9": "%s"\n}\n' "$(printf 'b%.0s' {1..64})" > "$work/site/bundle-versions.json"
}

# Replaces what the origin's reservation branch holds: `missing` records it without a
# bundle-versions.json, anything else is written as that file's text.
reservations_hold() {
    local text=$1
    rm -rf -- "$work/seed"
    git clone --quiet --branch bundle-reservations "$work/origin.git" "$work/seed"
    if [ "$text" = missing ]; then
        git -C "$work/seed" rm --quiet bundle-versions.json
        touch "$work/seed/README"
        git -C "$work/seed" add README
    else
        printf '%s' "$text" > "$work/seed/bundle-versions.json"
        git -C "$work/seed" add bundle-versions.json
    fi
    git -C "$work/seed" -c user.name=test -c user.email=test@example.invalid commit --quiet -m reservations
    git -C "$work/seed" push --quiet "$work/origin.git" HEAD:refs/heads/bundle-reservations
}

# Runs the sync on the bundle at $work/bundle; its status and output are left in `status` and
# `output`.
run_sync() {
    status=0
    output=$(MIDI_EVIL_WEB_BUNDLE=$work/bundle "$sync" "$@" 2>&1) || status=$?
}

expect_refused() {
    local case=$1 reason=$2
    if [ "$status" -ne 1 ] || ! grep -q -F -- "$reason" <<< "$output"; then
        fail "$case: exited $status, not refused with '$reason': $output"
    fi
}

# What the site holds under public/midi-evil/, every file with its hash.
site_state() {
    (cd "$work/site/public" && find . -path './midi-evil*' -print0 | LC_ALL=C sort -z |
        xargs -0 -r sh -c 'for path; do if [ -f "$path" ]; then sha256sum "$path"; else echo "$path"; fi; done' sh)
}

expect_unchanged() {
    local case=$1 before=$2
    [ "$(site_state)" = "$before" ] || fail "$case: the site changed: $(site_state)"
}

# The cut, made here independently of the sync: the lines strictly between the two markers.
expected_shell() {
    awk '/^<!-- The shell ends\. -->$/ { inside = 0 } inside { print } /^<!-- The shell begins\. -->$/ { inside = 1 }' "$page"
}

make_site midi-evil/v7
make_bundle "$work/bundle" "$identity"

echo "==> a version name the site would not take, and a directory that is not the site"
for name in v0 v01 1 va v1/x ../v1 "v1 "; do
    before=$(site_state)
    run_sync "$name" "$work/site"
    expect_refused "the version '$name'" "is not a version"
    expect_unchanged "the version '$name'" "$before"
done
run_sync v1 "$work"
expect_refused "a directory that is not the site" "is not a checkout of the site"
run_sync v1 "$work/site" --again
[ "$status" -eq 2 ] || fail "a third argument that is not --replace: exited $status"

echo "==> a sync"
run_sync v1 "$work/site"
[ "$status" -eq 0 ] || fail "the sync exited $status: $output"
destination=$work/site/public/midi-evil/v1
expected_files="evil_live_worklet.wasm evil_render_worker.js evil_render_worker_bg.wasm evil_web.js evil_web_bg.wasm live-worklet.js shell.html shell.json worker.js"
[ "$(cd "$destination" && ls -A | xargs)" = "$expected_files" ] ||
    fail "the candidate holds $(cd "$destination" && ls -A | xargs), not $expected_files"
for file in evil_web.js evil_web_bg.wasm worker.js evil_render_worker.js evil_render_worker_bg.wasm \
    live-worklet.js evil_live_worklet.wasm; do
    cmp -s "$work/bundle/$file" "$destination/$file" || fail "$file is not the bundle's"
done
expected_shell | cmp -s - "$destination/shell.html" || fail "shell.html is not the page's cut"
grep -q -F '<button id="midi-evil-notes-toggle"' "$destination/shell.html" || fail "the cut does not begin at the notes' button"
grep -q -F '<button id="midi-evil-leave"' "$destination/shell.html" || fail "the cut does not hold Leave the editor"
grep -q -F 'notesToggle.addEventListener' "$destination/shell.html" || fail "the cut does not hold the notes' script"
grep -q -F '<script type="module">' "$destination/shell.html" && fail "the cut holds the page's own loader"
grep -q -F '<h1' "$destination/shell.html" && fail "the cut holds the heading"
python3 -I - "$destination/shell.json" "$identity" << 'PYTHON' || fail "shell.json does not say what the site needs"
import json, sys

described = json.load(open(sys.argv[1]))
wanted = {
    "version": "v1",
    "buildIdentity": sys.argv[2],
    "heading": {"id": "midi-evil-heading", "tabindex": "-1", "text": "MIDI Evil"},
    "canvas": "midi-evil-canvas",
    "current": "midi-evil-current",
    "live": "midi-evil-live",
    "notesToggle": "midi-evil-notes-toggle",
    "leave": "midi-evil-leave",
    "sentinels": ["midi-evil-enter-first", "midi-evil-enter-last"],
    "startAttribute": "data-start",
    "loading": "Loading the editor",
}
if described != wanted:
    print(f"shell.json is {described}", file=sys.stderr)
    sys.exit(1)
PYTHON
grep -q -F "npm run bundles:record -- midi-evil/v1" <<< "$output" || fail "the sync did not print the record command"
ls -A "$work/site/public/midi-evil" | grep -q '^\.' && fail "the sync left $(ls -A "$work/site/public/midi-evil")"

echo "==> a candidate already there, without --replace"
before=$(site_state)
run_sync v1 "$work/site"
expect_refused "a second sync of v1" "already holds a candidate"
expect_unchanged "a second sync of v1" "$before"

echo "==> a bundle of mixed identities, a stale one, the gate's, a file missing or unknown"
make_bundle "$work/bundle" "$identity"
printf '\0asm%s\0' "$other_identity" > "$work/bundle/evil_render_worker_bg.wasm"
run_sync v2 "$work/site"
expect_refused "a mixed bundle" "do not all carry one build identity"
make_bundle "$work/bundle" "$identity"
printf '\0asm%s\0' "$other_identity" > "$work/bundle/evil_live_worklet.wasm"
run_sync v2 "$work/site"
expect_refused "a live sound's module of another build" "one build identity: evil_live_worklet.wasm is not"
for stamp in "$other_identity" midi-evil-build-unstamped; do
    make_bundle "$work/bundle" "$identity"
    sed "s/$identity/$stamp/" "$work/bundle/live-worklet.js" > "$work/live-worklet.js"
    mv -- "$work/live-worklet.js" "$work/bundle/live-worklet.js"
    run_sync v2 "$work/site"
    expect_refused "a live sound's script of another build, or unstamped" "one build identity: live-worklet.js is not"
done
make_bundle "$work/bundle" "$other_identity"
run_sync v2 "$work/site"
expect_refused "a stale bundle" "built from another tree"
make_bundle "$work/bundle" "$identity" "$gate_marker"
run_sync v2 "$work/site"
expect_refused "the gate's application" "is the gate's"
make_bundle "$work/bundle" "$identity" "" "$worker_gate_marker"
run_sync v2 "$work/site"
expect_refused "the gate's worker" "is the gate's"
for file in live-worklet.js evil_live_worklet.wasm; do
    for marker in "$gate_marker" "$worker_gate_marker"; do
        make_bundle "$work/bundle" "$identity"
        printf '%s' "$marker" >> "$work/bundle/$file"
        run_sync v2 "$work/site"
        expect_refused "$file with a marker of the gate's" "is the gate's"
    done
done
for file in evil_render_worker.js live-worklet.js evil_live_worklet.wasm; do
    make_bundle "$work/bundle" "$identity"
    rm "$work/bundle/$file"
    run_sync v2 "$work/site"
    expect_refused "a bundle without $file" "has no $file"
done
make_bundle "$work/bundle" "$identity"
touch "$work/bundle/stray.txt"
run_sync v2 "$work/site"
expect_refused "a bundle with a stray file" "holds stray.txt"
# A name the scan would read as a pattern matching a file of the bundle, and one beginning "..".
for stray in 'evil_web*' '..left'; do
    make_bundle "$work/bundle" "$identity"
    touch "$work/bundle/$stray"
    run_sync v2 "$work/site"
    expect_refused "a bundle with a stray file named $stray" "holds $stray"
done
make_bundle "$work/bundle" "$identity"
sed 's/<!-- The shell ends. -->//' "$page" > "$work/bundle/index.html"
run_sync v2 "$work/site"
expect_refused "a page without its shell's end" "does not hold one shell"
[ -e "$work/site/public/midi-evil/v2" ] && fail "a refused sync left a v2"
ls -A "$work/site/public/midi-evil" | grep -q '^\.' && fail "a refused sync left $(ls -A "$work/site/public/midi-evil")"

echo "==> a reserved version, with and without --replace"
make_bundle "$work/bundle" "$identity"
for flags in "" --replace; do
    before=$(site_state)
    # shellcheck disable=SC2086
    run_sync v7 "$work/site" $flags
    expect_refused "the reserved v7 ${flags:-without --replace}" "is reserved"
    expect_unchanged "the reserved v7 ${flags:-without --replace}" "$before"
done

echo "==> a reservation branch whose manifest is missing or does not parse"
for held in missing '{"midi-evil/v7": ' '["midi-evil/v7"]'; do
    case $held in
        missing) reason="holds no bundle-versions.json" ;;
        *) reason="does not parse as its versions" ;;
    esac
    reservations_hold "$held"
    for flags in "" --replace; do
        before=$(site_state)
        # shellcheck disable=SC2086
        run_sync v3 "$work/site" $flags
        expect_refused "a reservation manifest held as $held ${flags:-without --replace}" "$reason"
        expect_unchanged "a reservation manifest held as $held ${flags:-without --replace}" "$before"
    done
done
reservations_hold "$(printf '{\n  "midi-evil/v7": "%s"\n}\n' "$(printf 'a%.0s' {1..64})")"

echo "==> --replace"
touch "$destination/left-from-before.txt"
python3 -I -c 'import json, sys; path = sys.argv[1]; versions = json.load(open(path)); versions["midi-evil/v1"] = "c" * 64; open(path, "w").write(json.dumps(versions, indent=2) + "\n")' \
    "$work/site/bundle-versions.json"
run_sync v1 "$work/site" --replace
[ "$status" -eq 0 ] || fail "--replace exited $status: $output"
[ -e "$destination/left-from-before.txt" ] && fail "--replace kept a file of the old candidate"
expected_shell | cmp -s - "$destination/shell.html" || fail "--replace did not leave the page's cut"
grep -q '"midi-evil/v1"' "$work/site/bundle-versions.json" && fail "--replace left the old candidate's record"
grep -q '"games/tong/v9"' "$work/site/bundle-versions.json" || fail "--replace took another record out"
ls -A "$work/site/public/midi-evil" | grep -q '^\.' && fail "--replace left $(ls -A "$work/site/public/midi-evil")"

echo "==> interrupted after each of --replace's two moves"
# After the first move: the old candidate aside, none in place, a staging directory left. The next
# run puts the candidate back before anything else, even when it is then refused.
mv -T "$destination" "$work/site/public/midi-evil/.v1.aside"
mkdir "$work/site/public/midi-evil/.v1.staging.left"
touch "$work/site/public/midi-evil/.v1.staging.left/evil_web.js"
saved=$(cd "$work/site/public/midi-evil/.v1.aside" && sha256sum -- * | sha256sum)
make_bundle "$work/bundle" "$other_identity"
run_sync v1 "$work/site" --replace
expect_refused "a stale bundle after the first move" "built from another tree"
[ -d "$destination" ] && [ "$(cd "$destination" && sha256sum -- * | sha256sum)" = "$saved" ] ||
    fail "after the first move, the candidate was not put back"
ls -A "$work/site/public/midi-evil" | grep -q '^\.' && fail "after the first move, the run left $(ls -A "$work/site/public/midi-evil")"
# After the second move: the new candidate in place and the old still aside. The next run removes
# the old and keeps the new.
cp -r "$destination" "$work/site/public/midi-evil/.v1.aside"
touch "$work/site/public/midi-evil/.v1.aside/old.txt"
make_bundle "$work/bundle" "$identity"
run_sync v1 "$work/site" --replace
[ "$status" -eq 0 ] || fail "the run after the second move exited $status: $output"
[ -e "$work/site/public/midi-evil/.v1.aside" ] && fail "after the second move, the old candidate is still aside"
[ -e "$destination/old.txt" ] && fail "after the second move, the old candidate was put back over the new"

echo "==> interrupted while the record is rewritten"
# The new candidate in place, the old still aside, the record still naming the old candidate, and
# a half-written record beside it: the record is whole, and the next run, even one refused,
# finishes the replacement — the old candidate's line out, every other line kept, the old removed.
cp -r "$destination" "$work/site/public/midi-evil/.v1.aside"
touch "$work/site/public/midi-evil/.v1.aside/old.txt"
python3 -I -c 'import json, sys; path = sys.argv[1]; versions = json.load(open(path)); versions["midi-evil/v1"] = "d" * 64; open(path, "w").write(json.dumps(versions, indent=2) + "\n")' \
    "$work/site/bundle-versions.json"
printf '{\n  "games/tong' > "$work/site/.bundle-versions.json.sync"
make_bundle "$work/bundle" "$other_identity"
run_sync v1 "$work/site" --replace
expect_refused "a stale bundle after the record's interruption" "built from another tree"
python3 -I -c 'import json, sys; json.load(open(sys.argv[1]))' "$work/site/bundle-versions.json" ||
    fail "after the record's interruption, bundle-versions.json does not parse"
grep -q '"midi-evil/v1"' "$work/site/bundle-versions.json" && fail "after the record's interruption, the old candidate's line is still recorded"
grep -q '"games/tong/v9"' "$work/site/bundle-versions.json" || fail "after the record's interruption, another record was lost"
[ -e "$work/site/.bundle-versions.json.sync" ] && fail "after the record's interruption, the half-written record was left"
[ -e "$work/site/public/midi-evil/.v1.aside" ] && fail "after the record's interruption, the old candidate is still aside"
[ -e "$destination/old.txt" ] && fail "after the record's interruption, the old candidate was put back over the new"
# A --replace that finishes leaves no record beside the record.
make_bundle "$work/bundle" "$identity"
run_sync v1 "$work/site" --replace
[ "$status" -eq 0 ] || fail "--replace after the record's interruption exited $status: $output"
[ -e "$work/site/.bundle-versions.json.sync" ] && fail "--replace left a record beside the record"

echo
if [ "$failures" -ne 0 ]; then
    echo "sync_web_bundle tests: $failures failed"
    exit 1
fi
echo "sync_web_bundle tests: passed"
