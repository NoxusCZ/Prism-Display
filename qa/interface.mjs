import { JSDOM } from "jsdom";
import { readFileSync, readdirSync } from "node:fs";
import assert from "node:assert/strict";

const js = readdirSync("dist/assets").filter((name) =>
  /^index-.*\.js$/.test(name),
);
assert.equal(js.length, 1);
const source = readFileSync("dist/assets/" + js[0], "utf8");
const dom = new JSDOM('<div id="root"></div>', {
  url: "http://localhost/",
  runScripts: "outside-only",
  pretendToBeVisual: true,
});
const w = dom.window,
  d = w.document;
const errors = [],
  events = [],
  callbacks = new Map();
w.addEventListener("error", (e) => errors.push(e.message));
const me = {
  name: "Sender",
  ip: "192.0.2.1",
  port: 48972,
  os: "Windows",
  id: "a",
  connection_type: "Lan",
};
const peer = { ...me, id: "b", name: "Receiver", ip: "192.0.2.2", os: "macOS" };
const session = {
  state: "idle",
  error: "",
  settings: null,
  peer: "Receiver",
  host: true,
  code: "",
  wired: false,
};
const snapshot = { me, devices: [], session, warning: "", discoverable: true };
w.isTauri = true;
w.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
w.__TAURI_INTERNALS__ = {
  metadata: { currentWindow: { label: "main" } },
  transformCallback(cb) {
    const id = callbacks.size + 1;
    callbacks.set(id, cb);
    return id;
  },
  async invoke(cmd, args) {
    if (cmd === "snapshot") return structuredClone(snapshot);
    if (cmd === "plugin:event|listen") return args.handler;
    events.push({ cmd, args });
  },
};
w.HTMLElement.prototype.setPointerCapture = function () {};
const wait = (ms = 30) => new Promise((resolve) => setTimeout(resolve, ms));
const q = (s) => d.querySelector(s);
const click = async (el) => {
  assert(el, "element unavailable");
  el.click();
  await wait();
};
const button = (label, parent = d) =>
  [...parent.querySelectorAll("button")].find(
    (el) => el.textContent.trim() === label,
  );
const calls = (cmd) => events.filter((e) => e.cmd === cmd).map((e) => e.args);
const check = (name) => {
  assert.deepEqual(errors, []);
  console.log("PASS", name);
};
const enter = async (v) => {
  const field = q("#ip");
  Object.getOwnPropertyDescriptor(
    w.HTMLInputElement.prototype,
    "value",
  ).set.call(field, v);
  field.dispatchEvent(new w.Event("input", { bubbles: true }));
  await wait();
  await click(q("form button"));
};
const change = async (el, v) => {
  el.value = v;
  el.dispatchEvent(new w.Event("change", { bubbles: true }));
  await wait();
};
const pointer = (kind, x = 520, y = 330) =>
  q(".surface").dispatchEvent(
    new w.PointerEvent(kind, {
      bubbles: true,
      clientX: x,
      clientY: y,
      pointerId: 6,
      button: 0,
    }),
  );
const key = (kind, code = "KeyA") =>
  w.dispatchEvent(new w.KeyboardEvent(kind, { code, bubbles: true }));
try {
  w.eval(source);
  await wait(400);
  assert.equal(button("Mirror").getAttribute("aria-pressed"), "true");
  assert.match(d.body.textContent, /Searching for devices/);
  await click(q('[title="Refresh discovery"]'));
  assert.equal(calls("refresh").length, 1);
  check("startup, default mode and discovery refresh");
  await click(q('[title="Connection guide"]'));
  assert.match(q("[role=dialog]").textContent, /Confirm/);
  w.dispatchEvent(new w.KeyboardEvent("keydown", { key: "Escape" }));
  await wait();
  assert.equal(q("[role=dialog]"), null);
  check("guide and Escape dismissal");
  await click(button("Connect by IP"));
  await enter("999.0.0.30");
  assert.match(q("[role=alert]").textContent, /valid IPv4/);
  assert.equal(calls("connect").length, 0);
  await enter(peer.ip);
  assert.equal(calls("connect")[0].device.ip, peer.ip);
  assert.equal(calls("connect")[0].settings.control, false);
  assert.match(q("[role=status]").textContent, /Waiting/);
  session.state = "calling";
  await wait(340);
  session.state = "idle";
  session.error = "No response from the receiver.";
  await wait(340);
  assert.equal(q("#ip").value, peer.ip);
  assert.match(q("form [role=alert]").textContent, /No response/);
  await click(q('.modal [title="Close"]'));
  session.error = "";
  check("connection progress and retry preserve the receiver IP");
  check("invalid address rejected and valid manual connection dispatched");
  snapshot.devices = [peer];
  await wait(350);
  await click(button("Extend"));
  await click(q('[title="Display settings"]'));
  assert.match(q("aside").textContent, /Parsec/);
  for (const [side, x, y] of [
    ["Above", 0, -1],
    ["Right", 1, 0],
    ["Below", 0, 1],
    ["Left", -1, 0],
  ]) {
    await click(button(side));
    assert.equal(button(side).getAttribute("aria-pressed"), "true");
    assert.equal(
      q(".arrange div + div").style.transform.replaceAll(" ", ""),
      `translate(${87 * x}px,${53 * y}px)`,
    );
  }
  await change(q("#size"), "2560");
  await click(button("120 Hz"));
  await click(q('[aria-label="Allow remote input"]'));
  await click(q('[aria-label="Game mode"]'));
  assert.equal(
    q('[aria-label="Game mode"]').getAttribute("aria-checked"),
    "true",
  );
  await click(q('[aria-label="Game mode"]'));
  await click(button("Save settings"));
  const saved = JSON.parse(w.localStorage.display);
  assert.deepEqual(saved.config.position, { x: -1, y: 0 });
  check("all four positions move the preview and save the selected edge");
  assert.equal(saved.control, false);
  assert.deepEqual(
    [
      saved.config.width,
      saved.config.height,
      saved.config.refresh_rate,
      saved.config.mode,
    ],
    [2560, 1440, 120, "Extend"],
  );
  me.os = "macOS";
  await wait(330);
  await click(q('[title="Display settings"]'));
  assert.ok(q('[aria-label="HiDPI"]'));
  assert.doesNotMatch(q("aside").textContent, /Parsec/);
  await click(q('aside [title="Close"]'));
  check("Mac HiDPI controls");
  await click(button("Connect"));
  assert.equal(calls("connect")[1].device.name, peer.name);
  assert.equal(calls("connect")[1].settings.control, true);
  check(
    "preset selection, driver notice, nearby peer and non-persistent control permission",
  );
  Object.assign(session, {
    state: "pair",
    code: "01234567",
    settings: calls("connect")[0].settings,
  });
  await wait(330);
  assert.equal(q(".digits").textContent, "0123 4567");
  assert.match(q(".modal").textContent, /View only/);
  assert.equal(calls("confirm").length, 0);
  await click(button("Codes match"));
  assert.equal(calls("confirm").length, 1);
  session.state = "waiting";
  await wait(330);
  assert.ok(!button("Codes match"));
  await click(button("Cancel"));
  assert.equal(calls("disconnect").length, 1);
  check(
    "explicit pairing confirmation, leading zero, waiting and cancellation",
  );
  session.state = "active";
  session.live_control = true;
  session.windows_host = true;
  session.awake = true;
  await wait(330);
  assert.match(q(".pill").textContent, /Keep awake on/);
  assert.match(q("h1").textContent, /Mirroring/);
  assert(q('[title="Display settings"]').disabled);
  check("active host and locked settings");
  await click(button("Allow remote input"));
  assert.equal(calls("set_control")[0].enabled, true);
  assert.equal(calls("set_control")[0].code, session.code);
  session.settings = { ...session.settings, control: true };
  await wait(340);
  await click(button("Stop remote input"));
  assert.equal(calls("set_control")[1].enabled, false);
  session.settings = { ...session.settings, control: false };
  check("sender can allow and revoke input while sharing");
  session.host = false;
  session.awake = false;
  await wait(340);
  assert.match(q(".hud .pill").textContent, /Keep awake retrying/);
  check("sender and receiver display local sleep prevention status");
  key("keydown");
  pointer("pointerdown");
  pointer("pointermove");
  pointer("pointerup");
  key("keyup");
  assert.equal(calls("hid").length, 0);
  await wait();
  assert.match(q(".notice").textContent, /Allow remote input/);
  await change(q('[title="Request resolution"]'), "3840");
  assert.equal(calls("change")[0].config.height, 2160);
  check("view-only input blocked, receiver display request");
  session.settings = calls("connect")[1].settings;
  await wait(350);
  key("keydown");
  key("keyup");
  assert.equal(calls("hid").length, 0);
  pointer("pointerdown");
  pointer("pointermove", 551, 355);
  key("keydown");
  w.dispatchEvent(new w.Event("blur"));
  await wait();
  const inputs = calls("hid").map((e) => e.event);
  assert.deepEqual(
    inputs.map((i) => [i.type, i.down]),
    [
      ["MouseButton", true],
      ["MouseMove", undefined],
      ["KeyEvent", true],
      ["MouseButton", false],
      ["KeyEvent", false],
    ],
  );
  assert.equal(inputs[3].x, inputs[1].x);
  pointer("pointerdown");
  pointer("pointercancel");
  pointer("lostpointercapture");
  pointer("pointerup");
  await wait();
  assert.deepEqual(
    calls("hid")
      .slice(5)
      .map((e) => e.event.down),
    [true, false],
  );
  check(
    "drag and key release on blur, pointer cancellation without duplicate releases",
  );
  const start = calls("hid").length;
  assert(q(".hud.controlling"));
  pointer("pointerdown", 380, 115);
  pointer("pointerup", 380, 115);
  const command = (type, code, metaKey) =>
    w.dispatchEvent(
      new w.KeyboardEvent(type, { bubbles: true, code, metaKey }),
    );
  command("keydown", "MetaLeft", true);
  command("keydown", "KeyT", true);
  command("keyup", "MetaLeft", false);
  await wait();
  assert.deepEqual(
    calls("hid")
      .slice(start)
      .map(({ event: e }) => [e.code ?? e.type, e.down]),
    [
      ["MouseButton", true],
      ["MouseButton", false],
      ["CommandLeft", true],
      ["KeyT", true],
      ["KeyT", false],
      ["CommandLeft", false],
    ],
  );
  check("tab-strip click and Mac Command+T with missing WebKit keyup");
  const letters = () => {
    for (const [code, key] of [
      ["KeyA", "a"],
      ["Digit6", "ž"],
      ["Equal", "+"],
    ]) {
      for (const type of ["keydown", "keyup"])
        d.activeElement.dispatchEvent(
          new w.KeyboardEvent(type, { bubbles: true, key, code }),
        );
    }
  };
  assert.equal(d.activeElement, q(".surface"));
  const typing = calls("hid").length;
  letters();
  command("keydown", "KeyT", true);
  await wait();
  assert.deepEqual(
    calls("hid")
      .slice(typing)
      .map(({ event: e }) => e.value ?? [e.code, e.down]),
    [
      "a",
      "ž",
      "+",
      ["CommandLeft", true],
      ["KeyT", true],
      ["KeyT", false],
      ["CommandLeft", false],
    ],
  );
  check("Mac text and Command+T with a missing modifier keydown");
  session.settings = { ...session.settings, game_mode: true };
  session.game_text = true;
  await wait(350);
  const before = calls("hid").length;
  letters();
  pointer("pointerdown");
  pointer("pointercancel");
  pointer("pointermove");
  key("keydown");
  key("keyup");
  pointer("pointerdown");
  pointer("pointerup");
  q(".surface").dispatchEvent(
    new w.WheelEvent("wheel", {
      bubbles: true,
      clientX: 512,
      clientY: 384,
      deltaY: 5,
    }),
  );
  await wait();
  const game = calls("hid")
    .slice(before)
    .map((i) => i.event);
  assert.deepEqual(
    game.map((i) => i.type),
    ["MouseButton", "MouseButton", "MouseButton", "Scroll"],
  );
  assert.deepEqual(
    game.slice(0, 3).map((i) => i.down),
    [true, true, false],
  );
  assert.deepEqual([...game[3].at], [0.5, 0.5]);
  const typed = calls("hid").length;
  letters();
  for (const code of ["Backspace", "Enter", "Escape", "Tab"]) {
    d.activeElement.dispatchEvent(
      new w.KeyboardEvent("keydown", { bubbles: true, code, key: code }),
    );
  }
  d.activeElement.dispatchEvent(
    new w.KeyboardEvent("keydown", {
      bubbles: true,
      code: "KeyT",
      key: "t",
      metaKey: true,
    }),
  );
  w.dispatchEvent(new w.Event("blur"));
  letters();
  await wait();
  assert.deepEqual(
    calls("hid")
      .slice(typed)
      .map(({ event }) => event.value ?? event.code),
    ["a", "ž", "+", "Backspace", "Enter"],
  );
  check(
    "Game mode gates text on click and blur, suppresses shortcuts and forwards editing keys",
  );
  await click(button("Disconnect"));
  assert.equal(calls("disconnect").length, 2);
  session.state = "idle";
  await wait(340);
  assert.ok(button("Connect by IP"));
  check("disconnect and return to launcher");
} finally {
  w.close();
}
