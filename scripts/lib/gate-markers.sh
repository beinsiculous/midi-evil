# Reads the two strings only the browser gate's bundle compiles in, from their one home each, so
# a script can tell the gate's bundle from a visitor's without writing either out again; sourced
# by scripts/sync_web_bundle.sh and coordination/web/probes/web-app-gate.sh.
#
# `gate_markers_read REPOSITORY` sets `gate_marker`, the application's, from
# crates/evil-web/src/gate.rs, and `worker_gate_marker`, the render worker's, from
# crates/evil-render-worker/src/entry.rs, and returns non-zero, having said which, when either
# cannot be found.

gate_markers_read() {
    local repository=$1
    gate_marker=$(sed -n 's/^const MARKER: &str = "\(.*\)";$/\1/p' \
        "$repository/crates/evil-web/src/gate.rs")
    worker_gate_marker=$(sed -n 's/^const GATE_MARKER: &str = "\(.*\)";$/\1/p' \
        "$repository/crates/evil-render-worker/src/entry.rs")
    if [ -z "$gate_marker" ]; then
        echo "no marker found in crates/evil-web/src/gate.rs" >&2
        return 1
    fi
    if [ -z "$worker_gate_marker" ]; then
        echo "no gate marker found in crates/evil-render-worker/src/entry.rs" >&2
        return 1
    fi
}
