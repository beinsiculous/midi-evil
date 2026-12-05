// MIDI Evil's render worker. The page makes one module worker from this script for each render,
// as worker.js?<its release>, posts it one request once it says it is ready, and terminates it
// when the render ends, however it ends. What this script says is plain messages of its own —
// ready, could-not-load, another-release, started, read, could-not-read, stopped, answer — never
// the wire, which needs a module that loaded: this script speaks exactly when there may be none.
//
// A draft's request carries the picked file and the size it was picked at. The file is read here,
// after started, and never further than one byte past that size, so a file that grew is found
// without reading all of it; what was read is said, and the page compares it with the size.
//
// The handler is set in the first statement, since a message that reaches a worker with none is
// lost; the glue and the module are loaded after it, the glue by a dynamic import, since a static
// import is fetched before the first statement runs and one that fails leaves no script at all.
self.onmessage = (event) => answer(event.data);

// The release this script is, written in by scripts/build_wasm.sh. Every file it loads carries
// it, so a cache holding another release's files is never asked for these.
const RELEASE = "midi-evil-build-unstamped";

// How long the gate's slow read waits before it begins: long enough for a row to walk the
// editor by Tab during it.
const SLOW_READ_MILLISECONDS = 15000;

let module = null;
let stopped = false;
let panic = null;

const say = (message, transfer = []) => self.postMessage(message, transfer);
const sentence = (error) => (error instanceof Error ? `${error.name}: ${error.message}` : String(error));

load();

async function load() {
  let glue;
  let bytes;
  try {
    glue = await import(`./evil_render_worker.js?${RELEASE}`);
  } catch (error) {
    say({ kind: "could-not-load", reason: `its glue: ${sentence(error)}` });
    return;
  }
  try {
    const response = await fetch(`./evil_render_worker_bg.wasm?${RELEASE}`);
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    bytes = await response.arrayBuffer();
  } catch (error) {
    say({ kind: "could-not-load", reason: `its module: ${sentence(error)}` });
    return;
  }
  // A module that was fetched and will not instantiate, or a glue without the entry's functions,
  // is one that does not fit what this script expects of it: another release's.
  try {
    await glue.default({ module_or_path: bytes });
    if (glue.build_identity() !== RELEASE) throw new Error("another release");
    glue.set_panic_reporter((message) => {
      panic = message;
    });
  } catch {
    say({ kind: "another-release" });
    return;
  }
  module = glue;
  say({ kind: "ready", identity: RELEASE });
}

// The request is answered synchronously inside a try, so a trap is caught here. After one the
// module is never called again: its stack and its allocator are where the trap left them.
async function answer(request) {
  if (!module || stopped || request?.kind !== "request") return;
  // The gate's build alone exports this, for the request that never says it has started.
  if (module.holds_back_start?.(request.form)) return;
  say({ kind: "started" });
  let buffers = request.buffers;
  if (request.file) {
    const recording = await read(request.file, request.size, standIn(request));
    if (!recording) {
      say({ kind: "could-not-read" });
      return;
    }
    say({ kind: "read", bytes: recording.length });
    buffers = [recording];
  }
  let answered;
  try {
    answered = module.answer_request(request.form, buffers);
  } catch {
    stopped = true;
    say({ kind: "stopped", panic });
    return;
  }
  // A made file comes fifth, as a Blob: posted as it is, never transferred, since a Blob is not
  // transferable and crosses to the page without its bytes being copied.
  const [form, left, right, meterBlocks, file] = answered;
  const arrays = [left, right, meterBlocks];
  say({ kind: "answer", form, buffers: arrays, file }, [form.buffer, ...arrays.map((array) => array.buffer)]);
}

// The recording's bytes, up to one past the size it was picked at; none when the browser will
// not read it.
async function read(file, size, standIn) {
  if (standIn === "fails") return null;
  if (standIn === "held") return new Promise(() => {});
  if (standIn === "slow") await new Promise((resolve) => setTimeout(resolve, SLOW_READ_MILLISECONDS));
  const end = standIn === "short" ? Math.max(size - 1, 0) : standIn === "whole" ? file.size : size + 1;
  try {
    return new Uint8Array(await file.slice(0, end).arrayBuffer());
  } catch {
    return null;
  }
}

// What the gate's rows ask the read to do in place of the browser's: fail, come up short, never
// finish, begin late, or read the whole file. Only the gate's build exports its marker, so a visitor's worker
// reads every file as the browser gives it.
function standIn(request) {
  return module.gate_marker ? request.readStandIn : undefined;
}
