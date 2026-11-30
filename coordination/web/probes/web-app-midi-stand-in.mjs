// What the web gate gives the page for the browser's MIDI. `installMidiStandIn` is installed
// before the page's own scripts in every row of the midi group but the one through a real port:
// it replaces navigator.requestMIDIAccess with one that counts every request and answers it as
// the row says, with an access object whose inputs the probe adds, removes, opens, leaves pending
// or refuses to open, and sends from, and which records every listener set and taken off. So
// every state has a row in both browsers, whatever either offers of its own.
//
// The probe steers it through `window.midiEvilMidi`:
//   answer            how a request is answered: "grant", "refuse" or "hold" (left unanswered
//                     until `answerRequests`);
//   addInput(id, name, { ahead, opening })
//                     an input appears — first in the list when `ahead` — whose opening is
//                     "open", "pending" (the promise resolves with the device gone: the port
//                     reads disconnected, its connection pending), "pending-listed" (resolves
//                     with the port still reading connected, its connection pending), "fail" or
//                     "hold" (unanswered until `answerOpening`);
//   removeInput(id, { kept })
//                     an input goes: taken out of the map, or, `kept`, left in it reading
//                     disconnected, as a browser may keep an unplugged port;
//   makeOpen(id)      a pending one's device comes back;
//   send(id, bytes)   the input sends a message to whatever listener it has;
//   requests, opens, listenerLog, sentToNobody, listening(id)
//                     what the page asked for and set.
// Every change the browser would announce is announced a task later, as a browser's is. With
// `sendsNothing` the input's send reaches no listener: the take row's negative control.

// Runs in the page, so it closes over nothing of this module's.
export function installMidiStandIn({ supported = true, sendsNothing = false } = {}) {
  const midi = (window.midiEvilMidi = {
    answer: "grant",
    requests: 0,
    requestOptions: [],
    pendingRequests: [],
    opens: [],
    listenerLog: [],
    sentToNobody: 0,
    sent: 0,
  });
  if (!supported) {
    delete Navigator.prototype.requestMIDIAccess;
    delete navigator.requestMIDIAccess;
    return;
  }
  const later = (callback) => setTimeout(callback, 0);
  const inputs = new Map();
  const access = { inputs, outputs: new Map(), sysexEnabled: false, onstatechange: null };
  const announce = (port) => {
    later(() => {
      const event = { port };
      if (typeof port.onstatechange === "function") port.onstatechange(event);
      if (typeof access.onstatechange === "function") access.onstatechange(event);
    });
  };

  class StandInInput {
    constructor(id, name, opening) {
      this.id = id;
      this.name = name;
      this.manufacturer = "MIDI Evil's gate";
      this.version = "1";
      this.type = "input";
      this.state = "connected";
      this.connection = "closed";
      this.onstatechange = null;
      this.opening = opening;
      this.heldOpenings = [];
      this.handler = null;
    }

    get onmidimessage() {
      return this.handler;
    }

    set onmidimessage(handler) {
      const set = typeof handler === "function";
      midi.listenerLog.push({ id: this.id, set, at: performance.now() });
      this.handler = set ? handler : null;
    }

    open() {
      midi.opens.push(this.id);
      return new Promise((resolve, reject) => {
        const settle = (how) => {
          if (how === "fail") {
            reject(new DOMException(`${this.name} is busy`, "InvalidAccessError"));
            return;
          }
          if (how === "pending") {
            this.state = "disconnected";
            this.connection = "pending";
          } else if (how === "pending-listed") {
            this.connection = "pending";
          } else {
            this.state = "connected";
            this.connection = "open";
          }
          announce(this);
          resolve(this);
        };
        if (this.opening === "hold") this.heldOpenings.push(settle);
        else later(() => settle(this.opening));
      });
    }

    close() {
      this.connection = "closed";
      announce(this);
      return Promise.resolve(this);
    }
  }

  midi.addInput = (id, name, { ahead = false, opening = "open" } = {}) => {
    const input = new StandInInput(id, name, opening);
    const rest = [...inputs.entries()];
    inputs.clear();
    if (ahead) inputs.set(id, input);
    for (const [key, value] of rest) inputs.set(key, value);
    if (!ahead) inputs.set(id, input);
    announce(input);
  };
  midi.removeInput = (id, { kept = false } = {}) => {
    const input = inputs.get(id);
    if (!kept) inputs.delete(id);
    input.state = "disconnected";
    announce(input);
  };
  midi.makeOpen = (id) => {
    const input = inputs.get(id);
    input.state = "connected";
    input.connection = "open";
    // The device is back for good: an opening asked for after this opens.
    input.opening = "open";
    announce(input);
  };
  // Answers the oldest opening of `id` still waiting, as `how`.
  midi.answerOpening = (id, how = "open", which = 0) => {
    const input = inputs.get(id);
    const [settle] = input.heldOpenings.splice(which, 1);
    settle(how);
  };
  midi.heldOpenings = (id) => inputs.get(id).heldOpenings.length;
  midi.listening = (id) => Boolean(inputs.get(id)?.handler);
  midi.send = (id, bytes) => {
    const input = inputs.get(id);
    midi.sent += 1;
    if (sendsNothing) return;
    if (!input?.handler) {
      midi.sentToNobody += 1;
      return;
    }
    input.handler({ data: new Uint8Array(bytes), timeStamp: performance.now() });
  };
  midi.answerRequests = (how) => {
    for (const { resolve, reject } of midi.pendingRequests.splice(0)) {
      if (how === "grant") resolve(access);
      else reject(new DOMException("Permission to use Web MIDI API was not granted.", "NotAllowedError"));
    }
  };
  navigator.requestMIDIAccess = function requestMIDIAccess(options) {
    midi.requests += 1;
    midi.requestOptions.push(options ?? null);
    return new Promise((resolve, reject) => {
      if (midi.answer === "hold") midi.pendingRequests.push({ resolve, reject });
      else later(() => {
        midi.pendingRequests.push({ resolve, reject });
        midi.answerRequests(midi.answer);
      });
    });
  };
}
