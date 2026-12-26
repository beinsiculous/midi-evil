// Fingers on a page with a touch screen, each by its number. Chromium's come through its own
// input, so the page is told of each as a browser tells it. Playwright gives Firefox no second
// finger, so there the events are made by hand, in the order a browser sends them, and carry no
// leave to sound: a row on it wakes the sound by a key first.
export async function fingersOf(probe) {
  const down = new Map();
  if (probe.browserName === "chromium") {
    const session = await probe.page.context().newCDPSession(probe.page);
    const send = (type, ids) => session.send("Input.dispatchTouchEvent", { type, touchPoints: ids.map((id) => ({ id, ...down.get(id) })) });
    return {
      press: (id, at) => (down.set(id, at), send("touchStart", [...down.keys()])),
      move: (id, at) => (down.set(id, at), send("touchMove", [...down.keys()])),
      // Given a finger, it lifts that one and leaves the rest down.
      lift: async (id) => {
        await send("touchEnd", [id]);
        down.delete(id);
      },
    };
  }
  const tell = (id, at, pointer, touch) =>
    probe.page.evaluate(
      ({ id, at, pointer, touch, down }) => {
        const canvas = document.getElementById("midi-evil-canvas");
        const make = ([identifier, { x, y }]) => new Touch({ identifier, target: canvas, clientX: x, clientY: y });
        const shared = { bubbles: true, cancelable: true, composed: true };
        canvas.dispatchEvent(new PointerEvent(pointer, { ...shared, pointerId: id + 10, pointerType: "touch", isPrimary: down[0]?.[0] === id || down.length === 0, button: 0, buttons: pointer === "pointerup" ? 0 : 1, clientX: at.x, clientY: at.y }));
        const touches = down.map(make);
        canvas.dispatchEvent(new TouchEvent(touch, { ...shared, touches, targetTouches: touches, changedTouches: [make([id, at])] }));
      },
      { id, at, pointer, touch, down: [...down] },
    );
  return {
    press: (id, at) => (down.set(id, at), tell(id, at, "pointerdown", "touchstart")),
    move: (id, at) => (down.set(id, at), tell(id, at, "pointermove", "touchmove")),
    lift: (id) => {
      const at = down.get(id);
      down.delete(id);
      return tell(id, at, "pointerup", "touchend");
    },
  };
}
