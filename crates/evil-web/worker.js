// MIDI Evil's render worker. The page makes one module worker from this script for each render,
// as worker.js?<its release>, posts it one request once it says it is ready, and terminates it
// when the render ends, however it ends. What this script says is plain messages of its own —
// ready, could-not-load, another-release, started, read, could-not-read, progress, stopped,
// answer — never the wire, which needs a module that loaded: this script speaks exactly when
// there may be none.
//
// A request may carry picked files, each with the size it was picked at: a draft's recording, a
// render's loaded sound files, or the one sound file an inspection reads. Each is read here, in
// order, after started, and never further than one byte past its size, so a file that grew is
// found without reading all of it; what was read of each is said, and the page compares it with
// the size. A read that fails says so and stops there: the page knows which file was next. The
// request's own buffers come first, and each file's bytes follow in the order they were posted.
//
// A zip's request names a file of the origin's private file system, in the directory the page
// keeps for made zips. The file is opened here, after started, with a sync access handle, which a
// dedicated worker alone may have, and the module writes the archive through it as it makes each
// entry; what the browser refused on the way to it is handed to the module instead, to say
// whether that is no store, no room or a failure. The module closes the handle; the page removes
// the file.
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
  const buffers = [...request.buffers];
  for (const { file, size } of request.files ?? []) {
    const bytes = await read(file, size, standIn(request));
    if (!bytes) {
      say({ kind: "could-not-read" });
      return;
    }
    say({ kind: "read", bytes: bytes.length });
    buffers.push(bytes);
  }
  // The gate's build alone exports this, for the control whose files are never compared.
  module.set_crc_uncompared?.(request.crcUncompared === true);
  // And these, for the controls whose inspected tail is the stored envelope's and whose kept
  // voices are unbounded.
  module.set_tail_from_the_stored_envelope?.(request.tailFromTheStoredEnvelope === true);
  module.set_kept_voices_unbounded?.(request.keptVoicesUnbounded === true);
  // Posted from inside the render, and heard while it goes on: the page is another thread. The
  // gate's control says none of it.
  if (!(module.gate_marker && request.progressUnsaid)) {
    module.set_progress_reporter((rendered, tracks) => say({ kind: "progress", rendered, tracks }));
  }
  const opened = request.zip ? await openZip(request.zip, zipStandIn(request)) : null;
  let answered;
  try {
    if (request.zip) {
      module.set_zip_breakage?.(request.zipBreakage ?? "");
      answered = module.answer_zip_request(request.form, buffers, opened);
    } else {
      answered = module.answer_request(request.form, buffers);
    }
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

// A picked file's bytes, up to one past the size it was picked at; none when the browser will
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

// The zip's file, created empty if it is not there, and its sync access handle; or where and how
// the browser refused: the store itself, or the file or its handle.
async function openZip({ directory, name }, standIn) {
  let store;
  try {
    if (standIn?.noStore) throw new DOMException("the gate refuses the private file system", "SecurityError");
    store = await (await navigator.storage.getDirectory()).getDirectoryHandle(directory, { create: true });
  } catch (error) {
    return { refusedAt: "store", error };
  }
  try {
    const file = await store.getFileHandle(name, { create: true });
    const handle = await file.createSyncAccessHandle();
    return standIn ? standInHandle(handle, standIn) : handle;
  } catch (error) {
    return { refusedAt: "file", error };
  }
}

// The handle as the gate's rows ask it to behave in place of a store's own: a file left holding
// four mebibytes from before, more than any zip its rows make; a store full after `limitBytes`,
// which writes short as Firefox's does or throws the quota's error.
function standInHandle(handle, { prefill, limitBytes, throws }) {
  if (prefill) handle.write(new Uint8Array(4 << 20).fill(0xaa), { at: 0 });
  if (limitBytes === undefined) return handle;
  return {
    write(bytes, options) {
      const room = Math.max(limitBytes - options.at, 0);
      if (bytes.length <= room) return handle.write(bytes, options);
      if (throws) throw new DOMException("the gate's store is full", "QuotaExceededError");
      return handle.write(bytes.subarray(0, room), options);
    },
    truncate: (size) => handle.truncate(size),
    flush: () => handle.flush(),
    close: () => handle.close(),
  };
}

// What the gate's rows ask of a zip's store, in place of the browser's. Only the gate's build
// exports its marker, so a visitor's worker opens every file as the browser gives it.
function zipStandIn(request) {
  return module.gate_marker ? request.zipStandIn : undefined;
}

// What the gate's rows ask the reads to do in place of the browser's: fail, come up short, never
// finish, begin late, or read the whole file. Only the gate's build exports its marker, so a
// visitor's worker reads every file as the browser gives it.
function standIn(request) {
  return module.gate_marker ? request.readStandIn : undefined;
}
