#!/usr/bin/env bash
# Syncs MIDI Evil's browser bundle, as scripts/build_wasm.sh left it in target/web/dist/, into a
# checkout of the site as the candidate public/midi-evil/<vN>/: the seven files the page loads —
# the glue, the wasm, the worker's script, glue and wasm, and the live sound's script and wasm —
# and the shell, cut from the bundle's own index.html, which the site places on its page instead
# of that file:
#
#   shell.html  everything between the page's two shell markers: the notes' button and the
#               notes, the sentinels, the canvas, the current element, the live region, Leave the
#               editor and the shell's own script;
#   shell.json  the bundle's version and build identity, and what the site needs outside the cut:
#               the heading's id, tabindex and text, the ids of the canvas, the current element and
#               the live region, of the notes' button, Leave the editor and the two sentinels
#               around the canvas, the canvas's start attribute and the sentence the current
#               element holds while the editor loads.
#
#   scripts/sync_web_bundle.sh v1 ../insiculous_web
#   scripts/sync_web_bundle.sh v1 ../insiculous_web --replace
#
# It builds nothing, and refuses, leaving the site as it was:
#   - a version that is not v and a number without leading zeros, as the site's versions are;
#   - a directory that is not a checkout of the site, and a bundle with a file missing or one it
#     does not know;
#   - a bundle whose files do not all carry one build identity, or whose identity is not the
#     tree's (scripts/build_identity.sh, whose inputs include the page), or that holds either of
#     the gate's markers: only the visitor's bundle of this tree is ever synced;
#   - a version the site's shared reservation branch holds: once reserved its bytes are fixed,
#     and a fix is the next version; and a branch whose bundle-versions.json is missing or does not
#     parse, since then what it reserves is not known;
#   - without --replace, a version the checkout already holds.
#
# The bundle is copied out under scripts/build_wasm.sh's own lock, so it is never read half
# built, into a staging directory beside the destination, checked there and renamed into place, so
# an interrupted sync leaves nothing in place a retry trips on; the next run removes a staging
# directory a killed one left. With --replace the old candidate is moved aside, the new one renamed
# in, the candidate's line taken out of the site's bundle-versions.json — its bytes are new and the
# record is made again — and only then the old removed, all under a lock of the destination's
# directory. The record is written beside itself and renamed over, so it is never half written. A
# run that finds a candidate set aside with none in place puts it back before anything else; one
# that finds it set aside beside its replacement finishes the replacement: the record, then the old
# candidate removed.
# It ends by printing the commands that stage and record the candidate in the site.
#
# MIDI_EVIL_WEB_BUNDLE names another bundle directory than target/web/dist/, which its tests use.
set -euo pipefail

repository=$(cd "$(dirname "$0")/.." && pwd)
# shellcheck source=lib/gate-markers.sh
source "$repository/scripts/lib/gate-markers.sh"
bundle=${MIDI_EVIL_WEB_BUNDLE:-$repository/target/web/dist}
# What scripts/build_wasm.sh leaves, the page first; every other file is synced as it is.
bundle_files=(index.html evil_web.js evil_web_bg.wasm worker.js evil_render_worker.js
    evil_render_worker_bg.wasm live-worklet.js evil_live_worklet.wasm)

usage() {
    echo "usage: scripts/sync_web_bundle.sh <vN> <site checkout> [--replace]" >&2
    exit 2
}

refuse() {
    echo "sync_web_bundle: refused: $1; the site is as it was." >&2
    exit 1
}

if [ $# -lt 2 ] || [ $# -gt 3 ]; then
    usage
fi
version=$1
site=$2
replace=no
if [ $# -eq 3 ]; then
    [ "$3" = --replace ] || usage
    replace=yes
fi
if ! [[ $version =~ ^v[1-9][0-9]*$ ]]; then
    refuse "'$version' is not a version: v and a number without leading zeros"
fi
if [ ! -f "$site/bundle-versions.json" ] || [ ! -d "$site/public" ] ||
    ! git -C "$site" rev-parse --git-dir > /dev/null 2>&1; then
    refuse "'$site' is not a checkout of the site: a repository with bundle-versions.json and public/"
fi
site=$(cd "$site" && pwd)
parent=$site/public/midi-evil
destination=$parent/$version
aside=$parent/.$version.aside
record=$site/bundle-versions.json
record_beside=$site/.bundle-versions.json.sync
staging=
scratch=
trap 'rm -rf -- ${staging:+"$staging"} ${scratch:+"$scratch"}' EXIT

# Takes the candidate's line out of the site's record, if it is there: written beside the record,
# flushed, and renamed over it.
forget_the_record() {
    python3 -I - "$record" "$record_beside" "midi-evil/$version" << 'PYTHON'
import json
import os
import sys

path, beside, key = sys.argv[1], sys.argv[2], sys.argv[3]
with open(path, encoding="utf-8") as manifest:
    versions = json.load(manifest)
if versions.pop(key, None) is not None:
    with open(beside, "w", encoding="utf-8") as written:
        written.write(json.dumps(versions, indent=2) + "\n")
        written.flush()
        os.fsync(written.fileno())
    os.replace(beside, path)
    print(f"took {key} out of bundle-versions.json: the candidate's bytes are new")
PYTHON
}

# The destination's lock, held to the end: a lock of its directory, which leaves no file of its
# own in the site's public tree.
mkdir -p -- "$parent"
exec 8< "$parent"
flock 8
rm -f -- "$record_beside"
if [ -e "$aside" ]; then
    if [ -e "$destination" ]; then
        forget_the_record
        rm -rf -- "$aside"
        echo "finished the replacement an interrupted --replace had begun"
    else
        mv -T -- "$aside" "$destination"
        echo "put back the candidate an interrupted --replace had set aside"
    fi
fi
rm -rf -- "$parent/.$version.staging."*

if [ ! -d "$bundle" ]; then
    refuse "there is no bundle at '$bundle'; run scripts/build_wasm.sh"
fi
gate_markers_read "$repository" || refuse "the gate's markers could not be read"
tree_identity=$("$repository/scripts/build_identity.sh")
if [ "$replace" = no ] && [ -e "$destination" ]; then
    refuse "the site already holds a candidate at public/midi-evil/$version; --replace replaces it"
fi

# The shared reservation branch, read the way the site reads it: a version it holds is fixed.
scratch=$(mktemp -d)
remote=$(git -C "$site" remote get-url origin) || refuse "the site's checkout has no origin to read its reservations from"
git init --bare --quiet "$scratch"
if ! git -C "$scratch" fetch --quiet --no-tags --depth=1 "$remote" refs/heads/bundle-reservations; then
    refuse "the site's reservation branch could not be read from $remote"
fi
# Read as a step of its own: only a manifest read whole that lacks the version lets the sync on.
reservations=$scratch/reservations.json
git -C "$scratch" show FETCH_HEAD:bundle-versions.json > "$reservations" 2> /dev/null ||
    refuse "the site's reservation branch holds no bundle-versions.json, so what it reserves is not known"
reserved=$(python3 -I - "$reservations" "midi-evil/$version" << 'PYTHON'
import json
import sys

try:
    with open(sys.argv[1], encoding="utf-8") as manifest:
        versions = json.load(manifest)
except ValueError:
    sys.exit(1)
if not isinstance(versions, dict):
    sys.exit(1)
print("reserved" if sys.argv[2] in versions else "free")
PYTHON
) || refuse "the site's reservation branch's bundle-versions.json does not parse as its versions, so what it reserves is not known"
case $reserved in
    free) ;;
    reserved) refuse "midi-evil/$version is reserved on the site's shared branch, and its bytes are fixed; sync the next version" ;;
    *) refuse "the site's reservations were read as '$reserved', which says neither way" ;;
esac

# The snapshot, taken under the build's lock.
staging=$(mktemp -d "$parent/.$version.staging.XXXXXX")
exec 9> "$(dirname "$bundle")/.build.lock"
flock 9
for file in "${bundle_files[@]}"; do
    [ -f "$bundle/$file" ] || refuse "the bundle at '$bundle' has no $file; run scripts/build_wasm.sh"
    cp -- "$bundle/$file" "$staging/$file"
done
# Every name, those beginning with a dot or two included, each compared whole with the bundle's.
for found in "$bundle"/* "$bundle"/.[!.]* "$bundle"/..?*; do
    [ -e "$found" ] || [ -L "$found" ] || continue
    name=$(basename -- "$found")
    known=no
    for file in "${bundle_files[@]}"; do
        if [ "$file" = "$name" ]; then
            known=yes
        fi
    done
    [ "$known" = yes ] || refuse "the bundle at '$bundle' holds $name, which is not a file of the bundle"
done
flock -u 9
exec 9>&-

stamped_identity() {
    sed -n 's/^const RELEASE = "\(midi-evil-build-[0-9a-f]*\)";$/\1/p' "$staging/$1"
}
identity=$(stamped_identity worker.js)
if [ -z "$identity" ]; then
    refuse "the bundle's worker.js carries no build identity"
fi
if [ "$(stamped_identity live-worklet.js)" != "$identity" ]; then
    refuse "the bundle's files do not all carry one build identity: live-worklet.js is not $identity"
fi
for wasm in evil_web_bg.wasm evil_render_worker_bg.wasm evil_live_worklet.wasm; do
    if ! grep -a -q -F -- "$identity" "$staging/$wasm"; then
        refuse "the bundle's files do not all carry one build identity: $wasm is not $identity"
    fi
done
if [ "$identity" != "$tree_identity" ]; then
    refuse "the bundle was built from another tree ($identity, not $tree_identity); run scripts/build_wasm.sh"
fi
# Either marker in any of them: the live sound's files have none of their own to look for.
if grep -a -q -F -e "$gate_marker" -e "$worker_gate_marker" -- "$staging"/*.wasm "$staging"/*.js; then
    refuse "the bundle is the gate's, which no visitor is given; run scripts/build_wasm.sh"
fi

# The cut and what the site needs beside it, from the page this bundle was built with.
python3 -I - "$staging" "$version" "$identity" << 'PYTHON' || refuse "the bundle's index.html does not hold one shell as the sync reads it"
import html.parser
import json
import pathlib
import sys

staging, version, identity = pathlib.Path(sys.argv[1]), sys.argv[2], sys.argv[3]
page = (staging / "index.html").read_text(encoding="utf-8")
BEGINS, ENDS = "<!-- The shell begins. -->\n", "<!-- The shell ends. -->\n"


def fail(why):
    print(f"sync_web_bundle: {why}", file=sys.stderr)
    sys.exit(1)


if page.count(BEGINS) != 1 or page.count(ENDS) != 1 or page.index(BEGINS) > page.index(ENDS):
    fail("the page must hold each shell marker once, the beginning first")
before = page[: page.index(BEGINS)]
shell = page[page.index(BEGINS) + len(BEGINS) : page.index(ENDS)]

VOID = {"area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "wbr"}


class Elements(html.parser.HTMLParser):
    """Every element of a piece of the page, with its attributes and its text."""

    def __init__(self, text):
        super().__init__(convert_charrefs=True)
        self.elements, self.open = [], []
        self.feed(text)
        self.close()

    def handle_starttag(self, tag, attributes):
        element = {"tag": tag, "attributes": dict(attributes), "text": ""}
        self.elements.append(element)
        if tag not in VOID:
            self.open.append(element)

    def handle_endtag(self, tag):
        while self.open and self.open.pop()["tag"] != tag:
            pass

    def handle_data(self, data):
        for element in self.open:
            element["text"] += data


def one(elements, what, keep):
    found = [element for element in elements if keep(element)]
    if len(found) != 1:
        fail(f"the page must hold one {what}, and holds {len(found)}")
    return found[0]


headings = Elements(before).elements
shell_elements = Elements(shell).elements
heading = one(headings, "heading before the shell", lambda element: element["tag"] == "h1")
canvas = one(shell_elements, "canvas in the shell", lambda element: element["tag"] == "canvas")
described_by = canvas["attributes"].get("aria-describedby", "")
current = one(shell_elements, "element describing the canvas",
              lambda element: element["attributes"].get("id") == described_by)
live = one(shell_elements, "live region in the shell", lambda element: "aria-live" in element["attributes"])
buttons = [element for element in shell_elements if element["tag"] == "button"]
notes = one(shell_elements, "section of notes in the shell",
            lambda element: element["tag"] == "section" and "hidden" in element["attributes"])
notes_toggle = one(buttons, "button opening the notes",
                   lambda element: element["attributes"].get("aria-controls") == notes["attributes"].get("id"))
leave = one(buttons, "button controlling nothing on the page, Leave the editor",
            lambda element: "aria-controls" not in element["attributes"])
sentinels = [element for element in shell_elements if element["tag"] == "span" and "tabindex" in element["attributes"]]
if len(sentinels) != 2:
    fail(f"the page must hold two sentinels around the canvas, and holds {len(sentinels)}")
start = [name for name, value in canvas["attributes"].items() if name.startswith("data-") and value == "loading"]
if len(start) != 1:
    fail(f"the canvas must carry one data attribute whose value is loading, and carries {len(start)}")
for element, what in ((heading, "the heading"), (canvas, "the canvas"), (live, "the live region"),
                      (notes_toggle, "the notes' button"), (leave, "Leave the editor"),
                      (sentinels[0], "the first sentinel"), (sentinels[1], "the last sentinel")):
    if not element["attributes"].get("id"):
        fail(f"{what} has no id")

(staging / "shell.html").write_text(shell, encoding="utf-8")
described = {
    "version": version,
    "buildIdentity": identity,
    "heading": {
        "id": heading["attributes"]["id"],
        "tabindex": heading["attributes"].get("tabindex", ""),
        "text": heading["text"].strip(),
    },
    "canvas": canvas["attributes"]["id"],
    "current": described_by,
    "live": live["attributes"]["id"],
    "notesToggle": notes_toggle["attributes"]["id"],
    "leave": leave["attributes"]["id"],
    "sentinels": [element["attributes"]["id"] for element in sentinels],
    "startAttribute": start[0],
    "loading": current["text"].strip(),
}
(staging / "shell.json").write_text(json.dumps(described, indent=2) + "\n", encoding="utf-8")
(staging / "index.html").unlink()
PYTHON
chmod 755 "$staging"
chmod 644 "$staging"/*

if [ "$replace" = yes ] && [ -e "$destination" ]; then
    mv -T -- "$destination" "$aside"
    mv -T -- "$staging" "$destination"
    staging=
    forget_the_record
    rm -rf -- "$aside"
else
    mv -T -- "$staging" "$destination"
    staging=
fi

echo "synced the candidate midi-evil/$version, built as $identity, into $destination:"
ls -l -- "$destination"
echo "to record it, in $site:"
echo "  git add public/midi-evil/$version && npm run bundles:record -- midi-evil/$version"
