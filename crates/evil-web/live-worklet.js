// MIDI Evil's live sound, in the browser's audio thread. The page registers this script once with
// its audio context, as live-worklet.js?<its release>, and makes one node of it with the compiled
// module of crates/evil-live-worklet, the workstation's own synth and pads, which this script instantiates:
// a module needs nothing from here, and an audio worklet's scope can fetch nothing.
//
// It imports nothing and only registers a class, so there is nothing in evaluating it that a second
// try could cure, and a page never has to register it twice.
//
// It says up, with this script's release and the module's; answers each numbered message with
// whether its sound was taken, and why not; tells of the pads' own repeats with the context's frame
// their block began at; and says failed when it stops for a reason of its own.
// What the page posts it is bytes both sides of crates/evil-live-worklet read, with the sampled
// audio beside them as arrays, or end, after which the browser may drop the node.

// The release this script is, written in by scripts/build_wasm.sh.
const RELEASE = "midi-evil-build-unstamped";

// The most messages taken in one block of audio, so that a burst of them cannot hold it up. While
// the context is suspended no block comes, and as many are taken as they arrive.
const MESSAGES_A_BLOCK = 256;

registerProcessor(
  "midi-evil-live",
  class extends AudioWorkletProcessor {
    constructor({ processorOptions: { module } }) {
      super();
      this.playing = true;
      this.waiting = [];
      this.taken = 0;
      this.port.onmessage = ({ data }) => {
        if (data.end) {
          this.end();
        } else if (this.playing) {
          this.waiting.push(data);
          this.takeWhatWaits();
        }
      };
      this.guarded(() => {
        this.wasm = new WebAssembly.Instance(module, {}).exports;
        const identity = this.read(this.wasm.live_identity(), this.wasm.live_identity_length());
        this.port.postMessage({ kind: "up", script: RELEASE, module: identity });
      });
    }

    // Lets go of the instruments and their memory, and of the node at the next block.
    end() {
      this.playing = false;
      this.waiting = [];
      this.wasm = null;
      this.port.onmessage = null;
    }

    // An error in answering a message is not one the browser tells the page of.
    guarded(work) {
      try {
        work();
      } catch (error) {
        this.end();
        this.port.postMessage({ kind: "failed", reason: String(error) });
      }
    }

    // A copy of the module's bytes, whose memory may have moved since it was last looked at.
    read(place, length) {
      return new Uint8Array(this.wasm.memory.buffer, place, length).slice();
    }

    takeWhatWaits() {
      this.guarded(() => {
        while (this.playing && this.waiting.length > 0 && this.taken < MESSAGES_A_BLOCK) {
          this.taken += 1;
          this.take(this.waiting.shift());
        }
      });
    }

    take({ number, bytes, samples }) {
      const { wasm } = this;
      const room = wasm.live_message_room(bytes.length);
      if (room !== 0) new Uint8Array(wasm.memory.buffer, room, bytes.length).set(bytes);
      for (const audio of samples) {
        const place = wasm.live_sample_room(audio.length);
        // The module refuses a sound that comes without all its samples.
        if (place === 0) break;
        new Float32Array(wasm.memory.buffer, place, audio.length).set(audio);
      }
      const refused = wasm.live_take() !== 0;
      if (number === undefined) return;
      const refusal = refused ? this.read(wasm.live_refusal(), wasm.live_refusal_length()) : undefined;
      this.port.postMessage({ kind: "answer", number, refusal });
    }

    process(_inputs, [output]) {
      this.taken = 0;
      this.takeWhatWaits();
      if (!this.playing) return false;
      const { wasm } = this;
      const [left, right] = output;
      const block = left.length;
      wasm.live_render();
      left.set(new Float32Array(wasm.memory.buffer, wasm.live_left(), block));
      right.set(new Float32Array(wasm.memory.buffer, wasm.live_right(), block));
      const told = wasm.live_repeats_length();
      if (told !== 0) {
        const bytes = this.read(wasm.live_repeats(), told);
        this.port.postMessage({ kind: "repeats", frame: currentFrame, bytes });
      }
      return true;
    }
  },
);
