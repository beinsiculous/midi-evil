#!/usr/bin/env bash
# Prints how many factory synth sounds the library offers: the entries of evil-synth's
# PRESET_NAMES, read from the list itself, so the gates that say "N of M synth sounds" follow it as
# sounds are added and never carry the count written out by hand.
#
#   coordination/web/probes/synth-sound-count.sh
set -euo pipefail

repository=$(cd "$(dirname "$0")/../../.." && pwd)
presets=$repository/crates/evil-synth/src/presets.rs
count=$(awk '
    /^pub const PRESET_NAMES: &\[&str\] = &\[$/ { inside = 1; next }
    inside && /^\];$/ { closed = 1; exit }
    inside { count += gsub(/"[^"]*"/, "") }
    END { if (closed) print count }
' "$presets")
if [ -z "$count" ] || [ "$count" -eq 0 ]; then
    echo "synth-sound-count: no PRESET_NAMES list found in $presets" >&2
    exit 1
fi
echo "$count"
