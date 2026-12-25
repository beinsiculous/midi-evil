// What the web gate hears. `installAudioTap` is installed before the page's own scripts in every
// row: it counts the audio contexts the page constructs, hears everything connected into a
// context's destination — an AudioWorklet records each sample against the context's own clock, and
// counts the live sound's processors the browser still runs, which nothing on the page can see —
// and passes it on at no volume, since headless Firefox plays through the machine's real audio
// server and a gate is not to be heard. `onsets` finds the notes in what it recorded.
//
// The probe steers the tap through `window.midiEvilAudio`: `constructorThrows` makes the
// constructor throw, as a browser with no audio does; `holdSuspended()` suspends every context
// and keeps each suspended, the page's resume() answered and ignored, until `release()`;
// `resumesOnlyAsAFingerLifts()` suspends it and ignores every resume() but one made while a touch
// ends or a click is told of, which is Safari's rule for a finger;
// `stopTheLiveSound()` has every processor of the live sound throw in the next block, which the
// browser alone tells the page of. A row
// about a page nobody has touched reads none of this until its own input is past —
// page.evaluate is itself a gesture to both browsers — so with `reportThroughConsole` the tap and
// the bridge's two elements also report through the console, which is no gesture.

// Runs in the page, so it closes over nothing of this module's.
export function installAudioTap({ reportThroughConsole = false } = {}) {
  const NativeContext = window.AudioContext;
  const audio = (window.midiEvilAudio = {
    constructed: 0,
    contexts: [],
    chunks: [],
    frames: [],
    inputs: [],
    constructorThrows: false,
    suspended: false,
    fingerLifts: false,
    liveProcessors: 0,
    errors: [],
  });
  const report = (line) => {
    if (reportThroughConsole) console.log(`midi-evil-audio: ${line}`);
  };
  // Long enough for any row's recording, short enough that a row leaves no page holding minutes.
  const KEPT_SECONDS = 40;
  const HEARD = 0.01;
  const QUIET_SECONDS = 0.3;
  // Loaded before the live sound's script, whose processor it wraps: one that ended is no longer
  // run, and one never ended would be, silent, for the page's life.
  const workletSource = `
    const running = new Set();
    // "next" once asked, then the frame of the one block they throw in.
    let stopsIn = null;
    const register = registerProcessor;
    globalThis.registerProcessor = (name, Processor) =>
      register(name, name !== "midi-evil-live" ? Processor : class extends Processor {
        process(...block) {
          if (stopsIn === "next") stopsIn = currentFrame;
          if (stopsIn === currentFrame) throw new Error("the gate stops the live sound");
          const goesOn = super.process(...block);
          if (goesOn) running.add(this);
          return goesOn;
        }
      });
    class MidiEvilTap extends AudioWorkletProcessor {
      constructor() { super(); this.chunk = new Float32Array(4096); this.filled = 0; this.frame = 0; this.port.onmessage = () => { stopsIn = "next"; }; }
      process(inputs) {
        const input = inputs[0];
        if (this.filled === 0) this.frame = currentFrame;
        for (let sample = 0; sample < 128; sample += 1) {
          let sum = 0;
          for (const channel of input ?? []) sum += channel[sample];
          this.chunk[this.filled + sample] = input && input.length ? sum / input.length : 0;
        }
        this.filled += 128;
        if (this.filled === this.chunk.length) {
          this.port.postMessage({ frame: this.frame, samples: this.chunk, liveProcessors: running.size }, [this.chunk.buffer]);
          running.clear();
          this.chunk = new Float32Array(4096);
          this.filled = 0;
        }
        return true;
      }
    }
    register("midi-evil-tap", MidiEvilTap);`;
  const workletUrl = URL.createObjectURL(new Blob([workletSource], { type: "text/javascript" }));
  const nativeConnect = AudioNode.prototype.connect;
  const nativeResume = NativeContext.prototype.resume;
  const nativeSuspend = NativeContext.prototype.suspend;
  let sounding = false;
  let lastSoundAt = 0;

  // Each chunk the worklet sends: its first frame on its context's clock, when it reached the
  // page, and its loudest sample. Whether the tap hears anything now changes on the chunks.
  function received(record, { frame, samples, liveProcessors }) {
    audio.liveProcessors = liveProcessors;
    let peak = 0;
    for (const sample of samples) peak = Math.max(peak, Math.abs(sample));
    const arrivedAt = performance.now();
    audio.chunks.push({ context: record.index, frame, sampleRate: record.sampleRate, arrivedAt, peak, samples });
    while (audio.chunks.length && arrivedAt - audio.chunks[0].arrivedAt > KEPT_SECONDS * 1000) audio.chunks.shift();
    if (peak > HEARD) {
      lastSoundAt = arrivedAt;
      if (!sounding) report(`sound, context ${record.index}`);
      sounding = true;
    } else if (sounding && arrivedAt - lastSoundAt > QUIET_SECONDS * 1000) {
      sounding = false;
      report("silence");
    }
  }

  class TappedContext extends NativeContext {
    constructor(...options) {
      if (audio.constructorThrows) throw new DOMException("the gate's tap refuses to make a context", "NotSupportedError");
      super(...options);
      const record = { index: audio.contexts.length, sampleRate: this.sampleRate, states: [this.state], workletReady: false };
      audio.constructed += 1;
      audio.contexts.push(record);
      report(`constructed ${audio.constructed}, ${this.state}`);
      this.addEventListener("statechange", () => {
        record.states.push(this.state);
        report(`context ${record.index} ${this.state}`);
      });
      if (audio.suspended) nativeSuspend.call(this);
      const collector = this.createGain();
      const passedOn = this.createGain();
      passedOn.gain.value = 0;
      const sink = this.createGain();
      sink.gain.value = 0;
      nativeConnect.call(collector, passedOn);
      nativeConnect.call(passedOn, this.destination);
      nativeConnect.call(sink, this.destination);
      this.midiEvilCollector = collector;
      this.audioWorklet
        .addModule(workletUrl)
        .then(() => {
          const listener = new AudioWorkletNode(this, "midi-evil-tap");
          listener.port.onmessage = (message) => received(record, message.data);
          nativeConnect.call(collector, listener);
          nativeConnect.call(listener, sink);
          audio.stopTheLiveSound = () => listener.port.postMessage("stop");
          record.workletReady = true;
        })
        .catch((error) => audio.errors.push(`the tap's worklet: ${error}`));
      audio.live = this;
    }

    resume() {
      const lifted = audio.fingerLifts && ["touchend", "click"].includes(window.event?.type);
      if (audio.suspended && !lifted) return Promise.resolve();
      audio.suspended = false;
      return nativeResume.call(this);
    }
  }
  window.AudioContext = TappedContext;
  AudioNode.prototype.connect = function (target, ...rest) {
    if (target instanceof AudioDestinationNode && this.context.midiEvilCollector) {
      nativeConnect.call(this, this.context.midiEvilCollector);
      return target;
    }
    return nativeConnect.call(this, target, ...rest);
  };

  audio.holdSuspended = () => {
    audio.suspended = true;
    if (audio.live) nativeSuspend.call(audio.live);
  };
  audio.resumesOnlyAsAFingerLifts = () => {
    audio.holdSuspended();
    audio.fingerLifts = true;
  };
  audio.release = () => {
    audio.suspended = false;
    audio.fingerLifts = false;
  };
  audio.state = () => audio.live?.state ?? "none";
  // The loudest sample of the chunks that reached the page between two of its clock's readings.
  audio.peakBetween = (from, to = Infinity) =>
    audio.chunks.filter((chunk) => chunk.arrivedAt >= from && chunk.arrivedAt <= to).reduce((peak, chunk) => Math.max(peak, chunk.peak), 0);
  // Whether the worklet has been recording, and for how long, since `from`.
  audio.listenedSince = (from) => audio.chunks.filter((chunk) => chunk.arrivedAt >= from).length * 4096 / (audio.live?.sampleRate ?? 48000);
  // Every sample one context recorded since `from`, with the first one's frame, for the onset
  // detector; null when nothing was recorded.
  audio.recording = (from) => {
    const chunks = audio.chunks.filter((chunk) => chunk.arrivedAt >= from && chunk.context === audio.contexts.length - 1);
    if (!chunks.length) return null;
    const samples = [];
    for (const chunk of chunks) for (const sample of chunk.samples) samples.push(sample);
    // Where a chunk's frame is not the one due: by how many frames, and how long after the first
    // sound of the recording. Frames the audio went on without shift every chunk after them.
    // Chromium also stamps a chunk early at times and the next one right again, which loses
    // nothing, so the recording has a gap only when the differences do not cancel out.
    const heardFrom = chunks.find((chunk) => chunk.peak > HEARD)?.frame ?? chunks[0].frame;
    const gaps = chunks.slice(1).flatMap((chunk, index) => {
      const due = chunks[index].frame + 4096;
      return chunk.frame === due ? [] : [{ frames: chunk.frame - due, secondsAfterHeard: (due - heardFrom) / chunk.sampleRate }];
    });
    return { firstFrame: chunks[0].frame, sampleRate: chunks[0].sampleRate, samples, contiguous: gaps.reduce((lost, gap) => lost + gap.frames, 0) === 0, gaps };
  };
  // The longest wait between two animation frames that overlaps `from` to `to`: how long the page
  // answered nothing then. A wait that began before `from` or ended after `to` counts, so a stall
  // that spans the whole window is never missed for want of a frame inside it. Each frame is
  // measured by its timestamp and by the clock read when its callback ran, and the larger gap is
  // the answer: Chromium stamps a frame that ran late with the time it was due, which hides a
  // block of a few tens of milliseconds from the timestamps alone.
  audio.longestFrameBetween = (from, to = Infinity) => {
    let longest = 0;
    for (let index = 1; index < audio.frames.length; index += 1) {
      const [before, after] = [audio.frames[index - 1], audio.frames[index]];
      if (after.ran >= from && before.ran <= to) {
        longest = Math.max(longest, after.stamped - before.stamped, after.ran - before.ran);
      }
    }
    return longest;
  };
  // Every frame between `from` and `to` longer than `milliseconds` by either clock, for a row to
  // print beside its bound: when each ended, and how long it took by each.
  audio.framesOver = (milliseconds, from, to = Infinity) => {
    const over = [];
    for (let index = 1; index < audio.frames.length; index += 1) {
      const [before, after] = [audio.frames[index - 1], audio.frames[index]];
      const [ran, stamped] = [after.ran - before.ran, after.stamped - before.stamped];
      if (after.ran >= from && before.ran <= to && Math.max(ran, stamped) > milliseconds) {
        over.push({ endedAt: Math.round(after.ran - from), ran: Math.round(ran), stamped: Math.round(stamped) });
      }
    }
    return over;
  };
  audio.block = (milliseconds) => {
    const until = performance.now() + milliseconds;
    while (performance.now() < until) {
      // The page's thread is held, as a long render holds it.
    }
  };
  const frame = (stamped) => {
    audio.frames.push({ stamped, ran: performance.now() });
    if (audio.frames.length > 20000) audio.frames.splice(0, 10000);
    requestAnimationFrame(frame);
  };
  requestAnimationFrame(frame);
  // When the page's listeners heard each press: a key sent while the page is held is heard only
  // once it is let go.
  for (const name of ["keydown", "pointerdown"]) {
    window.addEventListener(name, (event) => audio.inputs.push({ name, key: event.key ?? "", heardAt: performance.now() }), true);
  }
  if (reportThroughConsole) {
    document.addEventListener("DOMContentLoaded", () => {
      for (const id of ["midi-evil-current", "midi-evil-live"]) {
        const element = document.getElementById(id);
        new MutationObserver(() => console.log(`${id}: ${element.textContent}`)).observe(element, { childList: true, characterData: true, subtree: true });
      }
    });
  }
}

// Onsets in a recording: the peak of every 2.5 ms, held over 12.5 ms so a low note's own period
// leaves no dips, and an onset wherever that rises above 1.15 times the median of the 200 ms
// before it and above 0.02, at least 250 ms after the last. Good to about 12 ms. Returns their
// times on the context's clock, in seconds.
export function onsets(recording) {
  if (!recording) return [];
  const { samples, sampleRate, firstFrame } = recording;
  const hop = Math.round(sampleRate * 0.0025);
  const hops = Math.floor(samples.length / hop);
  const peaks = new Float32Array(hops);
  for (let index = 0; index < hops; index += 1) {
    let peak = 0;
    for (let sample = index * hop; sample < (index + 1) * hop; sample += 1) peak = Math.max(peak, Math.abs(samples[sample]));
    peaks[index] = peak;
  }
  const held = peaks.map((_, index) => Math.max(...peaks.slice(Math.max(0, index - 4), index + 1)));
  const audible = peaks.findIndex((peak) => peak > 1e-4);
  if (audible < 0) return [];
  const look = Math.round(0.2 / 0.0025);
  const found = [];
  let previous = -Infinity;
  for (let index = audible; index < hops; index += 1) {
    const before = Array.from(held.slice(Math.max(audible, index - look), index)).sort((first, second) => first - second);
    const baseline = before.length >= 8 ? before[Math.floor(before.length / 2)] : 0;
    const time = (firstFrame + index * hop) / sampleRate;
    if (held[index] > 0.02 && held[index] > 1.15 * Math.max(baseline, 1e-4) && time - previous > 0.25) {
      found.push(time);
      previous = time;
    }
  }
  return found;
}
