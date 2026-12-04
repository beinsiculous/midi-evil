// MIDI Evil's render worker. The page makes one module worker from this script for each render,
// as worker.js?<its release>, posts it one request once it says it is ready, and terminates it
// when the render ends, however it ends. What this script says is plain messages of its own —
// ready, could-not-load, another-release, started, stopped, answer — never the wire, which needs
// a module that loaded: this script speaks exactly when there may be none.
//
// The handler is set in the first statement, since a message that reaches a worker with none is
// lost; the glue and the module are loaded after it, the glue by a dynamic import, since a static
// import is fetched before the first statement runs and one that fails leaves no script at all.
self.onmessage = (event) => answer(event.data);

// The release this script is, written in by scripts/build_wasm.sh. Every file it loads carries
// it, so a cache holding another release's files is never asked for these.
const RELEASE = "midi-evil-build-unstamped";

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
function answer(request) {
  if (!module || stopped || request?.kind !== "request") return;
  // The gate's build alone exports this, for the request that never says it has started.
  if (module.holds_back_start?.(request.form)) return;
  say({ kind: "started" });
  let answered;
  try {
    answered = module.answer_request(request.form, request.buffers);
  } catch {
    stopped = true;
    say({ kind: "stopped", panic });
    return;
  }
  // A made file comes fifth, as a Blob: posted as it is, never transferred, since a Blob is not
  // transferable and crosses to the page without its bytes being copied.
  const [form, left, right, meterBlocks, file] = answered;
  const buffers = [left, right, meterBlocks];
  say({ kind: "answer", form, buffers, file }, [form.buffer, ...buffers.map((array) => array.buffer)]);
}
