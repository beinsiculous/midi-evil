#!/bin/bash
# Runs the native screen-reader gate's mechanical half for W-A1 (plan § W-A1a, § W-A1b and
# § W-A1c): the refusal rows first, then W0's whole sequence, the transport's step included, and
# its five edges, then R-1 to R-22, the lanes' L-1 to L-6, the Mixer's, the Keyboard's, the Pads' and the
# Synth's, then the record's nine steps, the per-surface sequences and a row for each announced
# command that needs no dialog, every sequence in a fresh application through run-probe.sh, and prints the transcript. Every
# step a row names carries an expectation, so a run that exits 0 is a run in which each key did
# what the row says. What keys cannot show from outside — which of two identical notes a Delete
# took, a lane point clicked with a pointer — the crate's unit and integration tests prove; those
# rows here show everything the keys can. Each row says which configuration it ran in: XWayland
# on a private bus. The person's half — the same keys with Orca, Wayland-native — is not this
# script's.
#
#   coordination/web/probes/native-gate.sh > native-gate-transcript.txt
#
# MIDI_EVIL_BINARY chooses the build, as for run-probe.sh. Every row opens a project from the
# tracked set in fixtures/, the one the web gate starts from too. Rows without a fixture of their
# own open the Bach invention's, the tracked MIDI file imported, which starts on its first track:
# its first note is C 5 at bar 1 beat 1.5, a sixteenth long, then B 4 at beat 1.75, in 4/4 at 64
# beats per minute. W0's main sequence imports the MIDI file itself, so the import stays covered.
set -u

probes=$(cd "$(dirname "$0")" && pwd)
# The library's count of factory synth sounds, read from its list, never written here.
synth_sounds=$("$probes/synth-sound-count.sh") || exit 1
bach=$(cd "$probes/../../.." && pwd)/examples/public-domain/bach-invention-02/bach-invention-02.mid
failed=0
# A row opens the Bach project unless run_with names a fixture for that row alone, whatever
# MIDI_EVIL_FILE the caller's environment holds.
row_fixture=
# Some rows save into their fixture, so the tracked set is never opened in place: each run copies
# it into a private directory, removed on exit.
fixtures=$(mktemp -d /tmp/midi-evil-gate.XXXXXX) || exit 1
trap 'rm -rf -- "$fixtures"' EXIT
cp -- "$probes"/fixtures/*.evil "$fixtures"/ || exit 1
stand_in_runtime=

run() {
    local title=$1
    shift
    echo
    echo "################ $title  [XWayland, private bus]"
    if ! MIDI_EVIL_FILE=${row_fixture:-$fixtures/bach.evil} "$probes/run-probe.sh" --heading "$title" "$@"; then
        echo "################ FAILED: $title"
        failed=1
    fi
}

run_with() {
    local fixture=$1
    shift
    row_fixture=$fixtures/$fixture.evil run "$@"
}

# The one row that imports the MIDI file rather than opening its project.
run_imported() {
    row_fixture=$bach run "$@"
}

# F6 from nothing focused: the toolbar region, the side panel's stop (the selected track), then
# the editor's (the roll). No --focus anywhere: the roll is reached by keys, as a person would.
# The toolbar's stop is the transport readout.
reach_roll=(--key F6 --expect-region Toolbar --expect "Transport, stopped, "
    --key F6 --expect-region "Side panel" --key F6 --expect "Piano roll" --expect-region Editor)

################ the refusal rows
# The launcher's inner entry refuses before its first bus call unless every clause of its check
# holds. Each clause gets a row of its own in which every other clause is satisfied, so only the
# clause under test can refuse; a control row satisfies them all and must get past the check. A
# row for the probe's own check calls it without the launcher. The desktop's screen-reader flag
# and its settings files must be untouched by all of them. The stand-ins can reach nothing: the
# private bus has no display (:99), the application and registry are /bin/false, and the session
# bus named in the parent-clause row does not exist.
settings_state() {
    gsettings get org.gnome.desktop.a11y.applications screen-reader-enabled
    stat -c '%n %Y' "$HOME"/.config/dconf/* 2> /dev/null
}

refusal_row() {
    local title=$1 expected=$2 wanted_status=$3
    shift 3
    echo
    echo "################ $title  [desktop session; nothing reaches it]"
    local before after output status
    before=$(settings_state)
    output=$("$@" 2>&1 3>&1)
    status=$?
    after=$(settings_state)
    echo "$output" | grep -v "^ *event \|dbind-WARNING" | tail -3
    echo "exit status $status; the desktop's flag and settings files, before and after:"
    echo "$before"
    echo "$after"
    if [ "$status" -ne "$wanted_status" ] || [[ $output != *"$expected"* ]]; then
        echo "################ FAILED: $title (wanted status $wanted_status and '$expected')"
        failed=1
    elif [ "$before" != "$after" ]; then
        echo "################ FAILED: $title: the desktop's settings changed"
        failed=1
    fi
}

stand_in_runtime=$(mktemp -d /tmp/midi-evil-probe.XXXXXX) || exit 1
trap 'rm -rf -- "$fixtures" "$stand_in_runtime"' EXIT
echo stand-in-token > "$stand_in_runtime/isolation-token"
# Every clause satisfied, as run-probe.sh's outer half would set it, around a stand-in run.
isolated=(env GSETTINGS_BACKEND=memory DISPLAY=:99 XDG_RUNTIME_DIR="$stand_in_runtime"
    MIDI_EVIL_PRIVATE_RUNTIME="$stand_in_runtime" MIDI_EVIL_PROBE_TOKEN=stand-in-token
    MIDI_EVIL_DESKTOP_BUS_ADDRESS="${DBUS_SESSION_BUS_ADDRESS-}" MIDI_EVIL_X_DISPLAY=:99
    MIDI_EVIL_REGISTRY=/bin/false MIDI_EVIL_BINARY=/bin/false MIDI_EVIL_FILE=/dev/null)
inner=("$probes/run-probe.sh" --inside-private-bus --dump)

refusal_row "refusal: the inner entry with the desktop's own environment" \
    "refuses to run" 2 "${inner[@]}"
refusal_row "refusal control: every clause satisfied, so the check lets the run through" \
    "the application exited before probing" 1 "${isolated[@]}" dbus-run-session -- "${inner[@]}"
refusal_row "refusal clause: the settings backend is not the in-memory one" \
    "the settings backend is not the in-memory one" 2 \
    "${isolated[@]}" dbus-run-session -- env -u GSETTINGS_BACKEND "${inner[@]}"
refusal_row "refusal clause: the shell was not started by dbus-run-session" \
    "was not started by dbus-run-session" 2 \
    "${isolated[@]}" DBUS_SESSION_BUS_ADDRESS="unix:path=$stand_in_runtime/no-bus" "${inner[@]}"
# exec keeps the shell's process, so the inner entry's parent is still dbus-run-session.
refusal_row "refusal clause: the session bus is the desktop's" \
    "the session bus is not one dbus-run-session made" 2 \
    "${isolated[@]}" dbus-run-session -- sh -c \
    'MIDI_EVIL_DESKTOP_BUS_ADDRESS=$DBUS_SESSION_BUS_ADDRESS exec "$@"' sh "${inner[@]}"
refusal_row "refusal clause: the runtime directory is not this run's private one" \
    "the runtime directory is not this run's private one" 2 \
    "${isolated[@]}" dbus-run-session -- env MIDI_EVIL_PROBE_TOKEN=another-token "${inner[@]}"
refusal_row "refusal: the probe's own check, called without the launcher" \
    "atspi-probe: refuses to run" 1 python3 "$probes/atspi-probe.py" --dump

################ W0's sequence, the transport's step now included, and its five edges
run_imported "W0 main sequence, with R-5: read the transport, read a note, change its pitch, start and length, delete it, leave and return" \
    --press "PIANO ROLL" \
    --key F6 --expect-region Toolbar \
    --expect "Transport, stopped, tempo 64 beats per minute, 4 4 time, bar 1 beat 1, position 0 minutes, 0 seconds" \
    --expect-description "Enter reads the transport again" \
    --key F6 --expect-region "Side panel" --key F6 --expect "Piano roll" --expect-region Editor \
    --key Right --expect "Piano roll, C 5, bar 1 beat 1.5, 0.25 beats, velocity 127" \
    --key Up --expect "Piano roll, C sharp 5, bar 1 beat 1.5," \
    --key ctrl+Right --expect "Piano roll, C sharp 5, bar 1 beat 1.75," \
    --key shift+Right --expect "C sharp 5, bar 1 beat 1.75, 0.5 beats" \
    --key shift+Left --expect "C sharp 5, bar 1 beat 1.75, 0.25 beats" \
    --key Delete --expect "Piano roll, C 5, bar 1 beat 2, " --expect-not "deleted" \
    --expect-announcement "Removed." \
    --key Tab --expect-not "Piano roll" \
    --key shift+Tab --expect "Piano roll, C 5, bar 1 beat 2, " --expect-not "deleted" \
    --expect-not "Removed" \
    --key i --expect-same-name \
    --expect-announcement "Transport, stopped, tempo 64 beats per minute, 4 4 time, bar 1 beat 1, position 0 minutes, 0 seconds"

run "W0 edge: Up on a note at pitch 127" \
    --press "PIANO ROLL" "${reach_roll[@]}" \
    --key Right --expect "C 5, bar 1 beat 1.5" \
    --key shift+Up --key shift+Up --key shift+Up --key shift+Up --expect "C 9," \
    --key shift+Up --expect "Piano roll, G 9, bar 1 beat 1.5" \
    --key Up --expect-same-name --expect-announcement "Cannot go higher." \
    --key Up --expect-same-name --expect-announcement "Cannot go higher."

run "W0 edge: Control+Left on a note at tick 0" \
    --press "PIANO ROLL" "${reach_roll[@]}" \
    --key Right --expect "C 5, bar 1 beat 1.5" \
    --key ctrl+Left --key ctrl+Left --expect "Piano roll, C 5, bar 1 beat 1, " \
    --key ctrl+Left --expect-same-name --expect-announcement "Cannot move earlier." \
    --key ctrl+Left --expect-same-name --expect-announcement "Cannot move earlier."

run "W0 edge: Enter then Delete in an empty pattern" \
    --press "+ Pattern part" --press "PIANO ROLL" "${reach_roll[@]}" \
    --expect "Piano roll, empty" \
    --key Enter --expect "Piano roll, C 4, pattern bar 1 beat 1, 1 beat, velocity 100" \
    --expect-announcement "Added." \
    --key Delete --expect "Piano roll, empty" --expect-announcement "Removed." \
    --key Delete --expect-same-name --expect-announcement "Nothing here yet." \
    --key Delete --expect-same-name --expect-announcement "Nothing here yet."

run "W0 edge: Enter after the last note of a full shared pattern" \
    --press "+ Pattern part" --press "Duplicate loop" --press "PIANO ROLL" "${reach_roll[@]}" \
    --expect "Piano roll, empty" \
    --key Enter --key Enter --key Enter \
    --key Enter --expect "Piano roll, C 4, pattern bar 1 beat 4, 1 beat, velocity 100" \
    --expect-announcement "Added to 2 parts." \
    --key Enter --expect-same-name --expect-announcement "Nothing added: the pattern ends here." \
    --key Enter --expect-same-name --expect-announcement "Nothing added: the pattern ends here."

# Clean overlaps sorts by start and then by the notes' old order, so it re-sorts only a note that
# moved before one stored ahead of it: B 4, stored after C 5, moved two snaps earlier lands before
# C 5's start, and the clean moves it to the front of the list. The cursor must follow it, and the
# delete must take B 4, which leaves C 5 as the first note. The status line saying the notes were
# edited shows the clean changed the list.
run "W0 edge, and R-17's first fixture: select a note, Clean overlaps re-sorts it, return, delete the same note" \
    --press "PIANO ROLL" "${reach_roll[@]}" \
    --key Right --key Right --expect "Piano roll, B 4, bar 1 beat 1.75, " \
    --key ctrl+Left --key ctrl+Left --expect "Piano roll, B 4, bar 1 beat 1.25, " \
    --press "Clean overlaps" --expect-node "Unique timeline notes edited" \
    --key F6 --key F6 --key F6 --expect "Piano roll, B 4, bar 1 beat 1.25, " \
    --key Delete --expect-announcement "Removed." --expect "Piano roll, C 5, bar 1 beat 1.5, " \
    --key Left --expect-same-name --expect-announcement "Nothing before this one."

################ the rows found by the review of W0
run_with twins "R-1: two identical notes; the inspector changes one's velocity over several frames; the cursor never moves to the twin" \
    --press "PIANO ROLL" "${reach_roll[@]}" \
    --key Right --expect "Piano roll, C 4, bar 1 beat 1, 1 beat, velocity 100" \
    --set-value Velocity:99 --expect "Piano roll, C 4, bar 1 beat 1, 1 beat, velocity 99" \
    --set-value Velocity:98 --expect "Piano roll, C 4, bar 1 beat 1, 1 beat, velocity 98" \
    --set-value Velocity:97 --expect "Piano roll, C 4, bar 1 beat 1, 1 beat, velocity 97" \
    --key Right --expect "Piano roll, C 4, bar 1 beat 1, 1 beat, velocity 100" \
    --key Left --expect "Piano roll, C 4, bar 1 beat 1, 1 beat, velocity 97"

run "R-2: F6 to the roll and an arrow right after it (the very next frame: the crate's tests)" \
    --press "PIANO ROLL" --burst "F6 F6 F6 Right" \
    --expect "Piano roll, C 5, bar 1 beat 1.5" --expect-region Editor \
    --key Right --expect "Piano roll, B 4, bar 1 beat 1.75"

run_with bass "R-3: a bass part; F6 from the roll reaches the toolbar and Shift+F6 returns" \
    --press "PIANO ROLL" "${reach_roll[@]}" \
    --key Right --expect "Piano roll, C 2, bar 1 beat 1" \
    --key F6 --expect-region Toolbar --expect-not "Piano roll" \
    --key shift+F6 --expect "Piano roll, C 2, bar 1 beat 1" --expect-region Editor

# Two controls are named Automation: the Notes view's toggle and the side panel's button, which
# always shows the lanes; the row presses the side panel's by its region. Whether a clicked lane
# point is what Delete takes is the crate's tests'
# (the_automation_lane_takes_delete_only_with_focus_which_a_click_gives_it and its mixer twin).
run_with lane-point "R-4: the roll focused beside an automation lane with a point; Delete takes the note, the point stays" \
    --press "PIANO ROLL" --press "Automation" "${reach_roll[@]}" \
    --expect-node "Automation lane, Pitch bend, 1 point" \
    --key Right --expect "Piano roll, C 4, bar 1 beat 1" \
    --key Delete --expect "Piano roll, D 4, bar 1 beat 2" --expect-announcement "Removed." \
    --expect-node "Automation lane, Pitch bend, 1 point"

################ the automation lanes
# One editor edits every lane, MIDI and mixer alike. Its panel is a region of its own, after the
# editor, whose F6 stop is the lane: the rows reach the roll with F6 and the lane with one F6
# more. A list chosen from by a press closes with the choice and gives the focus back to its
# combo box, so no key waits behind it. The same keys on the same fixtures, frame by frame,
# are the crate's the_gates_lane_rows tests (app/lane_tests.rs), which hold every name and
# announcement below; a pointer's click and drag, a dragged field and the twenty-thousand-point
# hold are the crate's tests alone.
reach_lane=(--key F6 --expect "Automation lane, Pitch bend" --expect-region "Automation panel")
to_lanes=(--press "PIANO ROLL" --press "Automation")

run_with lanes "L-1: F6 to the roll, F6 on to the pitch-bend lane; Right, End and Home, and the edges of both" \
    "${to_lanes[@]}" "${reach_roll[@]}" "${reach_lane[@]}" \
    --expect "Automation lane, Pitch bend, 3 points" --expect-description "Tab leaves the lane" \
    --key Right --expect "Automation lane, Pitch bend, point 1 of 3, bar 1 beat 1, bend 0" \
    --key End --expect "point 3 of 3, bar 1 beat 3, bend -1024" \
    --key End --expect-same-name --expect-announcement "Nothing after this one." \
    --key Home --expect "point 1 of 3, bar 1 beat 1, bend 0" \
    --key Home --expect-same-name --expect-announcement "Nothing before this one."

run_with lanes "L-2: Up, Shift+Up and Down on a point's value; Control+Left at the start, Control+Right, Enter, and the lowest bend" \
    "${to_lanes[@]}" "${reach_roll[@]}" "${reach_lane[@]}" \
    --key Right --key Up --expect "point 1 of 3, bar 1 beat 1, bend 128" \
    --key shift+Up --expect "bend 1152" \
    --key Down --expect "bend 1024" \
    --key ctrl+Left --expect-same-name --expect-announcement "Cannot move earlier." \
    --key ctrl+Right --expect "point 1 of 3, bar 1 beat 1.25, bend 1024" \
    --key Enter --expect "point 2 of 4, bar 1 beat 1.5, bend 1024" --expect-announcement "Added." \
    --key End --key shift+Down --key shift+Down --key shift+Down --key shift+Down \
    --key shift+Down --key shift+Down --key shift+Down \
    --expect "point 4 of 4, bar 1 beat 3, bend -8192" \
    --key shift+Down --expect-same-name --expect-announcement "Cannot go lower."

run_with lanes "L-3: Right held along the lane: the name rests while held and is heard once at rest" \
    "${to_lanes[@]}" "${reach_roll[@]}" "${reach_lane[@]}" \
    --key Right --expect "point 1 of 3" \
    --hold Right:5 --expect-hold-name-changes 0 --expect-release-name-changes 1 \
    --expect "point 3 of 3, bar 1 beat 3, bend -1024" \
    --expect-announcement-count "Nothing after this one.:1"

run_with lanes "L-4: Delete moves to the point that followed, Control+Z restores it and the cursor, Escape clears it; the row's buttons keep focus and say the point" \
    "${to_lanes[@]}" "${reach_roll[@]}" "${reach_lane[@]}" \
    --key Right --key Right --expect "point 2 of 3, bar 1 beat 2, bend 1024" \
    --key Delete --expect "point 2 of 2, bar 1 beat 3, bend -1024" --expect-announcement "Removed." \
    --key ctrl+z --expect "point 2 of 3, bar 1 beat 2, bend 1024" \
    --expect-announcement "Undid the last edit." \
    --key Escape --expect "Automation lane, Pitch bend, 3 points" \
    --expect-announcement "No point selected." \
    --key Tab --expect "Previous point" \
    --key Space --expect "Previous point" \
    --expect-announcement "Point 3 of 3, bar 1 beat 3, bend -1024" \
    --key Tab --expect "Next point" \
    --key Space --expect "Next point" --expect-announcement "Nothing after this one." \
    --key Tab --expect "Point earlier" \
    --key Space --expect "Point earlier" \
    --expect-announcement "Point 3 of 3, bar 1 beat 2.75, bend -1024" \
    --key shift+Tab --key shift+Tab --key shift+Tab \
    --expect "Automation lane, Pitch bend, point 3 of 3" \
    --key Escape --expect "Automation lane, Pitch bend, 3 points" \
    --key Escape --expect-not "Automation lane"

run_with lanes "L-5: the mixer lane: channel gain in hundredths, then a whole-number insert parameter, Bitcrush's bits" \
    "${to_lanes[@]}" --press "Automation lane kind" --press "Mixer (native)" \
    --expect "Automation lane kind" "${reach_roll[@]}" \
    --key F6 --expect "Mixer automation lane, Channel gain, 1 point" \
    --expect-region "Automation panel" \
    --key Right \
    --expect "Mixer automation lane, Channel gain, point 1 of 1, bar 1 beat 1, value 0.5" \
    --key Up --expect "value 0.51" \
    --key shift+Up --expect "value 0.61" \
    --press "Mixer parameter" --press "Insert 1 · Bitcrush · Bits" \
    --expect "Mixer parameter" "${reach_roll[@]}" \
    --key F6 --expect "Mixer automation lane, Insert 1 · Bitcrush · Bits, 1 point" \
    --expect-region "Automation panel" \
    --key Right --expect "point 1 of 1, bar 1 beat 1, value 8" \
    --key Up --expect "value 9" \
    --key shift+Up --expect "value 13"

# The other way round from R-4, on its fixture: the lane focused, its Delete takes the point and
# the roll's note and cursor stay.
run_with lane-point "L-6, R-4 reversed: the lane focused beside the roll's cursor; Delete takes the point, the note stays" \
    "${to_lanes[@]}" "${reach_roll[@]}" \
    --key Right --expect "Piano roll, C 4, bar 1 beat 1" \
    "${reach_lane[@]}" --expect "Automation lane, Pitch bend, 1 point" \
    --key Right --expect "Automation lane, Pitch bend, point 1 of 1, bar 1 beat 2, bend 0" \
    --key Delete --expect "Automation lane, Pitch bend, 0 points" --expect-announcement "Removed." \
    --expect-node "Piano roll, C 4, bar 1 beat 1"

run "R-6: in an empty pattern, add a note and undo the add: the selection was reset" \
    --press "+ Pattern part" --press "PIANO ROLL" "${reach_roll[@]}" \
    --key Enter --expect "Piano roll, C 4, pattern bar 1 beat 1" \
    --key ctrl+z --expect "Piano roll, empty" --expect-announcement "The selection was reset."

run "R-7: Right held across twenty notes, and Up held at the top" \
    --press "PIANO ROLL" "${reach_roll[@]}" \
    --hold Right:19 --expect-hold-name-changes 0 --expect-release-name-changes 1 \
    --expect "Piano roll, D 5, bar 2 beat 2.25" \
    --key shift+Up --key shift+Up --key shift+Up --key shift+Up --key shift+Up \
    --expect "Piano roll, G 9, " \
    --hold Up:5 --expect-announcement-count "Cannot go higher.:1" \
    --expect-hold-name-changes 0 --expect-release-name-changes 0 \
    --hold Up:5 --expect-announcement-count "Cannot go higher.:1"

run "R-8: delete the last track from the Notes view; F6's editor stop is the add-a-track button" \
    --press "PIANO ROLL" "${reach_roll[@]}" \
    --press "Track actions" --press "Delete track" \
    --press "Track actions" --press "Delete track" \
    --key shift+F6 --expect "+ Add a track to begin composing" --expect-region Editor

run_with twins "R-9: identical notes; select the first, add after it, undo: back on the first (which twin Delete takes: the crate's tests)" \
    --press "PIANO ROLL" "${reach_roll[@]}" \
    --key Right --expect "Piano roll, C 4, bar 1 beat 1, 1 beat" \
    --key Enter --expect "Piano roll, C 4, bar 1 beat 2, 1 beat" --expect-announcement "Added." \
    --key ctrl+z --expect "Piano roll, C 4, bar 1 beat 1, 1 beat" \
    --key Delete --expect "Piano roll, C 4, bar 1 beat 1, 1 beat" --expect-announcement "Removed." \
    --key Delete --expect "Piano roll, empty" --expect-announcement "Removed."

run "R-10: the roll's description names every chord of the model" \
    --press "PIANO ROLL" "${reach_roll[@]}" \
    --expect-description "Left previous note" --expect-description "Right next note" \
    --expect-description "Home first note" --expect-description "End last note" \
    --expect-description "Up a semitone higher" --expect-description "Down a semitone lower" \
    --expect-description "Shift+Up an octave higher" \
    --expect-description "Shift+Down an octave lower" \
    --expect-description "Control+Left moves the selection earlier" \
    --expect-description "Control+Right moves the selection later" \
    --expect-description "Shift+Left shorter" --expect-description "Shift+Right longer" \
    --expect-description "Enter adds a note" --expect-description "Delete removes the selection" \
    --expect-description "Escape clears the selection" \
    --expect-description "I reads the transport" --expect-description "F6 and Shift+F6"

# AccessKit's AT-SPI adapter reports no disabled state for a button (it maps disabled only for
# roles that can be read-only), so the disabled one-note buttons are shown by pressing them and
# getting nothing; their disabled state itself is asserted in the crate's tests
# (the_one_note_buttons_edit_the_cursors_note_and_are_disabled_without_one).
run "R-14: every one-note edit from its toolbar button, with the roll focused" \
    --press "PIANO ROLL" "${reach_roll[@]}" \
    --key Right --expect "Piano roll, C 5, bar 1 beat 1.5" \
    --press "Later" --expect "Piano roll, C 5, bar 1 beat 1.75" \
    --press "Later" --expect "Piano roll, C 5, bar 1 beat 2, " \
    --key Left --expect "Piano roll, B 4, bar 1 beat 1.75" \
    --key Right --expect "Piano roll, C 5, bar 1 beat 2, " \
    --press "Earlier" --expect "Piano roll, C 5, bar 1 beat 1.75" \
    --press "Longer" --expect "Piano roll, C 5, bar 1 beat 1.75, 0.5 beats" \
    --press "Shorter" --expect "Piano roll, C 5, bar 1 beat 1.75, 0.25 beats" \
    --press "Add" --expect "Piano roll, C 5, bar 1 beat 2, 1 beat" --expect-announcement "Added." \
    --press "Delete" --expect-announcement "Removed." \
    --key Escape --expect "Piano roll, no note selected" \
    --press "Earlier" --expect-same-name --expect-announcement-count "Select a note first.:0" \
    --press "Delete" --expect-same-name --expect-announcement-count "Removed.:0"

run_with two-tracks "R-15: duplicate a track, select the copy's note, undo the duplication" \
    --press "PIANO ROLL" --press "Track actions" --press "Duplicate track" "${reach_roll[@]}" \
    --key Right --expect "Piano roll, C 4, bar 1 beat 1" \
    --key ctrl+z --expect "Piano roll, no note selected" \
    --expect-announcement "The selection was reset." \
    --key Delete --expect-announcement "Select a note first." \
    --press "02   two" --key F6 --key F6 --key F6 --key Right --expect "Piano roll, E 4, bar 1 beat 1"

run_with three-notes "R-16: cursor on the first of three; Control+Right past the second; undo" \
    --press "PIANO ROLL" "${reach_roll[@]}" \
    --key Right --expect "Piano roll, C 4, bar 1 beat 1, " \
    --key ctrl+Right --expect "Piano roll, C 4, bar 1 beat 1.25, " \
    --key ctrl+z --expect "Piano roll, C 4, bar 1 beat 1, " \
    --key Right --expect "Piano roll, D 4, bar 1 beat 1.125, "

run_with same-pitch-overlap "R-17, second fixture: a same-pitch overlap that Clean shortens; the cursor follows by start and pitch" \
    --press "PIANO ROLL" "${reach_roll[@]}" \
    --key Right --expect "Piano roll, C 4, bar 1 beat 1, 2 beats" \
    --press "Clean overlaps" --expect-node "Unique timeline notes edited" \
    --expect-announcement "Cleaned the overlaps of all 2 notes." \
    --key F6 --key F6 --key F6 --expect "Piano roll, C 4, bar 1 beat 1, 1 beat"

# --burst sends its chords back to back, but nothing outside the application can show they were
# read in one frame. The one-frame ordering itself is proven by the crate's tests, which feed one
# frame by construction (two_keys_in_one_frame_act_in_the_order_they_arrived,
# an_arrow_in_the_frame_after_f6_moves_the_cursor_and_focus_stays); these rows show the net result.
run "R-18: three orders of two keys sent back to back (one frame: the crate's tests)" \
    --press "PIANO ROLL" "${reach_roll[@]}" \
    --key Right --expect "Piano roll, C 5, bar 1 beat 1.5" \
    --burst "Delete ctrl+z" --expect "Piano roll, C 5, bar 1 beat 1.5" \
    --key Up --expect "Piano roll, C sharp 5, bar 1 beat 1.5" \
    --burst "ctrl+z Delete" --expect "Piano roll, B 4, bar 1 beat 1.75" \
    --expect-announcement "Removed." \
    --burst "Right Delete" --expect-announcement "Removed." --expect-not "C 5, bar 1 beat 2, "

run "R-19: Escape clears the cursor and says operations apply to all notes; again, it leaves" \
    --press "PIANO ROLL" "${reach_roll[@]}" \
    --key Right --expect "Piano roll, C 5, bar 1 beat 1.5" \
    --key Escape --expect "Piano roll, no note selected" \
    --expect-announcement "No note selected; Quantize, transpose and Copy apply to all notes." \
    --press "Quantize" --expect-node "Unique timeline notes edited" \
    --key Escape --expect-not "Piano roll"

run "R-20: start a take with the cursor on a note, undo during it" \
    --press "PIANO ROLL" "${reach_roll[@]}" \
    --key Right --key Right --expect "Piano roll, B 4, bar 1 beat 1.75" \
    --press "Record" --key i --expect-announcement "Transport, recording, " \
    --key ctrl+z --expect "Piano roll, B 4, bar 1 beat 1.75" \
    --key i --expect-announcement "Transport, stopped, "

################ the rows of W-A1b
# What --expect-quiet counts, checked without an application: a description or value change on
# the focused node fails it, and every change it counts is one the probe listens for.
echo
echo "################ probe self-check: what a quiet window counts  [no application]"
if ! python3 "$probes/probe_self_check.py"; then
    echo "################ FAILED: probe self-check"
    failed=1
fi

# Space is the transport's everywhere a focused widget does not act on it, the readout included;
# Enter on the readout reads it. The application plays on a silent clock here (run-probe.sh), so
# the readout can be read while the song plays.
run_with long "R-11: read the transport stopped, play, read it playing, five silent seconds on it, read again, stop, read; with focus elsewhere its name keeps up" \
    --key F6 --expect "Transport, stopped, tempo 120 beats per minute" \
    --key Enter --expect-same-name --expect-announcement "Transport, stopped, " \
    --key space --expect-same-name \
    --key-until "Enter|Transport, playing" --expect "Transport, playing, " \
    --expect-quiet 5 \
    --key Enter --expect "Transport, playing, " --expect-changed-name \
    --key space --expect-same-name \
    --key Enter --expect "Transport, stopped, " \
    --key space --key-until "Enter|Transport, playing" --expect "Transport, playing, " \
    --key Tab --expect-not "Transport" \
    --pause 2 --expect-unfocused-name-change "Transport, playing, "

# The Notes view without a cursor and with one, so the note inspector's values show; then the
# Song view with a part selected, so its part inspector shows. Scroll bars are checked with the
# focusable nodes, and the side panel's resize handle is one of those.
run "R-12: no focusable node and no scroll bar unnamed, on the Notes view and the Song view" \
    --expect-node "MIDI Evil" --expect-node "Side panel width" \
    --press "PIANO ROLL" --expect-all-named \
    "${reach_roll[@]}" --key Right --expect "Piano roll, C 5" --expect-node "Velocity" \
    --expect-all-named \
    --press "SONG" --press "+ Pattern part" --expect-node "Pattern name" --expect-all-named \
    --dump

run "R-13: a screen reader started after the application: absent until the flag turns on, then the whole tree" \
    --screen-reader-after-launch \
    --key F6 --expect "Transport, stopped, " --expect-all-named

# Saved before New, so New has nothing to ask about: its question is a native dialog that keys
# sent to the application's own window cannot answer.
run_with tempo "R-21: with the readout focused, change the tempo and read; a new project, and read" \
    --key F6 --expect "Transport, stopped, tempo 90 beats per minute" \
    --set-value "Tempo in beats per minute:100" --expect-same-name \
    --key Enter --expect "Transport, stopped, tempo 100 beats per minute" \
    --key ctrl+s --key ctrl+n --expect-same-name \
    --key Enter --expect "Transport, stopped, tempo 120 beats per minute" --expect-region Toolbar

run "R-22: a disabled button says why, and no longer says it once enabled (toolbar, side panel, Notes view)" \
    --expect-node-description "Undo|Nothing to undo." \
    --expect-node-description "Redo|Nothing to redo." \
    --press "PIANO ROLL" --expect-node-description "Earlier|Select a note first." \
    --expect-node-description "Delete|Select a note first." \
    "${reach_roll[@]}" --key Right --expect "Piano roll, C 5" \
    --expect-node-description "Earlier|!Select a note first." \
    --expect-node-description "Delete|!Select a note first." \
    --key ctrl+Right --expect-node-description "Undo|!Nothing to undo." \
    --press "Record" --expect-node-description "+ Add track|Not while recording." \
    --expect-node-description "Track actions|Not while recording." \
    --expect-node-description "Next sound|Not while recording." \
    --press "Stop take" --expect-node-description "+ Add track|!Not while recording." \
    --expect-node-description "Next sound|!Not while recording."

run "R-22 on the Song view: a selected part's buttons while recording and after" \
    --press "+ Pattern part" --expect-node-description "Delete part|" \
    --press "Record" --expect-node-description "Delete part|Not while recording." \
    --expect-event "object:property-change:accessible-description" \
    --expect-node-description "+ Pattern part|Not while recording." \
    --press "Stop take" --expect-node-description "Delete part|"

run "The instrument list: Alt+Right and Alt+Left announce the sound a track now has and its place" \
    --expect-node "Sound: Lead, 7 of $synth_sounds synth sounds" \
    --key F6 --key alt+Right --expect-announcement " 8 of $synth_sounds synth sounds" \
    --expect-node "Sound: " --expect-same-name \
    --key alt+Left --expect-announcement "Lead, 7 of $synth_sounds synth sounds"

################ the Mixer
# On fixtures/mixer.evil: two tracks named Lead and one named Master, so every strip's controls say
# their channel; the first Lead's instrument holds two Delays and a Bitcrush, and its track automates
# the Bitcrush, which the automation follows. A fader's number is all AT-SPI gives of its value: the words with its unit
# ("62 percent") reach the browser alone, and the crate's app/mixer_tests.rs hold them, an
# Increment action, and every name and sentence below, frame by frame.
to_mixer=(--press "MIXER")
lead_gain="Lead, channel 1, gain"

run_with mixer "Mixer 1: F6 lands on the selected channel's name; the fader by Up, Down, Page Up, Home and End, and a value set" \
    "${to_mixer[@]}" \
    --key F6 --expect-region Toolbar --key F6 --expect-region "Side panel" \
    --key F6 --expect "Lead, channel 1, show inserts" --expect-region Editor \
    --expect-node "$lead_gain" --expect-node "Lead, channel 2, gain" \
    --expect-node "Master, channel 3, gain" --expect-node "Master gain" \
    --focus "$lead_gain" --expect-value 50 \
    --key Up --expect "$lead_gain" --expect-value 51 \
    --key Down --expect-value 50 \
    --key Page_Up --expect-value 60 \
    --key Home --expect-value 0 \
    --key End --expect-value 100 \
    --set-value "$lead_gain:62" --expect-value 62

run_with mixer "Mixer 2: Up held on the fader is one edit, which one Control+Z takes back" \
    "${to_mixer[@]}" --focus "$lead_gain" --expect-value 50 --expect-description "In percent." \
    --hold Up:5 --expect-value 56 \
    --key ctrl+z --expect-value 50 --expect-announcement "Undid the last edit."

run_with mixer "Mixer 3: 62 typed into the fader's field is 62 percent" \
    "${to_mixer[@]}" --focus "$lead_gain, value" \
    --key 6 --key 2 --key Enter \
    --focus "$lead_gain" --expect-value 62

run_with mixer "Mixer 4: mute, a channel chosen, and a channel refused while recording" \
    "${to_mixer[@]}" \
    --press "Lead, channel 1, mute" --expect-announcement "Lead muted." \
    --press "Lead, channel 2, show inserts" \
    --expect-announcement "Lead, channel 2 of 3. No inserts." \
    --press "Lead, channel 1, show inserts" \
    --expect-announcement "Lead, channel 1 of 3. 3 inserts." \
    --press "Record" \
    --press "Master, channel 3, show inserts" --expect-announcement "Not while recording." \
    --press "Stop take"

run_with mixer "Mixer 5: move, add and remove inserts; focus and the sentence each time, the fourth addition, the empty list" \
    "${to_mixer[@]}" \
    --press "Move insert 2, Delay, earlier" --expect "Move insert 1, Delay, later" \
    --expect-announcement "Delay is now insert 1 of 3." \
    --press "Move insert 2, Delay, later" --expect "Move insert 3, Delay, earlier" \
    --expect-announcement "Delay is now insert 3 of 3." \
    --expect-node-description "Move insert 3, Delay, later|Already the last insert." \
    --press "Add insert" --expect-node "Insert effects" --press "Reverb" \
    --expect-announcement "Added Reverb as insert 4 of 4." --expect "Insert 4, Reverb, shown" \
    --expect-disabled "Add insert" \
    --expect-node-description "Add insert|All four insert slots are in use." \
    --press "Remove insert 4, Reverb" --expect "Remove insert 3, Delay" \
    --expect-announcement "Removed insert 4, Reverb. 3 inserts left." \
    --expect-enabled "Add insert" \
    --press "Remove insert 3, Delay" --expect "Remove insert 2, Bitcrush" \
    --expect-announcement "Removed insert 3, Delay. 2 inserts left." \
    --press "Remove insert 2, Bitcrush" --expect "Remove insert 1, Delay" \
    --expect-announcement "Removed insert 2, Bitcrush. 1 insert left. Its automation stays and drives nothing." \
    --press "Remove insert 1, Delay" --expect "Add insert" \
    --expect-announcement "Removed insert 1, Delay. No inserts left."

run_with mixer "Mixer 6: a fold says it is hidden and Tab walks past what it hides" \
    "${to_mixer[@]}" \
    --press "Insert 1, Delay, shown" --expect-node "Insert 1, Delay, hidden" \
    --focus "Insert 1, Delay, hidden" --key Tab --expect "Insert 2, Delay, shown"

run_with mixer "Mixer 7: a send's effect chosen by a press is said, and focus stays on its list" \
    "${to_mixer[@]}" \
    --press "Send A effect" --expect-node "Send A effects" --press "Reverb" \
    --expect "Send A effect" --expect-announcement "Send A effect: Reverb." \
    --expect-node "Send A, Reverb, room size"

run_with mixer "Mixer 8: a levels button read on focus and read again when pressed" \
    "${to_mixer[@]}" \
    --focus "Lead, channel 1, levels" --expect "Nothing played yet." \
    --expect-description "Enter reads the levels again" \
    --key Enter --expect-announcement "Nothing played yet." \
    --press "Output levels" --expect-announcement "Nothing played yet."

run_with mixer "Mixer 9: each list's name and its open list's; nothing unnamed" \
    "${to_mixer[@]}" \
    --press "Sample rate" --expect-node "Sample rates" --key Escape --expect "Sample rate" \
    --press "Insert 1, Delay, mode" --expect-node "Insert 1 delay modes" --key Escape \
    --expect "Insert 1, Delay, mode" \
    --press "Send B effect" --expect-node "Send B effects" --key Escape --expect "Send B effect" \
    --expect-all-named

################ the Keyboard
# On fixtures/three-notes.evil, one synth track. No row presses a letter: it would open the audio
# device, and a machine without one would fail the row for that. What a held letter sounds, what a
# MIDI device adds to it, and the wheel under a pointer are held by the crate's note_sources.rs,
# keyboard/tests.rs and app/keyboard_page/tests.rs. As the Mixer's, a value is a bare number here;
# its words ("plus 0.20 semitones") are those tests' too.
to_keyboard=(--press "KEYBOARD")
piano="Piano: C3 to B5. Holding nothing. Sustain off."

run_with three-notes "Keyboard 1: F6 lands on the piano, which reads what is held and reads it again when pressed" \
    "${to_keyboard[@]}" \
    --key F6 --expect-region Toolbar --key F6 --expect-region "Side panel" \
    --key F6 --expect "$piano" --expect-region Editor \
    --expect-description "Enter reads what is held again" \
    --key Enter --expect-announcement "$piano" --expect-same-name

run_with three-notes "Keyboard 2: the octave by its buttons and by Z and X, said each time, and each end" \
    "${to_keyboard[@]}" --focus "Octave up" \
    --key Enter --expect-announcement "C4 to B6." --expect "Octave up" \
    --key x --expect-announcement "C5 to B7." \
    --key x --expect-announcement "C6 to B8." \
    --key Enter --expect-announcement "Already the highest octave." --expect-enabled "Octave up" \
    --key z --expect-announcement "C5 to B7." \
    --press "Octave down" --expect-announcement "C4 to B6." \
    --press "Octave down" --expect-announcement "C3 to B5." \
    --press "Octave down" --expect-announcement "C2 to B4." \
    --press "Octave down" --expect-announcement "C1 to B3." \
    --press "Octave down" --expect-announcement "C0 to B2." \
    --press "Octave down" --expect-announcement "C minus 1 to B1." \
    --press "Octave down" --expect-announcement "Already the lowest octave."

run_with three-notes "Keyboard 3: with the switch off no key of the piano's does anything, Escape included" \
    "${to_keyboard[@]}" --press "Sustain" --press "Letter keys play notes" --focus "Velocity" \
    --key x --expect-announcement-count "C4 to B6.:0" \
    --key a --expect-announcement-count "keyboard audio:0" \
    --key Escape --expect-announcement-count "All notes off.:0" \
    --press "Letter keys play notes" --focus "Velocity" \
    --key x --expect-announcement "C4 to B6." \
    --key Escape --expect-announcement "All notes off."

run_with three-notes "Keyboard 4: velocity and the bend by the parameter's keys; a bend set from keys stays until Center" \
    "${to_keyboard[@]}" --focus "Velocity" --expect-value 100 \
    --key Up --expect-value 101 --key Page_Down --expect-value 91 \
    --key Home --expect-value 1 --key End --expect-value 127 \
    --set-value "Velocity:64" --expect-value 64 \
    --focus "Pitch bend" --expect-value 0 \
    --expect-description "In percent. 100 is plus 2.00 semitones." \
    --key Page_Up --expect-value 10 --pause 0.5 --expect-value 10 \
    --key Home --expect-value -100 \
    --press "Center pitch bend" --expect-announcement "Pitch bend centered." \
    --focus "Pitch bend" --expect-value 0

run_with three-notes "Keyboard 5: each pad axis and the knob, a control of its own, with what it moves; the Centers" \
    "${to_keyboard[@]}" --focus "XY 1 X, Filter cutoff" --expect-value 50 \
    --expect-description "In percent. 100 is plus 3.00 octaves." \
    --key Right --expect-value 52 --key Page_Up --expect-value 72 \
    --focus "XY 1 Y, Filter resonance" --expect-value 50 --key End --expect-value 100 \
    --press "Center XY 1" --expect-announcement "XY 1 centered." \
    --focus "XY 1 X, Filter cutoff" --expect-value 50 \
    --focus "XY 2 X, Delay time (seconds)" --expect-description "Inactive: enable delay." \
    --key Down --expect-value 48 \
    --focus "XY 2 Y, Delay mix" --key Home --expect-value 0 \
    --press "Center XY 2" --expect-announcement "XY 2 centered." \
    --focus "Performance knob" --key End --expect-value 100 \
    --press "Center performance knob" --expect-announcement "Performance knob centered." \
    --focus "Performance knob" --expect-value 50

run_with three-notes "Keyboard 6: Escape and All notes off are one act; Escape says it only when there was something to stop, and keeps the focus" \
    "${to_keyboard[@]}" --press "Sustain" --focus "Performance knob" \
    --key Escape --expect-announcement "All notes off." --expect "Performance knob" \
    --key Escape --expect-announcement-count "All notes off.:0" --expect "Performance knob" \
    --press "All notes off" --expect-announcement "All notes off." \
    --expect-node "$piano"

run_with large-kit "Keyboard 7: a drum track says why the view cannot play, and again when asked" \
    "${to_keyboard[@]}" \
    --expect-announcement "Select a synth instrument to edit and play it." \
    --focus "Select a synth instrument to edit and play it." --key Enter \
    --expect-announcement "Select a synth instrument to edit and play it."

run_with missing-patch "Keyboard 8: a patch that will not load is said, and Retry says what came of it" \
    "${to_keyboard[@]}" --expect-announcement "Could not load synth patch: " \
    --focus "Retry instrument" \
    --key Enter --expect-announcement "Could not load synth patch: " --expect "Retry instrument"

run_with three-notes "Keyboard 9: Tab from the switch, the view's first control; nothing unnamed" \
    "${to_keyboard[@]}" --expect-all-named --focus "Letter keys play notes" \
    --key Tab --expect "Octave down" \
    --key Tab --expect "Octave up" --key Tab --expect "Velocity" --key Tab --expect "Velocity, value" \
    --key Tab --expect "Sustain" --key Tab --expect "All notes off" \
    --key Tab --expect "Piano: C3 to B5. Holding nothing. Sustain off." --key Tab --expect "Pitch bend" \
    --key Tab --expect "Pitch bend, value" --key Tab --expect "Center pitch bend" \
    --key Tab --expect "XY 1 X, Filter cutoff"

run_with three-notes "Keyboard 10: the keyboard under the Synth view has the same switch and controls" \
    --press "SYNTH" --focus "Letter keys play notes" --key Tab --expect "Octave down" \
    --key x --expect-announcement "C4 to B6." \
    --focus "Velocity" --expect-value 100 --key Up --expect-value 101 \
    --press "Letter keys play notes" "${to_keyboard[@]}" --focus "Velocity" --expect-value 101 \
    --key x --expect-announcement-count "C5 to B7.:0"

################ the Pads
# On fixtures/pads.evil, one drum track with the built-in kit. No row presses a letter that plays,
# nor Enter on the pads: either would open the audio device, and a machine without one would fail
# the row for that. Nor does any press a button that opens a file dialog. What a letter, Enter, a
# pointer or a MIDI device strikes, holds and lets go, and what a file loaded over a pad is undone
# to, are held by the crate's beats/holds.rs, beats/tests.rs and app/pads_tests.rs. As the
# Mixer's, a value is a bare number here; its words ("19,200 frames, 0.4 seconds") are those
# tests' too.
to_pads=(--press "PADS")

run_with pads "Pads 1: F6 lands on the pads; the arrows, Home and End move the cursor, and an edge says so" \
    "${to_pads[@]}" \
    --key F6 --expect-region Toolbar \
    --key F6 --expect-region "Side panel" \
    --key F6 --expect "Pad 1, Z, Reactor Kick" --expect-region Editor \
    --expect-description "Tab leaves the pads" \
    --key Up --expect "Pad 5, A, Low Tom" --key Right --expect "Pad 6, S, Mid Tom" \
    --key End --expect "Pad 8, F, Clap Trap" --key Home --expect "Pad 5, A, Low Tom" \
    --key Down --expect "Pad 1, Z, Reactor Kick" \
    --key Down --expect-announcement "Bottom row." --expect-same-name \
    --key Left --expect-announcement "First pad of the row." --expect-same-name \
    --key F6 --expect-region Toolbar

run_with pads "Pads 2: each page's button says it is shown and keeps the focus; nothing unnamed on any" \
    "${to_pads[@]}" --expect-all-named \
    --focus "Edit pad page" --key Enter --expect "Edit pad page" --expect-node "Pad 1, tuning" \
    --expect-all-named \
    --focus "Output page" --key Enter --expect "Output page" --expect-node "Bus 3, gain" \
    --expect-all-named \
    --focus "Play page" --key Enter --expect "Play page" --expect-node "Auto beat rate"

run_with pads "Pads 3: Tab from the switch, the view's first control, to the pads, its last" \
    "${to_pads[@]}" --focus "Letter keys play pads" \
    --key Tab --expect "Play page" --key Tab --expect "Edit pad page" \
    --key Tab --expect "Output page" --key Tab --expect "Silence all" \
    --key Tab --expect "Bank name" --key Tab --expect "Open bank" --key Tab --expect "Save bank" \
    --key Tab --expect "New bank" --key Tab --expect "Lab kit" \
    --key Tab --expect "Repeat held pads" --key Tab --expect "Auto beat rate" \
    --key Tab --expect "Velocity" --key Tab --expect "Velocity, value" \
    --key Tab --expect "Bank gain" --key Tab --expect "Bank gain, value" \
    --key Tab --expect "Pad 1, Z, Reactor Kick"

run_with pads "Pads 4: a value by the parameter's keys, a trim in frames, a logarithmic range by twentieths of its way" \
    "${to_pads[@]}" --focus "Velocity" --expect-value 100 \
    --key Up --expect-value 101 --key Page_Down --expect-value 91 \
    --press "Edit pad page" \
    --focus "Pad 1, trim end" --expect-value 19200 \
    --expect-description "In frames, 48,000 to a second." \
    --key Down --expect-value 19152 --key Page_Up --expect-value 19200 \
    --focus "Pad 1, tuning" --expect-value 0 --expect-description "In semitones." \
    --key Up --expect-value 1 --key Home --expect-value -48 \
    --press "Pad 1, filter" --focus "Pad 1, filter cutoff" --expect-description "In hertz." \
    --set-value "Pad 1, filter cutoff:1000" --expect-value 1000 \
    --key Up --expect-value 1775 --key Down --expect-value 1000 --key Home --expect-value 1

run_with pads "Pads 5: a command says what it did with the pad's number and name, keeps the focus, and is undone in one step" \
    "${to_pads[@]}" --press "Edit pad page" \
    --focus "Undo sample edit" --key Enter --expect-announcement "No sample edit to undo." \
    --focus "Crop to trim" --key Enter \
    --expect-announcement "Pad 1, Reactor Kick, is not trimmed, so there is nothing to crop." \
    --focus "Pad 1, trim end" --key Page_Down --expect-value 18720 \
    --focus "Crop to trim" --key Enter \
    --expect-announcement "Pad 1, Reactor Kick, cropped to 0.39 seconds." --expect "Crop to trim" \
    --focus "Clear pad" --key Enter \
    --expect-announcement "Pad 1, Reactor Kick, cleared." --expect "Clear pad" \
    --key Enter --expect-announcement "Pad 1 is already empty." --expect-enabled "Clear pad" \
    --focus "Normalize" --key Enter \
    --expect-announcement "Pad 1 is empty. Load a WAV or AIFF first." --expect "Normalize" \
    --focus "Undo sample edit" --key Enter \
    --expect-announcement "Undid the clearing of pad 1, Reactor Kick." --expect "Undo sample edit" \
    --focus "Pad 1, trim end" --expect-value 18720

run_with pads "Pads 6: a mute is said, and the pad's name says it" \
    "${to_pads[@]}" --press "Output page" \
    --focus "Pad 1, mute" --key Enter --expect-announcement "Pad 1, Reactor Kick, muted." \
    --focus "Bus 2, mute" --key Enter --expect-announcement "Bus 2 muted." \
    --focus "Pad 1, Z, Reactor Kick, muted" --key Right --expect "Pad 2, X, Lab Snare"

run_with pads "Pads 7: Silence all says so; Escape is silent with nothing to stop, and keeps the focus" \
    "${to_pads[@]}" --focus "Silence all" --key Enter --expect-announcement "All pads silenced." \
    --focus "Velocity" \
    --key Escape --expect-announcement-count "All pads silenced.:0" --expect "Velocity"

run_with pads "Pads 8: with the switch off no letter is the pads', and nothing is said for one" \
    "${to_pads[@]}" --press "Letter keys play pads" --focus "Velocity" \
    --key a --expect-announcement-count "pads' audio:0" --expect-value 100 \
    --press "Edit pad page" --expect-node "Pad 1, tuning"

run_with pads "Pads 9: each list's name and its open list's" \
    "${to_pads[@]}" \
    --press "Auto beat rate" --expect-node "Auto beat rates" --key Escape --expect "Auto beat rate" \
    --press "Edit pad page" \
    --press "Pad 1, direction" --expect-node "Pad 1, directions" --key Escape \
    --expect "Pad 1, direction" \
    --press "Pad 1, choke group" --expect-node "Pad 1, choke groups" --key Escape \
    --expect "Pad 1, choke group" \
    --press "Sample effect" --expect-node "Sample effects" --key Escape --expect "Sample effect"

run_with pads "Pads 10: a new bank says what it holds, and every pad of it says it is empty" \
    "${to_pads[@]}" --focus "New bank" --key Enter \
    --expect-announcement "New bank, every pad empty. Save bank links it to track 1." \
    --expect "New bank" \
    --focus "Pad 1, Z, empty" --key Right --expect "Pad 2, X, empty" \
    --focus "Lab kit" --key Enter \
    --expect-announcement "Lab kit, 16 pads with a sound. Save bank links it to track 1."

################ the Synth
# On fixtures/three-notes.evil, one synth track with the Lead sound. No row presses a letter that
# plays, a button that opens a file dialog, or the microphone's. What a letter typed in a field
# does, every stop's name on every page, a zone's commands, what a draft that is gone does with a
# section, and the thirty seconds to the frame are held by the crate's app/synth_tests.rs, which
# also asks for these rows' sentences. A render ends when it ends, so what it says is waited for on
# the status line rather than heard in the key's own window. As the Mixer's, a value is a bare number here; its words ("50 percent")
# are those tests' too.
to_synth=(--press "SYNTH")

run_with three-notes "Synth 1: F6 lands on the button of the page that is shown" \
    "${to_synth[@]}" \
    --key F6 --expect-region Toolbar --key F6 --expect-region "Side panel" \
    --key F6 --expect "Voice and filter page" --expect-region Editor \
    --press "Modulation page" --focus "Add LFO" \
    --key F6 --expect-region Toolbar --key F6 --expect-region "Side panel" \
    --key F6 --expect "Modulation page" --expect-region Editor

run_with three-notes "Synth 2: each page's button keeps the focus and shows its page; nothing unnamed on any" \
    "${to_synth[@]}" --expect-all-named \
    --focus "Samples page" --key Enter --expect "Samples page" \
    --expect-node "Resample section into Osc A" --expect-all-named \
    --focus "Modulation page" --key Enter --expect "Modulation page" --expect-node "Add LFO" \
    --expect-all-named \
    --focus "Insert effects page" --key Enter --expect "Insert effects page" \
    --expect-node "Waveshaper" --expect-all-named \
    --focus "Performance page" --key Enter --expect "Performance page" \
    --expect-node "Route 4, depth" --expect-all-named \
    --focus "Voice and filter page" --key Enter --expect "Voice and filter page" \
    --expect-node "Osc A level"

run_with three-notes "Synth 3: Tab from the patch's commands through the pages to the first controls" \
    "${to_synth[@]}" --focus "Compare" \
    --key Tab --expect "Save & assign…" --key Tab --expect "Voice and filter page" \
    --key Tab --expect "Samples page" --key Tab --expect "Modulation page" \
    --key Tab --expect "Insert effects page" --key Tab --expect "Performance page" \
    --key Tab --expect "Preset and output, hidden" --key Tab --expect "Voice mode"

run_with three-notes "Synth 4: a heading says whether what is under it is shown, and keeps the focus" \
    "${to_synth[@]}" --focus "Osc A, shown" \
    --key Enter --expect "Osc A, hidden" --key Enter --expect "Osc A, shown" \
    --expect-node "Osc A level"

run_with three-notes "Synth 5: a level by the parameter's keys, and a field Tab reaches ready for typing" \
    "${to_synth[@]}" --focus "Osc B level" --expect-value 20 \
    --key Up --expect-value 21 --key Down --expect-value 20 \
    --key Tab --expect "Osc B level, value" --expect-value 20

run_with three-notes "Synth 6: adding goes to what was added, removing to what took its place, and the last one's to Add" \
    "${to_synth[@]}" --press "Modulation page" --focus "Add LFO" \
    --key Enter --expect-announcement "Added LFO 1. 1 LFO." --expect "LFO 1, destination" \
    --focus "Add LFO" --key Enter --expect-announcement "Added LFO 2. 2 LFOs." \
    --expect "LFO 2, destination" \
    --focus "Remove LFO 1" --key Enter --expect-announcement "Removed LFO 1. 1 LFO left." \
    --expect "Remove LFO 1" \
    --key Enter --expect-announcement "Removed LFO 1. No LFOs left." --expect "Add LFO" \
    --press "Performance page" --focus "Remove route 4" \
    --key Enter --expect-announcement "Removed route 4. 3 routes left." --expect "Remove route 3"

run_with three-notes "Synth 7: a command that is unavailable stays, and says why" \
    "${to_synth[@]}" --press "Patch" --expect-node-description "Undo reset|No reset to undo." \
    --focus "Undo reset" --key Enter --expect-announcement "No reset to undo." --expect "Undo reset" \
    --focus "Remove Osc B" --key Enter --expect-announcement "Removed Osc B. 1 oscillator left." \
    --expect "Remove Osc A" \
    --key Enter --expect-announcement "A patch needs one oscillator." --expect "Remove Osc A"

run_with three-notes "Synth 8: Compare keeps the edits aside, changes nothing, and gives them back" \
    "${to_synth[@]}" --focus "Osc B level" --key Up --expect-value 21 \
    --focus "Compare" --key Enter \
    --expect-announcement "Comparing with the opened patch. Your edits are kept aside." \
    --expect "Compare" \
    --focus "Osc B level" --expect-value 20 \
    --key Up --expect-announcement "Stop comparing to edit." --expect-value 20 \
    --focus "Add oscillator" --key Enter --expect-announcement "Stop comparing to edit." \
    --expect "Add oscillator" \
    --focus "Compare" --key Enter \
    --expect-announcement "Stopped comparing. Your edits are back." \
    --focus "Osc B level" --expect-value 21

run_with three-notes "Synth 9: Reset says what it restored, and is taken back once" \
    "${to_synth[@]}" --press "Patch" --focus "Reset" --key Enter \
    --expect-announcement "Lead is as it was opened, so there is nothing to reset." \
    --focus "Osc B level" --key Up --expect-value 21 \
    --press "Patch" --focus "Reset" --key Enter \
    --expect-announcement "Reset Lead to how it was opened. Undo reset takes that back." \
    --expect "Patch" --focus "Osc B level" --expect-value 20 \
    --press "Patch" --focus "Undo reset" --key Enter \
    --expect-announcement "Undid the reset. Your edits are back." --expect "Patch" \
    --press "Patch" --focus "Undo reset" --key Enter --expect-announcement "No reset to undo." \
    --focus "Osc B level" --expect-value 21

run_with three-notes "Synth 10: a section resampled into oscillator A says so, and About this sample reads it" \
    "${to_synth[@]}" --press "Samples page" --focus "Resample section into Osc A" \
    --key Enter --expect-announcement "Resampling the section." \
    --expect-node "Resampled 1.37 seconds into oscillator A. Save & assign to keep it." \
    --expect "Resample section into Osc A" \
    --focus "About this sample" --key Enter \
    --expect-announcement "Project section, 1.37 seconds, stereo, 44,100 hertz, " \
    --focus "Add key zone" --key Enter \
    --expect-announcement "Split the keyboard into zones 1 and 2, with the same sample in both." \
    --expect "Zone 1, lowest key"

run_with three-notes "Synth 11: a section longer than a sample holds is refused at once, and a silent one once it is heard" \
    "${to_synth[@]}" --press "Samples page" \
    --set-value "Loop end bar:17" --press "Repeat section" \
    --focus "Resample section into Osc A" --key Enter \
    --expect-announcement "The section is 34 seconds long. A sample holds 30. Set a loop end to take less." \
    --expect "Resample section into Osc A" \
    --press "Repeat section" --set-value "Start bar:9" \
    --focus "Resample section into Osc A" --key Enter \
    --expect-node "Nothing sounds from here." --expect-node "Load a sample into Osc A"

run_with three-notes "Synth 12: each list's name and its open list's" \
    "${to_synth[@]}" \
    --focus "Voice mode" --key Enter --expect-node "Voice modes" --key Escape --expect "Voice mode" \
    --focus "Osc A waveform" --key Enter --expect-node "Osc A waveforms" --key Escape --expect "Osc A waveform" \
    --focus "Filter mode" --key Enter --expect-node "Filter modes" --key Escape --expect "Filter mode"

################ the arranger, the track panel, the files and the record's nine steps
# Without set -e a missing or broken file would leave failed at 0 and these rows unrun, so the
# file's last line is checked for.
arranger_and_files_rows_ran=
# shellcheck source=native-gate-arranger-and-files.sh
source "$probes/native-gate-arranger-and-files.sh"
if [ -z "$arranger_and_files_rows_ran" ]; then
    echo
    echo "################ FAILED: native-gate-arranger-and-files.sh is missing or did not run to its end"
    failed=1
fi

echo
if [ "$failed" -ne 0 ]; then
    echo "################ native gate: FAILED"
    exit 1
fi
echo "################ native gate: every sequence passed"
