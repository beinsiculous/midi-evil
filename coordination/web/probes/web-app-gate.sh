#!/usr/bin/env bash
# The web gate for the application's own bundles: serves the visitor's bundle scripts/build_wasm.sh
# left in target/web/dist/ and the gate's, which scripts/build_wasm.sh --gate left in
# target/web/dist-gate/, and has web-app-probe.mjs run every row, each in a fresh page, in
# headless Chromium, then headless Firefox. The rows run in eighteen groups, each with a deadline of
# its own in each browser (WEB_APP_GROUP_TIMEOUT_SECONDS, default 300; the matrix group, whose
# R-12 walks every stop of the sound library's synth sounds there and back,
# WEB_APP_MATRIX_TIMEOUT_SECONDS, default 420; the lanes group, two of whose rows hold keys on a
# lane of twenty thousand points, WEB_APP_LANES_TIMEOUT_SECONDS, default 600; the mixer group, one
# of whose rows walks every stop of the view, WEB_APP_MIXER_TIMEOUT_SECONDS, default 600; the keyboard
# group, which listens to every row, WEB_APP_KEYBOARD_TIMEOUT_SECONDS, default 1200, and the pads
# group, which does too and walks three pages, WEB_APP_PADS_TIMEOUT_SECONDS, default 1800; the synth
# group, which does too and walks five, WEB_APP_SYNTH_TIMEOUT_SECONDS, default 1800; the absence
# group, one of whose rows walks every stop of five views, WEB_APP_ABSENCE_TIMEOUT_SECONDS, default 1200; the playing group,
# which listens to whole songs,
# WEB_APP_PLAYING_TIMEOUT_SECONDS, default 900; the midi group, which records takes,
# WEB_APP_MIDI_TIMEOUT_SECONDS, default 1200; the worker group, which renders the longest songs the
# browser renders, WEB_APP_WORKER_TIMEOUT_SECONDS, default 2400; the files group,
# WEB_APP_FILES_TIMEOUT_SECONDS, default 1700, twice what its rows took in Firefox; the recover
# group, which drafts recordings at the browser's limit, WEB_APP_RECOVER_TIMEOUT_SECONDS, default
# 1500; the zip group, which makes zips of 3 GiB, WEB_APP_ZIP_TIMEOUT_SECONDS, default 7200; the
# sounds group, which loads files at the browser's limit and renders songs at the estimate's
# bound, WEB_APP_SOUNDS_TIMEOUT_SECONDS, default 3600, over twice the 1554 s its rows took in
# Firefox; the site
# group, two of whose rows wait out the page's own minute-long deadline,
# WEB_APP_SITE_TIMEOUT_SECONDS, default 1200; the page group, one of whose rows reads the whole
# description at eleven sizes, WEB_APP_PAGE_TIMEOUT_SECONDS, default 600), and a group that runs out
# says its name:
#   keys-and-bridge  the keys, the bridge, the focus boundary and the text entry, from the
#                    application's own default project, on the visitor's bundle;
#   matrix           the native gate's W0 and R rows in the browser, each from the fixture its
#                    native row opens, on the gate's bundle;
#   lanes            the automation lanes: the native gate's lane rows, the buttons under the
#                    lane pressed with no chord, the mixer lane chosen by keys, each list the
#                    lane's controls open closed by Escape and by a choice, undo, and keys
#                    held on a lane of twenty thousand points with its frames timed, on the
#                    gate's bundle;
#   mixer            the Mixer view: the native gate's Mixer rows, every stop of the view named and
#                    no two alike, each kind of list closed by Escape and by a choice, the last
#                    render's levels after the song is heard, and the bars that move while it
#                    plays, held against what is heard, on the gate's bundle. It plays
#                    through the tap, so a browser with no audio server refuses it;
#   keyboard         the Keyboard view, played live through the page's audio worklet: letters, the
#                    octave, the bend, the pads and the knob, a MIDI device and a letter on one
#                    pitch, Escape, another track, a take of letters, every stop named; each way
#                    the worklet fails to start or stops, and Retry; the sound while the page is
#                    held, while the browser keeps it off and over twenty visits; and patches given
#                    through Load files…, read, late, too large and at the limit. On the gate's
#                    bundle, each row judged by the pitch the tap hears; a browser with no audio
#                    server refuses it;
#   pads             the Pads view, played live through the same worklet: the cursor, the letters, a
#                    roll in a take, in the next one and in a project saved meanwhile, each command
#                    and its undo, a pad retuned while it sounds, every stop named; and its files: a
#                    sound loaded, a bank opened, too large, answered late or over an edit, saved
#                    and linked, saved under a name other tracks use, and a kit not loaded. On the
#                    gate's bundle; a browser with no audio server refuses it;
#   synth            the Synth view, heard through the same worklet: an edit, which sends none of
#                    the patch's samples, adding and removing, Compare, Reset and its undo, every
#                    stop of five pages named; sounds loaded into an oscillator and a key zone, to
#                    past what a draft may hold; a patch saved, given to its track and opened again;
#                    a section resampled, refused for its length and answered late; and no
#                    microphone. On the gate's bundle; a browser with no audio server refuses it;
#   surfaces         the native gate's sequences for the instrument list, the Song view, the roll's
#                    toolbar, the track panel and the windows, the same way, and a track
#                    chosen in the rack;
#   absence          what the browser build leaves out is not there, on the visitor's bundle;
#   page             the page's own text, its layout, and the visitor's bundle ignoring the gate's
#                    query and lacking its marker;
#   playing          Play heard: what the audio tap hears and what the transport says, from the
#                    gate's fixtures, on the gate's bundle. The tap passes everything on at no
#                    volume, since headless Firefox plays through the machine's audio server;
#   midi             the MIDI input and a take: every state of access, of the list and of an
#                    opening, through a stand-in for the browser's MIDI that the probe installs
#                    before the page's scripts, and one take through the machine's own MIDI
#                    Through port, which loops back to the browser alone — not run, in a
#                    "NOT RUN" line of its own, on a machine with no such port, and refused,
#                    not failed, if anything of the machine's is subscribed to it. Like the
#                    playing group it listens through the tap, so a browser with no audio
#                    server refuses it;
#   worker           the render in its worker: the longest render admitted and every frame from
#                    Play to its sound, a cancel during the render and during the hand-over, Stop
#                    as the answer arrives, takes over a long render and a failed one, each way a
#                    worker fails — its files refused or of another release by the gate's server
#                    below, a panic, a worker that never starts, memory exhausted — a missing
#                    source, a large file and a large project, the recovery draft, and twenty
#                    renders that leave nothing behind;
#   files            New, Open, Save and Save As: files given through Playwright's chooser, saves
#                    read back from downloads and from the origin's private file system, where
#                    the gate's bundle writes in place of the save picker no driver reaches, each
#                    question by keyboard, leaving the page, and the frames of a save. A row only
#                    one browser has the means for says "NOT RUN" in the other. It plays and
#                    records through the tap and the MIDI stand-in, so a browser with no audio
#                    server refuses it too;
#   recover          Recover rhythm from WAV: recordings given through the chooser and, made by
#                    the row's script as a Blob, through the gate's stand-in for it, drafted in a
#                    worker that reads the file itself, refused by the page and by the worker,
#                    cancelled, read short, late or past the picked size, one operation at a
#                    time, adopted unsaved through the question, and drafted at the limit;
#   zip              Track stems… and Arrangement parts…: each one zip written by its worker into
#                    a file of the origin's private file system, read back by the row's own
#                    reader and by unzip against the entries the native test tracks; refused
#                    before a place at each of its bounds and after it by the worker and by a
#                    full or absent store; stopped; and its private file removed, kept for a
#                    download's hour, and swept at start;
#   sounds           Load files… and the sound library: patches and kits given through
#                    Playwright's chooser, several at once, inspected in a worker each and held
#                    for the visit; refused by name, size and count, unread; replaced, forgotten,
#                    kept across documents and never remembered; satisfying a reference by its
#                    last component; changed, longer and removed under a render; and cancelled
#                    during an inspection;
#   site             the site's page, /midi-evil/play/, from the site's built dist/ served at the
#                    root of an origin of its own: the visitor's bundle as the site keeps it, in its
#                    own versioned directory, under the site's banner and footer — the nine steps,
#                    in and out past the site's navigation, a start that fails for each reason and
#                    one held past the page's deadline, the notes without the application, leaving
#                    unsaved work by a site link, the page at a phone's width and the site's text
#                    sizes, Play heard with its worker from the bundle's directory, and the gate's
#                    queries and markers absent. Beside the page, at /midi-evil/play/, the server
#                    answers every file of the bundle as another release's, so a worker started
#                    from beside the page rather than from the bundle is heard to be wrong.
# A part of it can be run alone while a row is being worked on: WEB_APP_ONLY_GROUPS names the
# groups to run (WEB_APP_ONLY_GROUPS="files worker") and WEB_APP_ONLY_BROWSERS the browsers, and
# each control then runs only with the group whose row it is run on; with one group named,
# WEB_APP_ONLY_ROWS narrows it to the rows it names, by spaces or commas
# (WEB_APP_ONLY_ROWS="export-midi render-wav"), and each control then runs only when its row is
# among them; rows named with no group, or more than one, are refused. A part that holds says
# "PART ONLY, and so not the gate" and never the gate's own last line: every row leans on what
# the other groups hold, so only the whole run judges a change.
# WEB_APP_QUICK=yes runs the same groups without the rows marked heavy, which render at the
# browser's limits, and without the negative controls, which show that a row can still fail: for
# a change to what many rows lean on, while it is being worked on. It says QUICK, never the gate's
# own last line, and is refused with WEB_APP_ONLY_ROWS, whose rows run with their controls.
# Then one hundred and eighty-eight negative controls, in both browsers, each run on the row that shows it and each
# of which must fail for the reason it exists to show:
#   live-never-written  the live region ignores every write, so no row hears anything;
#   current-stale       the current element keeps its first text, so the focused canvas is
#                       described by a control it is no longer on;
#   binds-not-bound     the page turns Control+O, a chord the browser keeps, into the
#                       application's Save, cancelling the browser's own meaning of it;
#   body-scrolled       the page's body, and not its document, scrolls by twelve pixels under a key,
#                       so the row that says the page never scrolls fails;
#   shows-desktop       the gate's bundle drawing what the desktop draws, on which the absence
#                       walk must find the side panel's edge, and the Samples page's the microphone;
#   play-never-pressed  the page keeps Space from the application, so Play is never pressed and
#                       the row that expects sound hears nothing;
#   midi-sends-nothing  the MIDI stand-in's inputs send nothing, so the take row's take is
#                       empty;
#   render-in-place     the render back on the page's thread, so the longest render's frame
#                       bound fails;
#   hand-over-in-one-copy
#                       its sound handed over in one copy, so the same bound fails: the row sees
#                       the hand-over and not only the render;
#   sound-in-application-memory
#                       each sound copied into the application's memory before it is handed
#                       over, so twenty renders' memory margin fails;
#   worker-swallows-its-trap
#                       a worker script that says nothing of a trap, so the forced abort's
#                       sentence is never said;
#   hand-over-ignores-stop
#                       a hand-over a stop does not end, so the row that stops it hears sound;
#   take-clock-at-the-press
#                       a take whose clock starts at Record, so the take row's note is written
#                       late;
#   device-watch-during-hand-over
#                       the device watch looking while a sound is handed over, so a hand-over
#                       longer than its patience is given up before it sounds;
#   marks-saved-without-comparing
#                       a completed save marks the document saved whatever was edited since, so
#                       Save As with an edit during its write leaves no unsaved work;
#   snapshot-replaces-the-live-project
#                       a completed save puts back the project as it was saved, so that edit is
#                       lost;
#   question-takes-no-focus
#                       a question that does not take the focus, so No is not where Open over an
#                       edit leaves it;
#   question-lets-commands-through
#                       a question that lets the application's commands run behind it, so undo
#                       changes the project;
#   body-from-the-live-project
#                       a save that writes the project as it is when its place is chosen, so an
#                       edit made meanwhile is written;
#   adopts-without-looking-again
#                       an Open that adopts what it read without looking at the work again, so
#                       an edit made during the read is discarded unasked;
#   import-adopts-without-looking-again
#                       the same, for an Import;
#   export-marks-saved  a made file's end marks the document saved, so an export of unsaved
#                       work leaves none;
#   export-on-the-page  a file made in the command's own frame, so the largest export's frame
#                       bound fails;
#   wav-through-memory  a WAV whose sound the worker answers as channels and the application
#                       makes into bytes, so the application's memory grows by the file;
#   blob-kept           a made file's Blob kept after its command ends, so one is still held;
#   written-without-comparing
#                       a made file written over its place without comparing it with what it
#                       held when it was chosen, so a file changed meanwhile is overwritten
#                       unasked;
#   leaves-without-asking
#                       a page that does not ask before it is left while a file is made;
#   made-over-the-project
#                       a made file's place asked for as any other, so an export chosen over
#                       the open project's own file replaces it;
#   draft-adopts-saved  an adopted draft marked saved, so the page does not ask before it is
#                       left;
#   draft-adopts-without-asking
#                       an adopted draft replacing unsaved work unasked;
#   draft-through-memory
#                       the recording read into the application's memory and posted as bytes, so
#                       the clicks at the limit grow the application's memory by the recording;
#   draft-not-cancelled a cancel that leaves the draft's worker running;
#   draft-read-unbounded
#                       a worker that reads the whole file whatever size it was picked at, so a
#                       grown file's read says more than the picked size and a byte;
#   draft-limits-unheld a worker given no limits, so a recording over the frames is drafted;
#   the zip group's thirty-two, each named beside the failure it must show where it is run
#                       below;
#   reference-compared-whole
#                       a reference satisfied only by a file named as the whole of it, so one
#                       loaded lead.json serves no folder's reference;
#   reference-split-on-slash-alone
#                       a reference's last component taken after its last / alone, so a
#                       reference written with \ is never satisfied and its track is not heard;
#   loaded-emptied-at-adoption
#                       the loaded files let go when a document is adopted, so New leaves none;
#   reference-rewritten-where-satisfied
#                       an assignment that writes the bare name over a reference the file
#                       already satisfied, so the saved project no longer names its folder;
#   inspection-not-ended-at-cancel
#                       a cancel that leaves the inspection's worker running;
#   refused-files-kept  files refused at the pick kept held, so a pick of too many holds them;
#   forgetting-keeps-the-file
#                       Forget library entry that keeps the loaded file held;
#   chooser-is-an-operation
#                       Load files… an operation from its button, so a chooser left open
#                       refuses Play;
#   storage-written     the library's user sounds written to the browser's storage, so a
#                       reload's storage holds the loaded file's entry;
#   crc-not-compared    a worker that parses a loaded file without comparing its CRC-32, so a
#                       file rewritten at its own length plays;
#   files-sizes-ignored, file-counted-once and posted-file-left-out
#                       an estimate that charges no loaded file, each posted file once however
#                       many instruments parse it, or each only for the instruments parsing it,
#                       so two patches together over the worker's bound are played;
#   tails-uncharged     an estimate that reads no loaded file's tail, so a track more of a
#                       patch with a long release than the estimate admits is played;
#   tail-from-the-stored-envelope
#                       an inspection that answers a patch's tail as its stored release alone,
#                       so a track more than the estimate admits of a patch whose release a
#                       route raises and whose delay rings a minute is played;
#   kept-voices-unbounded
#                       a render that keeps every voice it meets whatever its bytes, so a track
#                       of 128 voices, each of fifty seconds' release and none alike, peaks
#                       over its estimate;
#   progress-unsaid     a worker that never says how far its render has got, so the sentence said
#                       during a long one counts no tracks;
#   work-uncounted      no laid-out work counted, so a part an event over the ceiling is played;
#   work-term-left-out  the work bounded but left out of the estimate, so work at the ceiling
#                       beside a song at the minutes' limit is played;
#   archive-counted-without-tails
#                       a zip's archive counted without its stems' tails, so stems whose tails
#                       pass the zip's size are begun;
#   assigned-to-the-selected
#                       a load's first file assigned to the track selected when the load ends,
#                       so a track selected during the inspections is changed;
#   pick-inspected-in-one-request
#                       an inspection's worker given every file the page holds, so a pick of
#                       sixty-four files, eight at the limit, is read whole into one worker;
#   bytes-read-on-the-page
#                       each inspected file read into the application's memory and kept, so the
#                       page grows by a kit at the limit;
#   copy-kept-per-play  every file a render is given read into the application's memory and kept,
#                       so twenty Plays of a kit at the limit climb by a kit each;
#   aliases-are-choices every reference a loaded file satisfies a choice of its own, so Next from
#                       a track naming a/lead.json stays on the lead its b/lead.json names;
#   waiting-requests-files-let-go
#                       a file forgotten while a request waiting to start sends it let go at once,
#                       so a WAV waiting for its place cannot read it;
#   zip-files-taken-once-begun
#                       a zip's files looked for only once its store is open, so a kit forgotten
#                       while the store opens is gone when the zip posts its request;
#   export-gathers-every-instrument
#                       a MIDI export sent every instrument's file, kits among them, so two kits
#                       at the limit loaded beside it make it too much;
#   gathered-by-mute-alone
#                       a render of a range sent every unmuted track's file, so a file only a
#                       track after the section plays, removed from the disk, fails the section;
#   worker-from-the-page
#                       the site's page with its bundle's address withheld from the workstation,
#                       which starts its worker from beside the page, where another release is;
#   failed-state-shown  the site's page with the canvas never hidden, so a failed start leaves the
#                       editor showing;
#   gate-bundle-served  the site's page given the gate's bundle in place of the visitor's, so the
#                       gate's queries are obeyed and its markers found;
#   lane-passed-by-tab  the page turns a Tab from the lane's kind list into a Shift+Tab, so Tab
#                       never reaches the lane;
#   buttons-heard-as-nothing
#                       the live region ignores a write while a button under the lane is
#                       current, so a pressed button is heard saying nothing;
#   lane-delete-swallowed
#                       the page keeps Delete from the application while a lane is current, so
#                       the lane's Delete takes nothing, on its own row and on R-4's;
#   lane-names-unwritten
#                       the live region ignores a write that names the mixer lane, so its value
#                       changes are not heard;
#   held-name-written   the page writes the current element again on each repeat of a held
#                       Right, so a name is heard while the key is held;
#   frames-held-by-the-nudge
#                       the page holds its thread for 120 ms on each repeat of a held Up, so the
#                       held nudge's slowest twentieth fails the frame bound and its longest
#                       frame twice it;
#   undo-unheard        the live region ignores a write that says an edit was undone;
#   fader-page-keys-swallowed
#                       the page keeps Page Up and Page Down from a focused fader, so it does not
#                       move ten steps;
#   description-keys-let-through
#                       the page lets a key it scrolls the description by go on to the editor, so
#                       the fader moves as well;
#   typed-value-swallowed
#                       the page keeps the digits typed from the fader's field, so its value
#                       stays;
#   mixer-sentences-unwritten
#                       the live region ignores what the Mixer's mute, channel and insert commands
#                       say;
#   channels-named-alike
#                       the current element without the channel's number, so the two tracks of one
#                       name give the walk two stops named alike;
#   bars-painted-empty  every bar of the Mixer is painted empty, whatever it is asked to show;
#   bars-kept-after-stop
#                       a bar goes on painting the last width it had for four frames, so the first
#                       frames after Stop still show it;
#   bars-read-slowly    each reading of the meters takes twice a frame's bound;
#   escape-swallowed-in-a-list
#                       the page keeps Escape from an open list, which then stays open;
#   letters-swallowed   the page keeps the letters A to G from the application, so a chord is not heard and a take
#                       of letters is empty;
#   letters-switch-swallowed
#                       the page keeps Space from the letters' switch, the Keyboard's or the Pads', so a letter is heard with it off;
#   octave-keys-swallowed
#                       the page keeps Z and X from the application, so the letters stay where they were and two pads are not struck;
#   bend-center-swallowed
#                       the page keeps Enter from Center, so a bent note stays bent;
#   pad-keys-swallowed  the page keeps Home from a pad's axis, so the sound stays as bright;
#   escape-swallowed-in-the-keyboard
#                       the page keeps Escape from the application, so what the pedal holds sounds on;
#   apostrophe-taken    the page cancels the apostrophe's own meaning, which the browser is to keep;
#   live-sound-through-the-page
#                       the live sound kept on by the page's own thread, a tenth of a second at a time, so it stops
#                       while the page is held;
#   retry-swallowed     the page keeps Enter from Retry, so the sound never comes up;
#   failed-script-kept  a registration of the live sound's script that failed answered again to the next, so Retry
#                       fails as the first start did;
#   start-never-given-up
#                       the ten seconds a start is given never run out, so a worklet that never answers is waited
#                       for without a word;
#   late-registration-refused
#                       a script that registers late refused, so Retry, which waits for it, fails;
#   release-unread      the release a worklet says it is rewritten as the page's own, so another's plays;
#   track-choice-swallowed
#                       the page keeps Enter from the Low track in the sound bar's list, so what plays is the Lead,
#                       or the patch loaded into it;
#   sustain-swallowed   the page keeps Space from Sustain, so a letter let go once the sound is up ends;
#   live-sound-made-twice
#                       every node of the live sound is made with a second beside it, so two processors run;
#   midi-key-ends-with-the-letter
#                       the MIDI key let go with the letter, so the pitch both held ends with the first;
#   escape-strikes-again
#                       the page lets go of A and strikes it again after Escape, so it sounds while it is held;
#   second-sound-unsent
#                       no sound but the first is sent to the worklet, so another track's is never taken up;
#   press-any-key-unwritten
#                       the live region ignores what a MIDI key says while the sound is off;
#   select-a-synth-unwritten
#                       the live region ignores what the view says of a drum track;
#   octaves-named-alike
#                       the current element calls both octave buttons by one name;
#   file-reads-never-end
#                       a file read on the page's thread never ends, so a loaded patch is never taken up;
#   too-large-unwritten
#                       the live region ignores that a sound is too large, or has no room, to play from the keyboard;
#   frames-held-by-a-read
#                       the page's thread held for 800 ms as a file it read arrives, so a frame is over the bound;
#   sample-limit-unheld the most samples a sound may have not held, so an edit over it is taken up;
#   leaving-unsaid      the application not told that the page was left, so its Sustain stays on;
#   lift-unheard        the page is not told that a finger lifts, so its sound stays suspended;
#   one-finger-only     the page is told of the first finger alone, on the Pads and on the Keyboard, a control each;
#   turning-unheard     the editor is not told that the window changed size;
#   pads-arrows-swallowed
#                       the page keeps Right from the pads, so their cursor stays where it was;
#   repeat-switch-swallowed
#                       the page keeps Space from Repeat held pads, so a pad held is struck once;
#   pad-sentences-unwritten
#                       the live region ignores what a pad's commands say;
#   pad-undo-swallowed  the page keeps Enter from Undo sample edit, so a cleared pad stays empty;
#   saves-write-nothing
#                       what a save writes never reaches its file;
#   late-repeats-taken-for-new
#                       a repeat the worklet tells of late is told as struck now, in the take under way;
#   audio-clock-behind  the audio's clock is read half a second late, so the last strikes of a roll are not yet due;
#   strikes-wait-for-the-bank
#                       a strike waits four seconds for the bank sent before it;
#   crop-strikes-again  the page lets go of Z and strikes it again after Enter on Crop, so it sounds while it is held;
#   silence-with-each-change
#                       the pads are silenced with every change of the bank, so a pad retuned stops sounding;
#   pad-buttons-named-alike
#                       the current element calls New bank and Lab kit by one name;
#   synth-buttons-named-alike
#                       Osc B's level said as Osc A's, so two stops of the Synth view have one name;
#   synth-sentences-unwritten
#                       what is said of an addition is not written, so adding an LFO says nothing;
#   compare-swallowed   the page keeps Enter from Compare, so nothing is compared;
#   undo-reset-swallowed
#                       the page keeps Enter from Undo reset, so a reset stays;
#   drafts-samples-uncounted
#                       a draft may hold any amount of samples, so the third long sound is taken;
#   section-let-go-untaken
#                       a rendered section's sound let go before it is taken, so there is none to put
#                       in the patch;
#   section-length-judged-once-rendered
#                       a section's length judged only once it is rendered, so one too long is
#                       rendered first;
#   pads-sound-uncounted
#                       a pad's sound is loaded whatever room the bank has for it;
#   bank-limits-skipped
#                       a bank is read whatever its bytes and samples;
#   put-in-whatever-bank-is-shown
#                       a bank read late is put in the place of the one begun meanwhile;
#   put-without-looking-again
#                       a sound read for a pad edited meanwhile is put there unasked;
#   bank-linked-to-the-selected
#                       a saved bank is linked to the track selected when it ends;
#   bank-replaced-without-asking
#                       an unsaved bank is replaced without the question;
#   another-tracks-bank-shown
#                       a track whose kit is not loaded is shown the bank before it;
#   kit-replaced-for-others-unasked
#                       a bank is saved over other tracks' kit without the question;
#   live-worklet-from-the-page
#                       the same as worker-from-the-page, for the live sound's script.
# The first three and body-scrolled are copies of the visitor's bundle with one line put into the
# page,
# play-never-pressed, the lanes' seven, the Mixer's six, the Keyboard's, all but sample-limit-unheld and leaving-unsaid, and the Pads' first eleven, lift-unheard, one-finger-only and turning-unheard copies of the
# gate's bundle with one line put into the page,
# midi-sends-nothing the gate's bundle with the stand-in told to send nothing,
# worker-swallows-its-trap a copy of the gate's bundle with one line taken out of its worker script,
# and the rest the gate's bundle with a setting of its query, the files' controls each by
# `files-control=` and its name and the drafts' by `draft-control=` and theirs, and the site's
# three the site's page with the change web-app-site-rows.mjs makes before its scripts run. The gate
# refuses to start, as a tooling failure, without a gate bundle whose wasm carries the marker
# only the gate's build compiles in, carries the digest of the fixture set it was built from and
# that digest is the tracked files' own, and whose page is the page in the source tree; without
# the render worker's three files in each bundle — its script, which must be the tracked
# crates/evil-web/worker.js but for its stamp, its glue and its module — with the gate's worker
# carrying the worker's gate marker and the visitor's not; and unless every wasm of both bundles
# carries the build identity of this tree (scripts/build_identity.sh): a missing
# or stale gate bundle is not a row's failure, and the two gates never test different projects
# under one row. The site group refuses to start, the same way, unless the site's built dist/
# holds /midi-evil/play/ naming a bundle whose files are those the site recorded for it, whose
# wasm carry this tree's build identity and neither of the gate's markers, and whose worker
# script is the tracked one stamped with it: a fix not synced into the site and built cannot
# pass. Exit status 0 means every row held in both browsers
# and all three hundred and seventy-six controls (one hundred and eighty-eight in each browser) failed as they must.
#
# The server serves the gate's bundle as it is, but for two switches a row of the worker group
# throws through its control path: /__gate/refuse?name=FILE refuses that file of the gate's
# bundle, and of a control's copy of it, with a 404 until /__gate/refuse clears it, and /__gate/release?which=script serves the
# worker script stamped with another release than its module, or which=both serves the script
# and the module both of another release than the page's, until /__gate/release clears it; which=live-script and
# which=live-module do the same to the live sound's script and to its module, for the keyboard
# group.
#
#   coordination/web/probes/web-app-gate.sh > web-app-gate-transcript.txt
#
# It builds nothing. The bundle is served from a copy, on 127.0.0.1 with python3's http.server, on
# a port the server binds itself, with .wasm served as application/wasm, and the server is
# stopped however the script ends. Each group, in each browser, runs under its own watchdog of
# the deadline its group has above; no row's own deadline may be more than half of
# the deadline it runs under, which the probe checks before it starts. A browser with no audio server to play
# to refuses the playing group, which is the tooling's failure, not the application's. Playwright comes from the working set's
# insiculous_web/node_modules beside the repository's main checkout (PLAYWRIGHT_FROM names
# another package.json) and needs Node 24 (NODE overrides the node it finds). The site group's
# page is that checkout's built dist/ (MIDI_EVIL_SITE names another checkout of the site). A missing Node,
# Playwright or browser is the tooling's failure: exit status 2, the application not judged.
set -euo pipefail

probes=$(cd "$(dirname "$0")" && pwd)
repository=$(cd "$probes/../../.." && pwd)
bundle=${MIDI_EVIL_WEB_BUNDLE:-$repository/target/web/dist}
gate_bundle=${MIDI_EVIL_WEB_GATE_BUNDLE:-$repository/target/web/dist-gate}
main_checkout=$(git -C "$repository" worktree list --porcelain | sed -n '1s/^worktree //p')
export PLAYWRIGHT_FROM=${PLAYWRIGHT_FROM:-$main_checkout/../insiculous_web/package.json}
site=${MIDI_EVIL_SITE:-$main_checkout/../insiculous_web}
# shellcheck source=../../../scripts/lib/gate-markers.sh
source "$repository/scripts/lib/gate-markers.sh"

find_node() {
    local candidate
    for candidate in "${NODE:-}" "$(command -v node || true)" "$HOME"/.nvm/versions/node/v24.*/bin/node; do
        if [ -n "$candidate" ] && [ -x "$candidate" ] && "$candidate" --version | grep -q '^v24\.'; then
            echo "$candidate"
            return
        fi
    done
}

if [ ! -f "$bundle/index.html" ] || [ ! -f "$bundle/evil_web_bg.wasm" ] || [ ! -f "$bundle/evil_web.js" ]; then
    echo "web-app-gate: the tooling failed: no built bundle at '$bundle'; run scripts/build_wasm.sh" >&2
    exit 2
fi
# Each marker's one home is the gate's module and the worker's entry; they are read from there,
# never written out again.
if ! gate_markers_read "$repository"; then
    echo "web-app-gate: the tooling failed: the gate's markers could not be read" >&2
    exit 2
fi
marker=$gate_marker
worker_marker=$worker_gate_marker
for built in "$bundle" "$gate_bundle"; do
    for file in worker.js evil_render_worker.js evil_render_worker_bg.wasm live-worklet.js evil_live_worklet.wasm; do
        if [ ! -f "$built/$file" ]; then
            echo "web-app-gate: refuses to start: the bundle at '$built' has no $file; run scripts/build_wasm.sh and scripts/build_wasm.sh --gate" >&2
            exit 2
        fi
    done
done
if ! grep -a -q -F -- "$worker_marker" "$gate_bundle/evil_render_worker_bg.wasm"; then
    echo "web-app-gate: refuses to start: the gate bundle's worker does not carry the worker's gate marker; run scripts/build_wasm.sh --gate" >&2
    exit 2
fi
if grep -a -q -F -- "$worker_marker" "$bundle/evil_render_worker_bg.wasm"; then
    echo "web-app-gate: refuses to start: the visitor's worker carries the gate's requests; run scripts/build_wasm.sh" >&2
    exit 2
fi
if [ ! -f "$gate_bundle/evil_web_bg.wasm" ] || ! grep -a -q -F -- "$marker" "$gate_bundle/evil_web_bg.wasm"; then
    echo "web-app-gate: refuses to start: no gate bundle carrying the gate's marker at '$gate_bundle'; run scripts/build_wasm.sh --gate" >&2
    exit 2
fi
# The same digest gate.rs compiles in: a 64-bit FNV-1a over each fixture's name and text, in the
# order of their names, each followed by a zero byte.
fixtures_digest=$(python3 - "$probes/fixtures" <<'PYTHON'
import pathlib, sys

hash = 0xCBF29CE484222325
for path in sorted(pathlib.Path(sys.argv[1]).glob("*.evil"), key=lambda path: path.stem):
    for part in (path.stem.encode(), path.read_bytes()):
        for byte in part + b"\0":
            hash = ((hash ^ byte) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
print(f"{hash:016x}")
PYTHON
)
if ! grep -a -q -F -- "$fixtures_digest" "$gate_bundle/evil_web_bg.wasm"; then
    echo "web-app-gate: refuses to start: the gate bundle was not built from the tracked fixtures (digest $fixtures_digest); run scripts/build_wasm.sh --gate" >&2
    exit 2
fi
# Both bundles must be built from this tree: a gate bundle left from an older one would run the
# matrix on code the visitor's bundle no longer has.
build_identity=$("$repository/scripts/build_identity.sh")
for built in "$bundle" "$gate_bundle"; do
    for wasm in evil_web_bg.wasm evil_render_worker_bg.wasm evil_live_worklet.wasm; do
        if ! grep -a -q -F -- "$build_identity" "$built/$wasm"; then
            echo "web-app-gate: refuses to start: the $wasm at '$built' was not built from this tree ($build_identity); run scripts/build_wasm.sh and scripts/build_wasm.sh --gate" >&2
            exit 2
        fi
    done
    for script in worker.js live-worklet.js; do
        if ! sed "s/$build_identity/midi-evil-build-unstamped/" "$built/$script" | cmp -s - "$repository/crates/evil-web/$script"; then
            echo "web-app-gate: refuses to start: the $script at '$built' is not crates/evil-web/$script stamped with this tree's identity; run scripts/build_wasm.sh and scripts/build_wasm.sh --gate" >&2
            exit 2
        fi
    done
done
if ! cmp -s "$gate_bundle/index.html" "$repository/crates/evil-web/index.html"; then
    echo "web-app-gate: refuses to start: the gate bundle's page is not crates/evil-web/index.html, so the bundle is stale; run scripts/build_wasm.sh --gate" >&2
    exit 2
fi
node=$(find_node)
if [ -z "$node" ]; then
    echo "web-app-gate: the tooling failed: no Node 24 found; set NODE" >&2
    exit 2
fi

# Every browser's profile, Firefox's private file system in it, under target/: the machine's
# temporary directory is memory, and a zip row writes gibibytes there. Each run has a directory of
# its own, since it deletes it as it ends and another run in this checkout may still be serving
# its bundle from there.
mkdir -p -- "$repository/target/web-files"
TMPDIR=$(mktemp -d -- "$repository/target/web-files/run-XXXXXX")
export TMPDIR
runtime=$(mktemp -d)
server=
site_server=
stop_server() {
    local running
    for running in "$server" "$site_server"; do
        if [ -n "$running" ]; then
            kill "$running" 2> /dev/null || true
            wait "$running" 2> /dev/null || true
        fi
    done
    rm -rf -- "$runtime" "$TMPDIR"
}
trap stop_server EXIT

cp -r -- "$bundle" "$runtime/bundle"
cp -r -- "$gate_bundle" "$runtime/gate"
# A control is a bundle — the visitor's, unless a third argument names another — with one line
# put into its page just before the module script, so the line runs before the application
# starts.
control() {
    local name=$1 line=$2 from=${3:-bundle}
    cp -r -- "$runtime/$from" "$runtime/$name"
    python3 - "$runtime/$name/index.html" "$line" <<'PYTHON'
import sys

path, line = sys.argv[1], sys.argv[2]
page = open(path).read()
marker = '<script type="module">'
assert page.count(marker) == 1, f"{path} must hold exactly one module script"
open(path, "w").write(page.replace(marker, line + "\n" + marker))
PYTHON
}
control live-never-written '<script>Object.defineProperty(document.getElementById("midi-evil-live"), "textContent", { get() { return ""; }, set() {} });</script>'
control current-stale '<script>(() => { const current = document.getElementById("midi-evil-current"); const descriptor = Object.getOwnPropertyDescriptor(Node.prototype, "textContent"); let writes = 0; Object.defineProperty(current, "textContent", { get() { return descriptor.get.call(current); }, set(text) { if (writes++ === 0) descriptor.set.call(current, text); } }); })();</script>'
control binds-not-bound '<script>window.addEventListener("keydown", (event) => { if (event.ctrlKey && event.key.toLowerCase() === "o") { event.preventDefault(); document.getElementById("midi-evil-canvas").dispatchEvent(new KeyboardEvent("keydown", { key: "s", ctrlKey: true, bubbles: true, cancelable: true })); } }, true);</script>'
control body-scrolled '<div style="flex: none; height: 2000px"></div><script>window.addEventListener("keydown", (event) => { if (event.key === "ArrowDown") document.body.scrollTop = 12; }, true);</script>'
control play-never-pressed '<script>window.addEventListener("keydown", (event) => { if (event.key === " ") event.stopImmediatePropagation(); }, true);</script>' gate
control lane-passed-by-tab '<script>window.addEventListener("keydown", (event) => { if (event.key === "Tab" && !event.shiftKey && event.isTrusted && document.getElementById("midi-evil-current").textContent.startsWith("Automation lane kind")) { event.stopImmediatePropagation(); event.preventDefault(); document.getElementById("midi-evil-canvas").dispatchEvent(new KeyboardEvent("keydown", { key: "Tab", code: "Tab", shiftKey: true, bubbles: true, cancelable: true })); } }, true);</script>' gate
control buttons-heard-as-nothing '<script>(() => { const live = document.getElementById("midi-evil-live"); const descriptor = Object.getOwnPropertyDescriptor(Node.prototype, "textContent"); Object.defineProperty(live, "textContent", { get() { return descriptor.get.call(live); }, set(text) { const current = document.getElementById("midi-evil-current").textContent; if (!/^(Previous point|Next point|Point earlier|Point later|Add point|Delete point), button/.test(current) || /, button/.test(text)) descriptor.set.call(live, text); } }); })();</script>' gate
control lane-delete-swallowed '<script>window.addEventListener("keydown", (event) => { if (event.key === "Delete" && /^(Mixer automation lane|Automation lane), /.test(document.getElementById("midi-evil-current").textContent)) event.stopImmediatePropagation(); }, true);</script>' gate
control lane-names-unwritten '<script>(() => { const live = document.getElementById("midi-evil-live"); const descriptor = Object.getOwnPropertyDescriptor(Node.prototype, "textContent"); Object.defineProperty(live, "textContent", { get() { return descriptor.get.call(live); }, set(text) { if (!String(text).includes("Mixer automation lane")) descriptor.set.call(live, text); } }); })();</script>' gate
control held-name-written '<script>window.addEventListener("keydown", (event) => { if (event.key === "ArrowRight" && event.repeat) document.getElementById("midi-evil-live").textContent = document.getElementById("midi-evil-current").textContent; }, true);</script>' gate
control frames-held-by-the-nudge '<script>window.addEventListener("keydown", (event) => { if (event.key === "ArrowUp" && event.repeat) { const until = performance.now() + 120; while (performance.now() < until) {} } }, true);</script>' gate
control undo-unheard '<script>(() => { const live = document.getElementById("midi-evil-live"); const descriptor = Object.getOwnPropertyDescriptor(Node.prototype, "textContent"); Object.defineProperty(live, "textContent", { get() { return descriptor.get.call(live); }, set(text) { if (!String(text).includes("Undid the last edit.")) descriptor.set.call(live, text); } }); })();</script>' gate
control fader-page-keys-swallowed '<script>window.addEventListener("keydown", (event) => { if (/^Page(Up|Down)$/.test(event.key) && !event.altKey && /, slider/.test(document.getElementById("midi-evil-current").textContent)) event.stopImmediatePropagation(); }, true);</script>' gate
control typed-value-swallowed '<script>window.addEventListener("keydown", (event) => { if (event.key === "6" || event.key === "2") { event.preventDefault(); event.stopImmediatePropagation(); } }, true);</script>' gate
control description-keys-let-through '<script>Event.prototype.stopPropagation = function () {};</script>' gate
control mixer-sentences-unwritten '<script>(() => { const live = document.getElementById("midi-evil-live"); const descriptor = Object.getOwnPropertyDescriptor(Node.prototype, "textContent"); Object.defineProperty(live, "textContent", { get() { return descriptor.get.call(live); }, set(text) { if (!/(muted|channel \d+ of \d+|is now insert|Added|Removed insert)/.test(String(text))) descriptor.set.call(live, text); } }); })();</script>' gate
control channels-named-alike '<script>(() => { const current = document.getElementById("midi-evil-current"); const descriptor = Object.getOwnPropertyDescriptor(Node.prototype, "textContent"); Object.defineProperty(current, "textContent", { get() { return descriptor.get.call(current); }, set(text) { descriptor.set.call(current, String(text).replace(/, channel \d+(?=, (gain|pan|mute|levels|send))/, "")); } }); })();</script>' gate
control escape-swallowed-in-a-list '<script>window.addEventListener("keydown", (event) => { if (event.key === "Escape" && /, toggle button/.test(document.getElementById("midi-evil-current").textContent)) event.stopImmediatePropagation(); }, true);</script>' gate
control letters-swallowed '<script>window.addEventListener("keydown", (event) => { const current = document.getElementById("midi-evil-current").textContent; if (event.key.length === 1 && "asdfg".includes(event.key) && !event.ctrlKey) event.stopImmediatePropagation(); }, true);</script>' gate
control letters-switch-swallowed '<script>window.addEventListener("keydown", (event) => { const current = document.getElementById("midi-evil-current").textContent; if ((event.key === "Enter" || event.key === " ") && current.startsWith("Letter keys play")) event.stopImmediatePropagation(); }, true);</script>' gate
control octave-keys-swallowed '<script>window.addEventListener("keydown", (event) => { const current = document.getElementById("midi-evil-current").textContent; if (event.key === "x" || event.key === "z") event.stopImmediatePropagation(); }, true);</script>' gate
control bend-center-swallowed '<script>window.addEventListener("keydown", (event) => { const current = document.getElementById("midi-evil-current").textContent; if ((event.key === "Enter" || event.key === " ") && current.startsWith("Center pitch bend")) event.stopImmediatePropagation(); }, true);</script>' gate
control pad-keys-swallowed '<script>window.addEventListener("keydown", (event) => { const current = document.getElementById("midi-evil-current").textContent; if (event.key === "Home" && current.startsWith("XY 1 X")) event.stopImmediatePropagation(); }, true);</script>' gate
control escape-swallowed-in-the-keyboard '<script>window.addEventListener("keydown", (event) => { const current = document.getElementById("midi-evil-current").textContent; if (event.key === "Escape") event.stopImmediatePropagation(); }, true);</script>' gate
control apostrophe-taken '<script>window.addEventListener("keydown", (event) => { if (event.key === "\u0027") event.preventDefault(); }, true);</script>' gate
control live-sound-through-the-page '<script>(() => { const connect = AudioNode.prototype.connect; AudioNode.prototype.connect = function (target, ...rest) { if (!(this instanceof AudioWorkletNode) || !(target instanceof AudioDestinationNode)) return connect.call(this, target, ...rest); const { context } = this; const page = context.createGain(); const go = () => { const now = context.currentTime; page.gain.cancelScheduledValues(now); page.gain.setValueAtTime(1, now); page.gain.setValueAtTime(0, now + 0.1); }; go(); setInterval(go, 20); connect.call(this, page); return page.connect(target); }; })();</script>' gate
control retry-swallowed '<script>window.addEventListener("keydown", (event) => { const current = document.getElementById("midi-evil-current").textContent; if ((event.key === "Enter" || event.key === " ") && current.startsWith("Retry instrument")) event.stopImmediatePropagation(); }, true);</script>' gate
control failed-script-kept '<script>(() => { const addModule = AudioWorklet.prototype.addModule; let kept = null; AudioWorklet.prototype.addModule = function (address) { if (!String(address).includes("live-worklet.js")) return addModule.call(this, address); return (kept ??= addModule.call(this, address)); }; })();</script>' gate
control start-never-given-up '<script>(() => { const setTimer = window.setTimeout; window.setTimeout = (callback, milliseconds, ...rest) => milliseconds === 10000 ? 0 : setTimer(callback, milliseconds, ...rest); })();</script>' gate
control late-registration-refused '<script>(() => { let current = AudioWorklet.prototype.addModule; Object.defineProperty(AudioWorklet.prototype, "addModule", { configurable: true, get: () => current, set: (replacement) => { current = function (...given) { const asked = performance.now(); return replacement.apply(this, given).then(() => { if (performance.now() - asked > 10000) throw new Error("the script registered late"); }); }; } }); })();</script>' gate
control release-unread '<script>(() => { let release = ""; const addModule = AudioWorklet.prototype.addModule; AudioWorklet.prototype.addModule = function (address) { if (String(address).includes("live-worklet.js?")) release = String(address).split("?")[1]; return addModule.call(this, address); }; const Native = AudioWorkletNode; window.AudioWorkletNode = class extends Native { constructor(...given) { super(...given); this.port.addEventListener("message", ({ data }) => { if (data?.kind !== "up") return; data.script = release; data.module = new TextEncoder().encode(data.script); }); } }; })();</script>' gate
control track-choice-swallowed '<script>window.addEventListener("keydown", (event) => { const current = document.getElementById("midi-evil-current").textContent; if (event.key === "Enter" && current.startsWith("02   Low")) event.stopImmediatePropagation(); }, true);</script>' gate
control sustain-swallowed '<script>window.addEventListener("keydown", (event) => { const current = document.getElementById("midi-evil-current").textContent; if ((event.key === "Enter" || event.key === " ") && current.startsWith("Sustain")) event.stopImmediatePropagation(); }, true);</script>' gate
control live-sound-made-twice '<script>(() => { const Native = AudioWorkletNode; window.AudioWorkletNode = class extends Native { constructor(context, name, options) { super(context, name, options); if (name === "midi-evil-live") new Native(context, name, options).connect(context.destination); } }; })();</script>' gate
control midi-key-ends-with-the-letter '<script>window.addEventListener("keyup", (event) => { if (event.key === "a") window.midiEvilMidi.send("stand-in-keys", [0x80, 48, 0]); }, true);</script>' gate
control escape-strikes-again '<script>window.addEventListener("keydown", (event) => { if (event.key !== "Escape") return; const canvas = document.getElementById("midi-evil-canvas"); for (const [delay, kind] of [[100, "keyup"], [200, "keydown"]]) setTimeout(() => canvas.dispatchEvent(new KeyboardEvent(kind, { key: "a", code: "KeyA", bubbles: true, cancelable: true })), delay); }, true);</script>' gate
control second-sound-unsent '<script>(() => { const post = MessagePort.prototype.postMessage; let sounds = 0; MessagePort.prototype.postMessage = function (message, ...rest) { if (message?.number === undefined || ++sounds === 1) post.call(this, message, ...rest); }; })();</script>' gate
control press-any-key-unwritten '<script>(() => { const live = document.getElementById("midi-evil-live"); const descriptor = Object.getOwnPropertyDescriptor(Node.prototype, "textContent"); Object.defineProperty(live, "textContent", { get() { return descriptor.get.call(live); }, set(text) { if (!/Press any key to turn the sound on/.test(String(text))) descriptor.set.call(live, text); } }); })();</script>' gate
control select-a-synth-unwritten '<script>(() => { const live = document.getElementById("midi-evil-live"); const descriptor = Object.getOwnPropertyDescriptor(Node.prototype, "textContent"); Object.defineProperty(live, "textContent", { get() { return descriptor.get.call(live); }, set(text) { if (!/Select a synth instrument/.test(String(text))) descriptor.set.call(live, text); } }); })();</script>' gate
control octaves-named-alike '<script>(() => { const current = document.getElementById("midi-evil-current"); const descriptor = Object.getOwnPropertyDescriptor(Node.prototype, "textContent"); Object.defineProperty(current, "textContent", { get() { return descriptor.get.call(current); }, set(text) { descriptor.set.call(current, String(text).replace(/^Octave up,/, "Octave down,")); } }); })();</script>' gate
control file-reads-never-end '<script>Blob.prototype.arrayBuffer = () => new Promise(() => {});</script>' gate
control too-large-unwritten '<script>(() => { const live = document.getElementById("midi-evil-live"); const descriptor = Object.getOwnPropertyDescriptor(Node.prototype, "textContent"); Object.defineProperty(live, "textContent", { get() { return descriptor.get.call(live); }, set(text) { if (!/samples are too large to play|no more memory for this sound/.test(String(text))) descriptor.set.call(live, text); } }); })();</script>' gate
control frames-held-by-a-read '<script>(() => { const read = Blob.prototype.arrayBuffer; Blob.prototype.arrayBuffer = async function () { const bytes = await read.call(this); const until = performance.now() + 800; while (performance.now() < until) {} return bytes; }; })();</script>' gate
control lift-unheard '<script>for (const name of ["touchend", "click"]) window.addEventListener(name, (event) => event.stopImmediatePropagation(), true);</script>' gate
control one-finger-only '<script>for (const name of ["pointerdown", "pointermove", "pointerup"]) window.addEventListener(name, (event) => { if (event.pointerType === "touch" && !event.isPrimary) event.stopImmediatePropagation(); }, true);</script>' gate
control turning-unheard '<script>{ const Heard = window.ResizeObserver; const width = window.innerWidth; window.ResizeObserver = class extends Heard { constructor(tell) { super((...change) => { if (window.innerWidth === width) tell(...change); }); } }; }</script>' gate
control pads-arrows-swallowed '<script>window.addEventListener("keydown", (event) => { const current = document.getElementById("midi-evil-current").textContent; if (event.key === "ArrowRight" && /^Pad \d+, .,/.test(current)) event.stopImmediatePropagation(); }, true);</script>' gate
control repeat-switch-swallowed '<script>window.addEventListener("keydown", (event) => { const current = document.getElementById("midi-evil-current").textContent; if (event.key === " " && current.startsWith("Repeat held pads")) event.stopImmediatePropagation(); }, true);</script>' gate
control pad-sentences-unwritten '<script>(() => { const live = document.getElementById("midi-evil-live"); const descriptor = Object.getOwnPropertyDescriptor(Node.prototype, "textContent"); Object.defineProperty(live, "textContent", { get() { return descriptor.get.call(live); }, set(text) { if (!/(is not trimmed|cropped to|normalized|applied to pad|cleared)/.test(String(text))) descriptor.set.call(live, text); } }); })();</script>' gate
control pad-undo-swallowed '<script>window.addEventListener("keydown", (event) => { const current = document.getElementById("midi-evil-current").textContent; if (event.key === "Enter" && current.startsWith("Undo sample edit")) event.stopImmediatePropagation(); }, true);</script>' gate
control saves-write-nothing '<script>FileSystemWritableFileStream.prototype.write = async () => {};</script>' gate
control late-repeats-taken-for-new '<script>(() => { let take = null; const post = MessagePort.prototype.postMessage; MessagePort.prototype.postMessage = function (message, ...rest) { if (message?.bytes?.[0] === 7) take = message.bytes.slice(-4); return post.call(this, message, ...rest); }; const Native = AudioWorkletNode; window.AudioWorkletNode = class extends Native { constructor(...given) { super(...given); this.port.addEventListener("message", ({ data, isTrusted }) => { if (isTrusted || data?.kind !== "repeats") return; data.bytes.set(take); data.frame = this.context.currentTime * this.context.sampleRate; }); } }; })();</script>' gate
control audio-clock-behind '<script>(() => { const clock = Object.getOwnPropertyDescriptor(BaseAudioContext.prototype, "currentTime"); Object.defineProperty(BaseAudioContext.prototype, "currentTime", { configurable: true, get() { return Math.max(0, clock.get.call(this) - 0.5); } }); })();</script>' gate
control strikes-wait-for-the-bank '<script>(() => { const post = MessagePort.prototype.postMessage; let until = 0; MessagePort.prototype.postMessage = function (message, ...rest) { const now = performance.now(); if (message?.bytes?.[0] === 6) until = now + 4000; if (message?.bytes?.[0] === 7 && now < until) return void setTimeout(() => post.call(this, message, ...rest), until - now); return post.call(this, message, ...rest); }; })();</script>' gate
control crop-strikes-again '<script>window.addEventListener("keydown", (event) => { if (event.key !== "Enter" || !document.getElementById("midi-evil-current").textContent.startsWith("Crop to trim")) return; const canvas = document.getElementById("midi-evil-canvas"); for (const [delay, kind] of [[100, "keyup"], [200, "keydown"]]) setTimeout(() => canvas.dispatchEvent(new KeyboardEvent(kind, { key: "z", code: "KeyZ", bubbles: true, cancelable: true })), delay); }, true);</script>' gate
control silence-with-each-change '<script>(() => { const post = MessagePort.prototype.postMessage; MessagePort.prototype.postMessage = function (message, ...rest) { if (message?.bytes?.[0] === 6) post.call(this, { bytes: new Uint8Array([8]), samples: [] }); return post.call(this, message, ...rest); }; })();</script>' gate
control pad-buttons-named-alike '<script>(() => { const current = document.getElementById("midi-evil-current"); const descriptor = Object.getOwnPropertyDescriptor(Node.prototype, "textContent"); Object.defineProperty(current, "textContent", { get() { return descriptor.get.call(current); }, set(text) { descriptor.set.call(current, String(text).replace(/^Lab kit,/, "New bank,")); } }); })();</script>' gate
control synth-buttons-named-alike '<script>(() => { const current = document.getElementById("midi-evil-current"); const descriptor = Object.getOwnPropertyDescriptor(Node.prototype, "textContent"); Object.defineProperty(current, "textContent", { get() { return descriptor.get.call(current); }, set(text) { descriptor.set.call(current, String(text).replace(/^Osc B level,/, "Osc A level,")); } }); })();</script>' gate
control synth-sentences-unwritten '<script>(() => { const live = document.getElementById("midi-evil-live"); const descriptor = Object.getOwnPropertyDescriptor(Node.prototype, "textContent"); Object.defineProperty(live, "textContent", { get() { return descriptor.get.call(live); }, set(text) { if (!/Added LFO/.test(String(text))) descriptor.set.call(live, text); } }); })();</script>' gate
control compare-swallowed '<script>window.addEventListener("keydown", (event) => { const current = document.getElementById("midi-evil-current").textContent; if (event.key === "Enter" && current.startsWith("Compare")) event.stopImmediatePropagation(); }, true);</script>' gate
control undo-reset-swallowed '<script>window.addEventListener("keydown", (event) => { const current = document.getElementById("midi-evil-current").textContent; if (event.key === "Enter" && current.startsWith("Undo reset")) event.stopImmediatePropagation(); }, true);</script>' gate
# The gate's bundle with the line that says a trap happened taken out of its worker script.
cp -r -- "$runtime/gate" "$runtime/worker-swallows-its-trap"
python3 - "$runtime/worker-swallows-its-trap/worker.js" <<'PYTHON'
import sys

path = sys.argv[1]
script = open(path).read()
said = '    say({ kind: "stopped", panic });\n'
assert script.count(said) == 1, f"{path} must say a trap exactly once"
open(path, "w").write(script.replace(said, ""))
PYTHON
port_file=$runtime/port

python3 - "$runtime" "$port_file" "$build_identity" > "$runtime/server.log" 2>&1 <<'PYTHON' &
import functools, http.server, os, sys, urllib.parse

directory, port_file, identity = sys.argv[1], sys.argv[2], sys.argv[3]
# Another release's identity, as long as this one's, so a module rewritten with it stays whole.
another = identity[: -32] + "".join("0123456789abcdef"[(int(digit, 16) + 1) % 16] for digit in identity[-32:])
switches = {"refuse": "", "release": ""}


class Handler(http.server.SimpleHTTPRequestHandler):
    extensions_map = {
        **http.server.SimpleHTTPRequestHandler.extensions_map,
        ".wasm": "application/wasm",
        ".js": "text/javascript",
        ".mjs": "text/javascript",
    }

    def log_message(self, *arguments):
        pass

    # Nothing is kept by the browser between requests, so a file the server is told to refuse or
    # to serve as another release's is asked for again, as a new release's would be.
    def end_headers(self):
        self.send_header("Cache-Control", "no-store")
        super().end_headers()

    def do_GET(self):
        url = urllib.parse.urlsplit(self.path)
        if url.path.startswith("/__gate/"):
            switch = url.path.removeprefix("/__gate/")
            if switch not in switches:
                self.send_error(404)
                return
            values = urllib.parse.parse_qs(url.query)
            switches[switch] = (values.get("name") or values.get("which") or [""])[0]
            self.send_response(204)
            self.end_headers()
            return
        name = url.path.rsplit("/", 1)[-1]
        # Every directory but the visitor's bundle is the gate's, or a copy of it a control's page is in.
        gates = not url.path.startswith("/bundle/")
        if gates and name == switches["refuse"]:
            self.send_error(404)
            return
        rewritten = gates and (
            (name == "worker.js" and switches["release"] in ("script", "both"))
            or (name == "evil_render_worker_bg.wasm" and switches["release"] == "both")
            or (name == "live-worklet.js" and switches["release"] == "live-script")
            or (name == "evil_live_worklet.wasm" and switches["release"] == "live-module")
        )
        if not rewritten:
            super().do_GET()
            return
        with open(os.path.join(directory, url.path.lstrip("/")), "rb") as served:
            body = served.read().replace(identity.encode(), another.encode())
        self.send_response(200)
        self.send_header("Content-Type", "application/wasm" if name.endswith(".wasm") else "text/javascript")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


server = http.server.ThreadingHTTPServer(
    ("127.0.0.1", 0), functools.partial(Handler, directory=directory)
)
with open(port_file + ".partial", "w") as written:
    written.write(str(server.server_port))
os.rename(port_file + ".partial", port_file)
server.serve_forever()
PYTHON
server=$!

ready=
for _ in $(seq 100); do
    if ! kill -0 "$server" 2> /dev/null; then
        echo "web-app-gate: the tooling failed: the bundle server exited:" >&2
        cat "$runtime/server.log" >&2
        exit 2
    fi
    if [ -f "$port_file" ] && python3 - "$(cat "$port_file")" <<'PYTHON' 2> /dev/null; then
import sys, urllib.request

base = f"http://127.0.0.1:{sys.argv[1]}/bundle/"
page = urllib.request.urlopen(base + "index.html", timeout=2).read().decode()
assert 'id="midi-evil-live"' in page
wasm = urllib.request.urlopen(base + "evil_web_bg.wasm", timeout=5)
assert wasm.headers.get_content_type() == "application/wasm"
PYTHON
        ready=yes
        break
    fi
    sleep 0.1
done
if [ -z "$ready" ]; then
    echo "web-app-gate: the tooling failed: the bundle server did not answer with the bundle within ten seconds" >&2
    cat "$runtime/server.log" >&2
    exit 2
fi
base="http://127.0.0.1:$(cat "$port_file")"
group_timeout=${WEB_APP_GROUP_TIMEOUT_SECONDS:-300}
matrix_timeout=${WEB_APP_MATRIX_TIMEOUT_SECONDS:-420}
lanes_timeout=${WEB_APP_LANES_TIMEOUT_SECONDS:-600}
mixer_timeout=${WEB_APP_MIXER_TIMEOUT_SECONDS:-600}
keyboard_timeout=${WEB_APP_KEYBOARD_TIMEOUT_SECONDS:-1200}
pads_timeout=${WEB_APP_PADS_TIMEOUT_SECONDS:-1800}
synth_timeout=${WEB_APP_SYNTH_TIMEOUT_SECONDS:-1800}
absence_timeout=${WEB_APP_ABSENCE_TIMEOUT_SECONDS:-1200}
playing_timeout=${WEB_APP_PLAYING_TIMEOUT_SECONDS:-900}
midi_timeout=${WEB_APP_MIDI_TIMEOUT_SECONDS:-1200}
worker_timeout=${WEB_APP_WORKER_TIMEOUT_SECONDS:-2400}
files_timeout=${WEB_APP_FILES_TIMEOUT_SECONDS:-1700}
recover_timeout=${WEB_APP_RECOVER_TIMEOUT_SECONDS:-1500}
zip_timeout=${WEB_APP_ZIP_TIMEOUT_SECONDS:-7200}
sounds_timeout=${WEB_APP_SOUNDS_TIMEOUT_SECONDS:-3600}
site_timeout=${WEB_APP_SITE_TIMEOUT_SECONDS:-1200}
page_timeout=${WEB_APP_PAGE_TIMEOUT_SECONDS:-600}
# The deadline of a group, which a control's row runs under too.
seconds_for() {
    case $1 in
        matrix) echo "$matrix_timeout" ;;
        lanes) echo "$lanes_timeout" ;;
        mixer) echo "$mixer_timeout" ;;
        keyboard) echo "$keyboard_timeout" ;;
        pads) echo "$pads_timeout" ;;
        synth) echo "$synth_timeout" ;;
        absence) echo "$absence_timeout" ;;
        playing) echo "$playing_timeout" ;;
        midi) echo "$midi_timeout" ;;
        worker) echo "$worker_timeout" ;;
        files) echo "$files_timeout" ;;
        recover) echo "$recover_timeout" ;;
        zip) echo "$zip_timeout" ;;
        sounds) echo "$sounds_timeout" ;;
        site) echo "$site_timeout" ;;
        page) echo "$page_timeout" ;;
        *) echo "$group_timeout" ;;
    esac
}

# The library's count of factory synth sounds, which rows that say a sound's place read.
synth_sounds=$("$probes/synth-sound-count.sh") || {
    echo "web-app-gate: the tooling failed: the library's count of synth sounds could not be read" >&2
    exit 2
}
# The site's page, when the site group runs: --site-url, once its server answers.
site_flags=()

# The probe holds each row it runs to the deadline it runs under.
probe() {
    local browser=$1 page=$2 seconds=$3
    shift 3
    timeout --signal=TERM --kill-after=15 "$seconds" \
        "$node" "$probes/web-app-probe.mjs" --url "$base/$page/index.html" \
        --gate-url "$base/gate/index.html" --marker "$marker" --worker-marker "$worker_marker" \
        --synth-sounds "$synth_sounds" --group-seconds "$seconds" \
        --browser "$browser" "${site_flags[@]}" "$@"
}

stop_for_tooling() {
    echo "################ TOOLING FAILED: $1"
    echo
    echo "web-app gate: the tooling failed; the application was not judged"
    exit 2
}

every_group="keys-and-bridge matrix lanes mixer keyboard pads synth surfaces absence page playing midi worker files recover zip sounds site"
groups=${WEB_APP_ONLY_GROUPS:-$every_group}
browsers=${WEB_APP_ONLY_BROWSERS:-chromium firefox}
for group in $groups; do
    case " $every_group " in
        *" $group "*) ;;
        *) echo "web-app-gate: WEB_APP_ONLY_GROUPS names no group called '$group' ($every_group)" >&2; exit 2 ;;
    esac
done
for browser in $browsers; do
    case $browser in
        chromium|firefox) ;;
        *) echo "web-app-gate: WEB_APP_ONLY_BROWSERS names no browser called '$browser' (chromium firefox)" >&2; exit 2 ;;
    esac
done
# The rows named, by commas or spaces, as one space between each; a row is one group's, so they
# narrow exactly one group, and a control runs only when its row is among them.
only_rows=$(echo "${WEB_APP_ONLY_ROWS:-}" | tr ',' ' ' | xargs)
if [ -n "$only_rows" ] && [ "$(echo "${WEB_APP_ONLY_GROUPS:-}" | wc -w)" -ne 1 ]; then
    echo "web-app-gate: WEB_APP_ONLY_ROWS narrows one group, and WEB_APP_ONLY_GROUPS names ${WEB_APP_ONLY_GROUPS:-none}" >&2
    exit 2
fi
quick=${WEB_APP_QUICK:-no}
case $quick in
    yes|no) ;;
    *) echo "web-app-gate: WEB_APP_QUICK is yes or no, not '$quick'" >&2; exit 2 ;;
esac
if [ "$quick" = yes ] && [ -n "$only_rows" ]; then
    echo "web-app-gate: WEB_APP_QUICK leaves out controls and heavy rows, and WEB_APP_ONLY_ROWS names rows to run with theirs; give one" >&2
    exit 2
fi
whole=1
if [ "$groups" != "$every_group" ] || [ "$browsers" != "chromium firefox" ] || [ -n "$only_rows" ] || [ "$quick" = yes ]; then
    whole=0
fi
# The rows of the group named that the part runs: all of them, all but the heavy ones in a quick
# run, or those WEB_APP_ONLY_ROWS names.
rows_of() {
    if [ "$quick" = yes ]; then
        echo "--group $1 --without-heavy"
    elif [ -z "$only_rows" ]; then
        echo "--group $1"
    else
        echo "--rows ${only_rows// /,}"
    fi
}
runs_group() {
    case " $groups " in
        *" $1 "*) return 0 ;;
        *) return 1 ;;
    esac
}

# The site's built page, refused unless it is of this tree and of what the site recorded, then
# served at the root of an origin of its own, as the site serves it.
if runs_group site; then
    refuse_site() {
        echo "web-app-gate: refuses to start the site group: $1" >&2
        exit 2
    }
    site_page=$site/dist/midi-evil/play/index.html
    [ -f "$site_page" ] || refuse_site "the site at '$site' has no built /midi-evil/play/; build it (npm run build) after scripts/sync_web_bundle.sh"
    site_bundle=$(sed -n 's|.*<meta name="midi-evil-bundle" content="/\(midi-evil/v[1-9][0-9]*\)/">.*|\1|p' "$site_page")
    [ -n "$site_bundle" ] || refuse_site "the site's page names no bundle as /midi-evil/vN/"
    for wasm in evil_web_bg.wasm evil_render_worker_bg.wasm evil_live_worklet.wasm; do
        grep -a -q -F -- "$build_identity" "$site/dist/$site_bundle/$wasm" ||
            refuse_site "the site's $site_bundle/$wasm was not built from this tree ($build_identity); run scripts/build_wasm.sh, sync it and build the site"
    done
    if grep -a -q -F -- "$marker" "$site/dist/$site_bundle/evil_web_bg.wasm" ||
        grep -a -q -F -- "$worker_marker" "$site/dist/$site_bundle/evil_render_worker_bg.wasm"; then
        refuse_site "the site's $site_bundle is the gate's bundle"
    fi
    for script in worker.js live-worklet.js; do
        sed "s/$build_identity/midi-evil-build-unstamped/" "$site/dist/$site_bundle/$script" | cmp -s - "$repository/crates/evil-web/$script" ||
            refuse_site "the site's $site_bundle/$script is not crates/evil-web/$script stamped with this tree's identity"
    done
    # The fingerprint the site recorded for the bundle, as the site's own tooling reads it.
    "$node" --input-type=module -e '
        import { readFileSync } from "node:fs";
        import { join } from "node:path";
        import { pathToFileURL } from "node:url";
        const [site, path] = process.argv.slice(1);
        const { MANIFEST, parseVersions, readBundle } = await import(pathToFileURL(join(site, "scripts/lib/bundle-versions.mjs")).href);
        const recorded = parseVersions(readFileSync(join(site, MANIFEST), "utf8")).get(path);
        process.exitCode = recorded && recorded === readBundle(join(site, "dist"), path) ? 0 : 1;
    ' "$site" "$site_bundle" || refuse_site "the site's built $site_bundle is not the bundle it recorded; sync it, record it and build the site"

    site_port_file=$runtime/site-port
    python3 - "$site/dist" "$site_bundle" "$site_port_file" "$build_identity" > "$runtime/site-server.log" 2>&1 <<'PYTHON' &
import functools, http.server, os, sys, urllib.parse

directory, bundle, port_file, identity = sys.argv[1:5]
another = identity[: -32] + "".join("0123456789abcdef"[(int(digit, 16) + 1) % 16] for digit in identity[-32:])
# The bundle's files, answered beside the page as another release's: a start that looks for them
# beside the page rather than in the bundle's directory finds a release that is not its own.
bundle_files = {"evil_web.js", "evil_web_bg.wasm", "worker.js", "evil_render_worker.js", "evil_render_worker_bg.wasm",
                "live-worklet.js", "evil_live_worklet.wasm"}


class Handler(http.server.SimpleHTTPRequestHandler):
    extensions_map = {
        **http.server.SimpleHTTPRequestHandler.extensions_map,
        ".wasm": "application/wasm",
        ".js": "text/javascript",
        ".mjs": "text/javascript",
    }

    def log_message(self, *arguments):
        pass

    def end_headers(self):
        self.send_header("Cache-Control", "no-store")
        super().end_headers()

    def do_GET(self):
        path = urllib.parse.urlsplit(self.path).path
        folder, _, name = path.rpartition("/")
        if folder != "/midi-evil/play" or name not in bundle_files:
            super().do_GET()
            return
        with open(os.path.join(directory, bundle, name), "rb") as served:
            body = served.read().replace(identity.encode(), another.encode())
        self.send_response(200)
        self.send_header("Content-Type", "application/wasm" if name.endswith(".wasm") else "text/javascript")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Handler, directory=directory))
with open(port_file + ".partial", "w") as written:
    written.write(str(server.server_port))
os.rename(port_file + ".partial", port_file)
server.serve_forever()
PYTHON
    site_server=$!
    site_ready=
    for _ in $(seq 100); do
        kill -0 "$site_server" 2> /dev/null || break
        if [ -f "$site_port_file" ] && python3 - "$(cat "$site_port_file")" <<'PYTHON' 2> /dev/null; then
import sys, urllib.request

page = urllib.request.urlopen(f"http://127.0.0.1:{sys.argv[1]}/midi-evil/play/", timeout=2).read().decode()
assert 'name="midi-evil-bundle"' in page
PYTHON
            site_ready=yes
            break
        fi
        sleep 0.1
    done
    if [ -z "$site_ready" ]; then
        echo "web-app-gate: the tooling failed: the site's server did not answer with the page within ten seconds" >&2
        cat "$runtime/site-server.log" >&2
        exit 2
    fi
    site_flags=(--site-url "http://127.0.0.1:$(cat "$site_port_file")/midi-evil/play/")
fi

failed=0
for browser in $browsers; do
    for group in $groups; do
        started=$SECONDS
        echo
        echo "################ $browser: the $group group"
        status=0
        # shellcheck disable=SC2046
        probe "$browser" bundle "$(seconds_for "$group")" $(rows_of "$group") || status=$?
        echo "################ $browser: $group: $((SECONDS - started)) s"
        case $status in
            0) ;;
            2) stop_for_tooling "$browser: $group" ;;
            124) echo "################ FAILED: $browser: the $group group ran out of its $(seconds_for "$group") s"; failed=1 ;;
            *) echo "################ FAILED: $browser: a row of the $group group did not hold"; failed=1 ;;
        esac
    done
done

# A control passes only when the probe failed its checks (status 1, not a crash or a hang) and
# printed every reason the control exists to show.
# A control named shows-desktop runs on the gate's bundle with ?shows=desktop rather than on a
# copy of the page; play-never-pressed is a copy of the gate's page, and its row runs in the
# playing group's time; midi-sends-nothing is the gate's bundle with the stand-in told to send
# nothing, and its row runs in the midi group's time.
must_fail() {
    local group=$1
    shift
    # A control filed under a group the gate does not have would never run, and pass unseen.
    case " $every_group " in
        *" $group "*) ;;
        *) stop_for_tooling "the control $2 is filed under '$group', which is not a group" ;;
    esac
    runs_group "$group" || return 0
    [ "$quick" = no ] || return 0
    if [ -n "$only_rows" ]; then
        case " $only_rows " in
            *" $3 "*) ;;
            *) return 0 ;;
        esac
    fi
    controls_run=$((controls_run + 1))
    local browser=$1 control=$2 rows=$3 started=$SECONDS page=$2 flags=() seconds reason
    # A control runs under the deadline of the group its row is in.
    seconds=$(seconds_for "$group")
    shift 3
    if [ "$control" = shows-desktop ]; then
        page=bundle
        flags=(--shows-desktop)
    elif [ "$control" = play-never-pressed ]; then
        page=bundle
        flags=(--gate-url "$base/$control/index.html")
    elif [ "$control" = midi-sends-nothing ]; then
        page=bundle
        flags=(--midi-sends-nothing)
    elif [ "$control" = worker-swallows-its-trap ] || [ -n "${gate_page_control[$control]:-}" ]; then
        page=bundle
        flags=(--gate-url "$base/$control/index.html")
    elif [ -n "${gate_query[$control]:-}" ]; then
        page=bundle
        flags=(--gate-query "${gate_query[$control]}")
    elif [ -n "${site_control[$control]:-}" ]; then
        page=bundle
        flags=(--site-control "$control")
    fi
    # The row ends once it has said every reason, which the check below still looks for.
    for reason in "$@"; do
        flags+=(--stop-once-said "$reason")
    done
    echo
    echo "################ $browser: negative control: $control, on $rows"
    local output status=0 wrong=
    output=$(probe "$browser" "$page" "$seconds" --rows "$rows" "${flags[@]}" 2>&1) || status=$?
    printf '%s\n' "$output"
    echo "################ $browser: $control: $((SECONDS - started)) s"
    [ "$status" -eq 2 ] && stop_for_tooling "$browser: negative control $control"
    for reason in "$@"; do
        grep -q -F -- "$reason" <<< "$output" || wrong="$wrong without '$reason'"
    done
    if [ "$status" -eq 1 ] && [ -z "$wrong" ]; then
        echo "################ the negative control failed, as it must"
    else
        echo "################ FAILED: $browser: negative control $control exited $status,$wrong"
        failed=1
    fi
}

# The controls that are the gate's bundle with one setting of its query.
declare -A gate_query=(
    [render-in-place]=render=in-place
    [hand-over-in-one-copy]=hand-over=one-copy
    [sound-in-application-memory]=hand-over=through-memory
    [hand-over-ignores-stop]=hand-over=ignores-stop
    [take-clock-at-the-press]=take-clock=press
    [device-watch-during-hand-over]=device-watch=during-hand-over
    [marks-saved-without-comparing]=files-control=marks-saved-without-comparing
    [snapshot-replaces-the-live-project]=files-control=snapshot-replaces-the-live-project
    [question-takes-no-focus]=files-control=question-takes-no-focus
    [question-lets-commands-through]=files-control=question-lets-commands-through
    [body-from-the-live-project]=files-control=body-from-the-live-project
    [adopts-without-looking-again]=files-control=adopts-without-looking-again
    [import-adopts-without-looking-again]=files-control=import-adopts-without-looking-again
    [export-marks-saved]=files-control=export-marks-saved
    [export-on-the-page]=files-control=export-on-the-page
    [wav-through-memory]=files-control=wav-through-memory
    [blob-kept]=files-control=blob-kept
    [written-without-comparing]=files-control=written-without-comparing
    [leaves-without-asking]=files-control=leaves-without-asking
    [made-over-the-project]=files-control=made-over-the-project
    [draft-adopts-saved]=files-control=draft-adopts-saved
    [draft-adopts-without-asking]=files-control=draft-adopts-without-asking
    [draft-through-memory]=draft-control=through-memory
    [draft-not-cancelled]=draft-control=not-cancelled
    [draft-read-unbounded]=draft-control=read-unbounded
    [draft-limits-unheld]=draft-control=limits-unheld
    [zip-estimate-skipped]=files-control=zip-estimate-skipped
    [muted-stems-files-left-out]=files-control=muted-stems-files-left-out
    [muted-track-left-out-of-the-estimate]=files-control=muted-track-left-out-of-the-estimate
    [time-read-when-the-place-is-ready]=files-control=time-read-when-the-place-is-ready
    [pattern-read-for-every-part]=files-control=pattern-read-for-every-part
    [zip-beside-an-unsettled-write]=files-control=zip-beside-an-unsettled-write
    [events-bound-skipped]=files-control=events-bound-skipped
    [repeats-uncounted]=files-control=repeats-uncounted
    [tempo-bound-skipped]=files-control=tempo-bound-skipped
    [events-left-out-of-the-tempo-work]=files-control=events-left-out-of-the-tempo-work
    [crc-of-zeros]=zip-breakage=crc-of-zeros
    [size-wrong-in-the-directory]=zip-breakage=size-wrong-in-the-directory
    [bytes-limit-unheld]=zip-breakage=bytes-limit-unheld
    [entries-limit-unheld]=zip-breakage=entries-limit-unheld
    [write-count-unread]=zip-breakage=write-count-unread
    [file-not-cut]=zip-breakage=file-not-cut
    [quota-taken-for-a-failure]=zip-breakage=quota-taken-for-a-failure
    [zip-never-removed]=zip-control=never-removed
    [sweep-takes-held]=zip-control=sweep-takes-held
    [last-download-kept]=zip-control=last-download-kept
    [download-removed-at-once]=zip-control=download-removed-at-once
    [mark-never-written]=zip-control=mark-never-written
    [handed-before-mark]=zip-control=handed-before-mark
    [batch-not-cancelled]=zip-control=batch-not-cancelled
    [begin-without-deadline]=zip-control=begin-without-deadline
    [mark-unread-as-absent]=zip-control=mark-unread-as-absent
    [made-in-store-kept-at-leave]=zip-control=made-in-store-kept-at-leave
    [zip-making-unheard-at-leave]=zip-control=zip-making-unheard-at-leave
    [store-error-latched]=zip-control=store-error-latched
    [names-slugged-for-every-entry]=files-control=names-slugged-for-every-entry
    [reference-compared-whole]=files-control=reference-compared-whole
    [reference-split-on-slash-alone]=files-control=reference-split-on-slash-alone
    [loaded-emptied-at-adoption]=files-control=loaded-emptied-at-adoption
    [reference-rewritten-where-satisfied]=files-control=reference-rewritten-where-satisfied
    [inspection-not-ended-at-cancel]=files-control=inspection-not-ended-at-cancel
    [refused-files-kept]=files-control=refused-files-kept
    [forgetting-keeps-the-file]=files-control=forgetting-keeps-the-file
    [chooser-is-an-operation]=files-control=chooser-is-an-operation
    [storage-written]=files-control=storage-written
    [crc-not-compared]=files-control=crc-not-compared
    [files-sizes-ignored]=files-control=files-sizes-ignored
    [tails-uncharged]=files-control=tails-uncharged
    [tail-from-the-stored-envelope]=files-control=tail-from-the-stored-envelope
    [kept-voices-unbounded]=kept-voices=unbounded
    [progress-unsaid]=progress=unsaid
    [work-uncounted]=files-control=work-uncounted
    [work-term-left-out]=files-control=work-term-left-out
    [archive-counted-without-tails]=files-control=archive-counted-without-tails
    [file-counted-once]=files-control=file-counted-once
    [posted-file-left-out]=files-control=posted-file-left-out
    [assigned-to-the-selected]=files-control=assigned-to-the-selected
    [pick-inspected-in-one-request]=files-control=pick-inspected-in-one-request
    [bytes-read-on-the-page]=files-control=bytes-read-on-the-page
    [copy-kept-per-play]=files-control=copy-kept-per-play
    [aliases-are-choices]=files-control=aliases-are-choices
    [waiting-requests-files-let-go]=files-control=waiting-requests-files-let-go
    [zip-files-taken-once-begun]=files-control=zip-files-taken-once-begun
    [export-gathers-every-instrument]=files-control=export-gathers-every-instrument
    [gathered-by-mute-alone]=files-control=gathered-by-mute-alone
    [sample-limit-unheld]=live-control=sample-limit-unheld
    [leaving-unsaid]=live-control=leaving-unsaid
    [bars-painted-empty]=bars-control=bars-painted-empty
    [bars-kept-after-stop]=bars-control=bars-kept-after-stop
    [bars-read-slowly]=bars-control=bars-read-slowly
    [pads-sound-uncounted]=files-control=pads-sound-uncounted
    [bank-limits-skipped]=files-control=bank-limits-skipped
    [put-in-whatever-bank-is-shown]=files-control=put-in-whatever-bank-is-shown
    [put-without-looking-again]=files-control=put-without-looking-again
    [bank-linked-to-the-selected]=files-control=bank-linked-to-the-selected
    [bank-replaced-without-asking]=files-control=bank-replaced-without-asking
    [another-tracks-bank-shown]=files-control=another-tracks-bank-shown
    [kit-replaced-for-others-unasked]=files-control=kit-replaced-for-others-unasked
    [drafts-samples-uncounted]=files-control=drafts-samples-uncounted
    [section-let-go-untaken]=files-control=section-let-go-untaken
    [section-length-judged-once-rendered]=files-control=section-length-judged-once-rendered
)

# The controls that are a copy of the gate's page with one line put into it.
declare -A gate_page_control=(
    [lane-passed-by-tab]=yes
    [buttons-heard-as-nothing]=yes
    [lane-delete-swallowed]=yes
    [lane-names-unwritten]=yes
    [held-name-written]=yes
    [frames-held-by-the-nudge]=yes
    [undo-unheard]=yes
    [fader-page-keys-swallowed]=yes
    [typed-value-swallowed]=yes
    [description-keys-let-through]=yes
    [mixer-sentences-unwritten]=yes
    [channels-named-alike]=yes
    [escape-swallowed-in-a-list]=yes
    [letters-swallowed]=yes
    [letters-switch-swallowed]=yes
    [octave-keys-swallowed]=yes
    [bend-center-swallowed]=yes
    [pad-keys-swallowed]=yes
    [escape-swallowed-in-the-keyboard]=yes
    [apostrophe-taken]=yes
    [live-sound-through-the-page]=yes
    [retry-swallowed]=yes
    [failed-script-kept]=yes
    [start-never-given-up]=yes
    [late-registration-refused]=yes
    [release-unread]=yes
    [track-choice-swallowed]=yes
    [sustain-swallowed]=yes
    [live-sound-made-twice]=yes
    [midi-key-ends-with-the-letter]=yes
    [escape-strikes-again]=yes
    [second-sound-unsent]=yes
    [press-any-key-unwritten]=yes
    [select-a-synth-unwritten]=yes
    [octaves-named-alike]=yes
    [file-reads-never-end]=yes
    [too-large-unwritten]=yes
    [frames-held-by-a-read]=yes
    [lift-unheard]=yes
    [one-finger-only]=yes
    [turning-unheard]=yes
    [pads-arrows-swallowed]=yes
    [repeat-switch-swallowed]=yes
    [pad-sentences-unwritten]=yes
    [pad-undo-swallowed]=yes
    [saves-write-nothing]=yes
    [late-repeats-taken-for-new]=yes
    [audio-clock-behind]=yes
    [strikes-wait-for-the-bank]=yes
    [crop-strikes-again]=yes
    [silence-with-each-change]=yes
    [pad-buttons-named-alike]=yes
    [synth-buttons-named-alike]=yes
    [synth-sentences-unwritten]=yes
    [compare-swallowed]=yes
    [undo-reset-swallowed]=yes
)

# The controls that are the site's page with a change web-app-site-rows.mjs makes before its
# scripts run.
declare -A site_control=(
    [worker-from-the-page]=yes
    [live-worklet-from-the-page]=yes
    [failed-state-shown]=yes
    [gate-bundle-served]=yes
)

# The controls the gate claims, in each browser; a whole run that ran another number is no gate.
# The bundle's `take-judged-once` has no row to show it yet, and so is neither run nor counted.
controls_in_each_browser=188
controls_run=0
for browser in $browsers; do
    case $browser in
        chromium) judge="Chromium's tree over CDP" ;;
        firefox) judge="Playwright's computation" ;;
    esac
    # The control's Save, by how the page says it saves: a headless save picker answers as a
    # cancel does, in one write; with none, the page downloads and asks whether the file was
    # kept, in two.
    saved_writes=
    if runs_group keys-and-bridge && [ "$quick" = no ]; then
        saves_by=$(probe "$browser" bundle "$group_timeout" --how-the-page-saves) ||
            stop_for_tooling "$browser: how the page saves"
        case $saves_by in
            "the page saves by writing") saved_writes=1 ;;
            "the page saves by downloading") saved_writes=2 ;;
            *) stop_for_tooling "$browser: the page said '$saves_by' of how it saves" ;;
        esac
        echo "################ $browser: $saves_by"
    fi
    must_fail keys-and-bridge "$browser" live-never-written delete-and-undo \
        "FAILED: Delete: 0 writes, not 1" "FAILED: Undo: 0 writes, not 1"
    must_fail keys-and-bridge "$browser" current-stale enter-from-the-page \
        "FAILED: the focused element's description \"Nothing in the editor has focus" \
        "does not hold \"About MIDI Evil, button\" ($judge)"
    must_fail keys-and-bridge "$browser" binds-not-bound browser-chords \
        "FAILED: Control+o was cancelled" "FAILED: Control+o, which is the browser's: $saved_writes writes, not 0"
    must_fail page "$browser" body-scrolled page-order \
        "FAILED: the document or the body scrolled to 0,0,0,0,0,12"
    must_fail absence "$browser" shows-desktop absence-walk \
        "FAILED: the walk reached Side panel width, which the browser leaves out"
    must_fail lanes "$browser" lane-passed-by-tab lane-reach-by-tab \
        "FAILED: Tab never reached a control beginning \"Automation lane, Pitch bend, 3 points\""
    must_fail lanes "$browser" buttons-heard-as-nothing lane-buttons-without-chords \
        "FAILED: Next point: 0 writes, not 1"
    must_fail lanes "$browser" lane-delete-swallowed lane-pitch-bend-edits \
        "FAILED: after Delete the current element says"
    must_fail matrix "$browser" lane-delete-swallowed r4-roll-beside-a-lane \
        "FAILED: after Delete the current element says"
    must_fail lanes "$browser" lane-names-unwritten lane-mixer-edits \
        "FAILED: ArrowUp: 0 writes, not 1"
    must_fail lanes "$browser" held-name-written lane-hold-right \
        "FAILED: while ArrowRight is held:"
    must_fail lanes "$browser" frames-held-by-the-nudge lane-held-nudge-timed \
        "FAILED: the slowest twentieth of the held nudge's frames on 20,000 points starts at" \
        "FAILED: a frame of the held nudge on 20,000 points took"
    must_fail lanes "$browser" undo-unheard lane-undo \
        "FAILED: Control+z: 0 writes, not 1"
    must_fail mixer "$browser" fader-page-keys-swallowed mixer-fader-keys \
        "FAILED: PageUp: 0 writes, not 1"
    must_fail mixer "$browser" undo-unheard mixer-held-fader-is-one-edit \
        "FAILED: Control+z: 0 writes, not 1"
    must_fail mixer "$browser" description-keys-let-through mixer-description-scrolls \
        "FAILED: PageDown: 1 writes, not 0"
    must_fail mixer "$browser" typed-value-swallowed mixer-typed-percent \
        "FAILED: after 62 typed the fader says"
    must_fail mixer "$browser" mixer-sentences-unwritten mixer-mute-and-channels \
        "FAILED: Space: 0 writes, not 1" "FAILED: Lead, channel 2, show inserts: 0 writes, not 1"
    must_fail mixer "$browser" mixer-sentences-unwritten mixer-inserts \
        "FAILED: Move insert 2, Delay, later: 0 writes, not 1"
    must_fail mixer "$browser" channels-named-alike mixer-walk \
        "FAILED: two stops of the Mixer are named \"Lead"
    must_fail mixer "$browser" escape-swallowed-in-a-list mixer-lists \
        "FAILED: after Escape on 96000 Hz the current element says"
    must_fail mixer "$browser" play-never-pressed mixer-levels \
        "FAILED: the transport never read playing"
    must_fail mixer "$browser" bars-painted-empty mixer-bars-move \
        "FAILED: the output, bar 1 never moves"
    must_fail mixer "$browser" bars-kept-after-stop mixer-bars-stop \
        "frames still painted a bar"
    must_fail mixer "$browser" bars-read-slowly mixer-bars-cost \
        "ms while the bars moved"
    must_fail keyboard "$browser" letters-swallowed keyboard-letters-are-heard \
        "FAILED: the chord: the tap heard nothing"
    must_fail keyboard "$browser" letters-swallowed keyboard-take \
        "not that the take holds the two letters"
    must_fail keyboard "$browser" letters-switch-swallowed keyboard-switch-off \
        "FAILED: a letter with the switch off: the tap heard"
    must_fail keyboard "$browser" octave-keys-swallowed keyboard-octave \
        "FAILED: A after X: heard at pitch 48, not 60"
    must_fail keyboard "$browser" bend-center-swallowed keyboard-bend \
        "FAILED: A after Center: heard at pitch 50, not 48"
    must_fail keyboard "$browser" pad-keys-swallowed keyboard-pads-and-knob \
        "FAILED: the pad at its start is heard as bright"
    must_fail keyboard "$browser" escape-swallowed-in-the-keyboard keyboard-silence \
        "FAILED: after Escape: the tap heard"
    must_fail keyboard "$browser" apostrophe-taken keyboard-apostrophe-is-the-browsers \
        "FAILED: the apostrophe was cancelled"
    must_fail keyboard "$browser" live-sound-through-the-page keyboard-over-a-busy-page \
        "FAILED: the held note had a gap of"
    must_fail keyboard "$browser" retry-swallowed keyboard-worklet-refused \
        "FAILED: Retry: nothing holding \"Keyboard sound is loading.\" was said"
    must_fail keyboard "$browser" failed-script-kept keyboard-script-refused \
        "FAILED: the sound coming up after Retry: nothing holding \"Keyboard sound is ready.\""
    must_fail keyboard "$browser" start-never-given-up keyboard-no-answer \
        "FAILED: the view shown: nothing holding \"Could not start keyboard audio: the audio worklet did not start in time\""
    must_fail keyboard "$browser" late-registration-refused keyboard-registered-late \
        "FAILED: the script registering late: nothing holding \"Keyboard sound is ready.\""
    must_fail keyboard "$browser" release-unread keyboard-another-release \
        "FAILED: the view shown: nothing holding \"Could not start keyboard audio: the audio worklet belongs to another release"
    must_fail keyboard "$browser" track-choice-swallowed keyboard-track-changed-while-loading \
        "FAILED: A once the sound is up: heard at pitch 48, not 36"
    must_fail keyboard "$browser" track-choice-swallowed keyboard-loaded-track-changed-while-read \
        "FAILED: A after the read ended late: heard at pitch 55, not 36"
    must_fail keyboard "$browser" sustain-swallowed keyboard-sustain-while-loading \
        "FAILED: A let go under the pedal switched on while loading: the tap heard nothing"
    must_fail keyboard "$browser" live-sound-made-twice keyboard-twenty-visits \
        "processors run after twenty visits and three Retries, not one"
    must_fail keyboard "$browser" midi-key-ends-with-the-letter keyboard-two-sources-one-pitch \
        "FAILED: the letter let go while the MIDI key is held: the tap heard nothing"
    must_fail keyboard "$browser" escape-strikes-again keyboard-escape-while-held \
        "FAILED: A still held after Escape: the tap heard"
    must_fail keyboard "$browser" second-sound-unsent keyboard-another-track \
        "FAILED: the live sound is loading, not ready"
    must_fail keyboard "$browser" press-any-key-unwritten keyboard-suspended-with-midi \
        "FAILED: a MIDI key with the sound off: nothing holding \"Press any key"
    must_fail keyboard "$browser" select-a-synth-unwritten keyboard-drum-track \
        "FAILED: the Keyboard shown with a drum track in hand: nothing holding \"Select a synth instrument"
    must_fail keyboard "$browser" octaves-named-alike keyboard-walk \
        "FAILED: two stops of the Keyboard are named \"Octave down\""
    must_fail keyboard "$browser" file-reads-never-end keyboard-loaded-patch \
        "FAILED: the live sound is none, not ready"
    must_fail keyboard "$browser" too-large-unwritten keyboard-loaded-too-large \
        "FAILED: a loaded patch over the limit: nothing holding \"This sound"
    must_fail keyboard "$browser" too-large-unwritten keyboard-loaded-too-long-for-its-notes \
        "FAILED: a loaded patch with no room for its notes: nothing holding \"This sound"
    must_fail keyboard "$browser" frames-held-by-a-read keyboard-loaded-at-the-limit \
        "FAILED: at-the-limit.json: a frame took"
    must_fail keyboard "$browser" frames-held-by-a-read keyboard-loaded-with-many-samples \
        "FAILED: a frame took"
    must_fail keyboard "$browser" sample-limit-unheld keyboard-samples-too-large \
        "FAILED: the edit over the limit: nothing holding"
    must_fail keyboard "$browser" leaving-unsaid keyboard-left-between-two-frames \
        "FAILED: S let go after the leaving"
    must_fail pads "$browser" lift-unheard pads-by-touch \
        "FAILED: after a tap the sound is suspended, not running"
    must_fail pads "$browser" one-finger-only pads-by-two-fingers \
        "FAILED: a second finger on another pad: the tap heard nothing"
    must_fail keyboard "$browser" one-finger-only keyboard-by-two-fingers \
        "FAILED: two fingers: G is not heard"
    must_fail keyboard "$browser" one-finger-only keyboard-on-a-phone \
        "FAILED: 390 by 664, two fingers: G is not heard"
    must_fail pads "$browser" one-finger-only pads-on-a-phone \
        "FAILED: 390 by 664, a second finger, the first held: the tap heard nothing"
    must_fail keyboard "$browser" one-finger-only keyboard-under-a-panel \
        "FAILED: the More panel opened over the piano: the tap heard"
    must_fail keyboard "$browser" turning-unheard keyboard-turned-under-a-chord \
        "FAILED: the screen turned under the chord: the tap heard"
    must_fail pads "$browser" pads-arrows-swallowed pads-cursor \
        "FAILED: after ArrowRight the current element says"
    must_fail pads "$browser" octave-keys-swallowed pads-letters \
        "FAILED: Z on the tab: the tap heard nothing"
    must_fail pads "$browser" letters-switch-swallowed pads-switch-off \
        "FAILED: a letter with the switch off: the tap heard"
    must_fail pads "$browser" repeat-switch-swallowed pads-roll-in-a-take \
        "FAILED: a second of sixteenths at 120 left 1 notes in the take"
    must_fail pads "$browser" second-sound-unsent pads-edit-is-heard \
        "FAILED: Z on a muted pad: the tap heard"
    must_fail pads "$browser" pad-sentences-unwritten pads-commands \
        "FAILED: Crop to trim, button: nothing holding"
    must_fail pads "$browser" pad-undo-swallowed pads-undo \
        "FAILED: Undo sample edit, button: nothing holding"
    must_fail pads "$browser" pads-sound-uncounted pads-load-audio \
        "nothing holding \"long.wav: this bank has room for"
    must_fail pads "$browser" saves-write-nothing pads-save-and-link \
        "FAILED: mine.evilkit does not hold the bank"
    must_fail pads "$browser" bank-limits-skipped pads-bank-too-large \
        "nothing holding \"Could not open many.evilkit: it holds more than 2,880,000 samples"
    must_fail pads "$browser" put-in-whatever-bank-is-shown pads-late-answer \
        "nothing holding \"mine.evilkit was not opened"
    must_fail pads "$browser" put-without-looking-again pads-edited-while-loading \
        "FAILED: the read released after an edit: nothing holding"
    must_fail pads "$browser" bank-linked-to-the-selected pads-save-then-another-track \
        "FAILED: the project's kits are"
    must_fail pads "$browser" late-repeats-taken-for-new pads-two-takes \
        "FAILED: the second take holds"
    must_fail pads "$browser" audio-clock-behind pads-save-during-a-roll \
        "were due when it was saved"
    must_fail pads "$browser" strikes-wait-for-the-bank pads-tap-while-loading \
        "FAILED: Z while a bank is on its way: the tap heard nothing"
    must_fail pads "$browser" crop-strikes-again pads-crop-during-a-roll \
        "FAILED: after the crop, Z still down: the tap heard"
    must_fail pads "$browser" bank-replaced-without-asking pads-new-bank-unsaved \
        "FAILED: New bank, button: nothing holding"
    must_fail pads "$browser" another-tracks-bank-shown pads-kit-not-loaded \
        "FAILED: the track chosen: nothing holding"
    must_fail pads "$browser" kit-replaced-for-others-unasked pads-name-already-used \
        "FAILED: the save: nothing holding"
    must_fail pads "$browser" silence-with-each-change pads-drag-a-large-pad \
        "FAILED: the pad had a gap of"
    must_fail pads "$browser" pad-buttons-named-alike pads-walk \
        "FAILED: two stops of the Pads are named \"New bank\""
    must_fail synth "$browser" synth-buttons-named-alike synth-walk \
        "FAILED: two stops of the Synth view are named \"Osc A level\""
    must_fail synth "$browser" second-sound-unsent synth-edit-is-heard \
        "FAILED: the live sound is"
    must_fail synth "$browser" synth-sentences-unwritten synth-add-and-remove \
        "FAILED: Add LFO, button: nothing holding"
    must_fail synth "$browser" compare-swallowed synth-compare \
        "FAILED: Compare, toggle button: nothing holding"
    must_fail synth "$browser" undo-reset-swallowed synth-reset-undo \
        "FAILED: Undo reset, button: nothing holding"
    must_fail synth "$browser" drafts-samples-uncounted synth-samples \
        "FAILED: Load a sample into zone 3, button, given a file: nothing holding"
    must_fail synth "$browser" saves-write-nothing synth-open-and-save \
        "FAILED: the file has 0 zones"
    must_fail synth "$browser" section-let-go-untaken synth-resample \
        "FAILED: the section resampled: nothing holding"
    must_fail synth "$browser" section-length-judged-once-rendered synth-resample-too-long \
        "FAILED: it began:"
    must_fail synth "$browser" put-without-looking-again synth-resample-edited-meanwhile \
        "FAILED: the section rendered over a loaded sound: nothing holding"
    must_fail synth "$browser" shows-desktop synth-no-microphone \
        "FAILED: the walk reached Record microphone into Osc A, which the browser leaves out"
    must_fail playing "$browser" play-never-pressed play-by-space \
        "FAILED: Space, to play: the tap heard nothing"
    must_fail midi "$browser" midi-sends-nothing a-take \
        "not that the take is two notes and two controller events"
    must_fail worker "$browser" render-in-place long-at-the-limit \
        "FAILED: a frame from Play to the first sound took"
    must_fail worker "$browser" hand-over-in-one-copy long-at-the-limit \
        "FAILED: a frame from Play to the first sound took"
    must_fail worker "$browser" sound-in-application-memory twenty-renders \
        "FAILED: the application's wasm memory grew"
    must_fail worker "$browser" worker-swallows-its-trap forced-abort \
        "the render stopped unexpectedly: the gate asked for a panic\" was written within"
    must_fail worker "$browser" hand-over-ignores-stop cancel-during-the-hand-over \
        "FAILED: the hand-over stopped by the Stop button: the tap heard"
    must_fail worker "$browser" take-clock-at-the-press a-take-over-a-long-render \
        "FAILED: the note is written"
    must_fail worker "$browser" device-watch-during-hand-over hand-over-past-the-device-watch \
        "FAILED: four seconds into the hand-over the phase is"
    must_fail files "$browser" marks-saved-without-comparing save-as-then-edit \
        "FAILED: after the close with an edit between, the page does not say unsaved"
    must_fail files "$browser" snapshot-replaces-the-live-project save-as-then-edit \
        "FAILED: the edit made during the first write was lost"
    must_fail files "$browser" question-takes-no-focus open-over-unsaved \
        "FAILED: Open over an edit: the question's No does not have focus"
    must_fail files "$browser" question-lets-commands-through question-by-keyboard \
        "FAILED: undo behind the question changed the project"
    must_fail files "$browser" body-from-the-live-project save-while-the-place-is-chosen \
        "FAILED: what was written is not the project when Save was pressed"
    must_fail files "$browser" adopts-without-looking-again open-then-edit \
        "FAILED: the read released after an edit: nothing holding \"Unsaved changes. Discard unsaved changes?\""
    must_fail files "$browser" import-adopts-without-looking-again import-then-edit \
        "FAILED: the read released after an edit: nothing holding \"Unsaved changes. Discard unsaved changes?\""
    must_fail files "$browser" export-marks-saved export-midi \
        "FAILED: an export of an unsaved document marked it saved"
    must_fail files "$browser" export-on-the-page export-midi-large \
        "FAILED: a frame from Export MIDI to its end took"
    must_fail files "$browser" wav-through-memory render-wav-at-the-limit \
        "FAILED: one-track-at-the-limit: the application's wasm memory grew"
    must_fail files "$browser" blob-kept render-wav-stopped \
        "FAILED: a Blob is held after a render written"
    must_fail files "$browser" written-without-comparing render-wav-over-a-changed-file \
        "FAILED: the render over a changed file: nothing holding"
    must_fail files "$browser" leaves-without-asking leaving-while-a-file-is-made \
        "FAILED: leaving during a render did not ask"
    must_fail files "$browser" made-over-the-project a-file-over-the-open-project \
        "FAILED: Export MIDI over the project's file: nothing matching"
    must_fail recover "$browser" draft-adopts-saved recover-pulse \
        "FAILED: the adopted draft is not unsaved"
    must_fail recover "$browser" draft-adopts-without-asking recover-asks-before-adopting \
        "FAILED: Open recovered draft over an edit: the question"
    must_fail recover "$browser" draft-through-memory recover-at-the-limit \
        "FAILED: the clicks: the application's wasm memory grew"
    must_fail recover "$browser" draft-not-cancelled recover-cancelled \
        "FAILED: the window's Cancel: 1 workers are left running"
    must_fail recover "$browser" draft-read-unbounded recover-file-gone \
        "FAILED: the worker read"
    must_fail recover "$browser" draft-limits-unheld recover-refused-by-the-worker \
        "FAILED: mono.wav: nothing holding"
    must_fail zip "$browser" zip-estimate-skipped zip-over-the-limit-estimated \
        "FAILED: stems over the limit: a place was asked for"
    must_fail zip "$browser" muted-stems-files-left-out zip-stems \
        "FAILED: the stems: nothing holding"
    must_fail zip "$browser" muted-track-left-out-of-the-estimate zip-long-muted-stem \
        "FAILED: the long muted stem: a place was asked for"
    must_fail zip "$browser" time-read-when-the-place-is-ready zip-stems \
        "not the command's"
    must_fail zip "$browser" pattern-read-for-every-part zip-dense-pattern \
        "FAILED: the dense pattern's parts: the command's frame took"
    must_fail zip "$browser" pattern-read-for-every-part zip-dense-pattern-repeats \
        "FAILED: the repeated pattern's parts: the command's frame took"
    must_fail zip "$browser" names-slugged-for-every-entry zip-shared-long-name \
        "FAILED: the long shared names' parts: the command's frame took"
    must_fail zip "$browser" begin-without-deadline zip-begin-never-settles \
        "FAILED: the beginning that never settles: nothing holding"
    must_fail zip "$browser" zip-beside-an-unsettled-write zip-twice \
        "FAILED: a zip beside the unsettled write: nothing holding"
    must_fail zip "$browser" events-bound-skipped zip-too-many-events \
        "FAILED: the repeated pattern's stems: a place was asked for"
    must_fail zip "$browser" repeats-uncounted zip-too-many-events \
        "FAILED: the repeated pattern's stems: a place was asked for"
    must_fail zip "$browser" tempo-bound-skipped zip-events-over-tempo \
        "FAILED: the stems over the tempo map: a place was asked for"
    must_fail zip "$browser" events-left-out-of-the-tempo-work zip-events-over-tempo \
        "FAILED: the stems over the tempo map: a place was asked for"
    must_fail zip "$browser" crc-of-zeros zip-stems \
        "CRC is not its bytes'"
    must_fail zip "$browser" size-wrong-in-the-directory zip-stems \
        "local size is not its directory's"
    must_fail zip "$browser" bytes-limit-unheld zip-over-the-limit-estimated \
        "FAILED: stems over the worker's limit: nothing holding"
    must_fail zip "$browser" entries-limit-unheld zip-too-many-entries \
        "FAILED: more stems than the worker's limit: nothing holding"
    must_fail zip "$browser" write-count-unread zip-store-full \
        "FAILED: a store that writes short: nothing holding"
    must_fail zip "$browser" file-not-cut zip-stems \
        "FAILED: the stems: nothing holding"
    must_fail zip "$browser" quota-taken-for-a-failure zip-store-full \
        "FAILED: a store that throws: nothing holding"
    must_fail zip "$browser" zip-never-removed zip-stems \
        "FAILED: after the write settled: the private directory still holds"
    must_fail zip "$browser" sweep-takes-held zip-leftovers-swept \
        "FAILED: after start the private directory holds"
    must_fail zip "$browser" last-download-kept zip-twice \
        "FAILED: the WAV's download is still held as the zip's worker runs"
    must_fail zip "$browser" download-removed-at-once zip-removed-after \
        "not a zip and its mark"
    must_fail zip "$browser" mark-never-written zip-removed-after \
        "not a zip and its mark"
    must_fail zip "$browser" handed-before-mark zip-removed-after \
        "FAILED: a download whose mark could not be written was handed over"
    must_fail zip "$browser" batch-not-cancelled zip-cancelled \
        "FAILED: the stopped batch: 1 workers are left running"
    must_fail zip "$browser" mark-unread-as-absent zip-mark-unread \
        "FAILED: a reload's sweep that could not read the mark took the download inside its hour"
    must_fail zip "$browser" made-in-store-kept-at-leave zip-page-left \
        "FAILED: the zip left as its worker answered: not stopped as the page was left"
    must_fail zip "$browser" zip-making-unheard-at-leave zip-page-left \
        "FAILED: the zip left while it began: not stopped as the page was left"
    must_fail zip "$browser" zip-making-unheard-at-leave zip-page-left \
        "FAILED: the zip left while its file was taken: not stopped as the page was left"
    must_fail zip "$browser" store-error-latched zip-no-store \
        "FAILED: a store whose quota refuses the zips' directory, again: nothing holding"
    must_fail sounds "$browser" reference-compared-whole load-by-last-component \
        "FAILED: the load does not say which references lead.json serves"
    must_fail sounds "$browser" reference-split-on-slash-alone load-by-last-component \
        "FAILED: four references, one file: the tap heard nothing"
    must_fail sounds "$browser" loaded-emptied-at-adoption loaded-across-documents \
        "FAILED: after New: the page holds 0 files and 0 are loaded, not 1 and 1"
    must_fail sounds "$browser" reference-rewritten-where-satisfied saved-reference \
        "FAILED: the saved project names"
    must_fail sounds "$browser" inspection-not-ended-at-cancel load-cancelled-while-inspecting \
        "FAILED: after the cancel: a worker is still running"
    must_fail sounds "$browser" refused-files-kept load-too-many-and-too-large \
        "FAILED: after sixty-five files: the page holds 65 files"
    must_fail sounds "$browser" forgetting-keeps-the-file forget \
        "FAILED: after Forget: the page holds 1 files"
    must_fail sounds "$browser" chooser-is-an-operation load-cancelled \
        "FAILED: Play with a chooser left open"
    must_fail sounds "$browser" storage-written reload-forgets \
        "FAILED: the storage holds the loaded sound"
    must_fail sounds "$browser" crc-not-compared loaded-file-changed \
        "FAILED: Play with the file rewritten at the same length: nothing holding"
    must_fail sounds "$browser" tails-uncharged long-release-many-tracks \
        "tracks: nothing holding"
    must_fail sounds "$browser" tail-from-the-stored-envelope tail-from-a-route-and-a-delay \
        "routed tracks: nothing holding"
    must_fail sounds "$browser" kept-voices-unbounded kept-voices-long-release \
        "FAILED: the 128 voices' worker reached"
    must_fail sounds "$browser" progress-unsaid long-render-says-so \
        "FAILED: the sentence said during the render counts no tracks"
    must_fail sounds "$browser" work-uncounted over-the-laid-out-work \
        "FAILED: Play of the work an event over the ceiling: nothing holding"
    must_fail sounds "$browser" work-term-left-out work-beside-a-long-song \
        "FAILED: Play of the work beside a song at the limit: nothing holding"
    must_fail sounds "$browser" archive-counted-without-tails long-tails-in-a-zip \
        "FAILED: the long tails' stems: nothing holding"
    must_fail sounds "$browser" files-sizes-ignored load-over-the-worker \
        "FAILED: Play of both.evil: nothing holding"
    must_fail sounds "$browser" file-counted-once load-over-the-worker \
        "FAILED: Play of both.evil: nothing holding"
    must_fail sounds "$browser" posted-file-left-out load-over-the-worker \
        "FAILED: Play of both.evil: nothing holding"
    must_fail sounds "$browser" assigned-to-the-selected load-target-moved \
        "FAILED: the second track was changed"
    must_fail sounds "$browser" pick-inspected-in-one-request load-many \
        "FAILED: an inspection's worker reached"
    must_fail sounds "$browser" bytes-read-on-the-page load-at-the-limit \
        "FAILED: the page's memory grew by"
    must_fail sounds "$browser" copy-kept-per-play load-at-the-limit \
        "FAILED: the page's memory climbed by"
    must_fail sounds "$browser" aliases-are-choices cycle-past-two-references \
        "FAILED: Next sound reached Loaded Bass 0 times a turn"
    must_fail sounds "$browser" waiting-requests-files-let-go forget-while-a-file-waits \
        "FAILED: the WAV over a forgotten file"
    must_fail sounds "$browser" zip-files-taken-once-begun zip-forget-while-it-begins \
        "FAILED: the zip over a forgotten kit was not made"
    must_fail sounds "$browser" export-gathers-every-instrument export-midi-beside-loaded-kits \
        "FAILED: Export MIDI… beside the two loaded kits was refused"
    must_fail sounds "$browser" gathered-by-mute-alone section-past-a-changed-file \
        "FAILED: the section failed over a file only a later track plays"
    must_fail site "$browser" worker-from-the-page site-play-heard \
        "FAILED: the worker was started from"
    must_fail site "$browser" live-worklet-from-the-page keyboard-from-the-sites-page \
        "FAILED: the live sound's live-worklet.js was asked for from"
    must_fail site "$browser" failed-state-shown site-failed-without-webgl2 \
        "FAILED: no WebGL2: in the failed state the canvas is not hidden"
    must_fail site "$browser" gate-bundle-served site-visitor-ignores-the-gate \
        "FAILED: the visitor's evil_web_bg.wasm carries the gate's marker" \
        "FAILED: the visitor's evil_render_worker_bg.wasm carries the gate's marker"
done

echo
echo "web-app gate: $SECONDS s in all"
if [ "$failed" -ne 0 ]; then
    if [ "$whole" -eq 0 ]; then echo "web-app gate: PART ONLY: the $(echo $groups) groups in $(echo $browsers)"; fi
    echo "web-app gate: FAILED"
    exit 1
fi
if [ "$quick" = yes ]; then
    echo "web-app gate: QUICK, and so not the gate: the $(echo $groups) groups in $(echo $browsers) held but for their heavy rows, which were not run, and no negative control was run"
    exit 0
fi
if [ "$whole" -eq 0 ]; then
    echo "web-app gate: PART ONLY, and so not the gate: the $(echo $groups) groups in $(echo $browsers) held, and their $controls_run negative controls failed as they must"
    exit 0
fi
if [ "$controls_run" -ne $((controls_in_each_browser * 2)) ]; then
    stop_for_tooling "$controls_run negative controls ran, not $controls_in_each_browser in each browser"
fi
echo "web-app gate: passed in Chromium and Firefox; all $controls_run negative controls failed as they must"
