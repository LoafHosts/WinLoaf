// Seelen can only start a widget from JavaScript. This hands over to Rust right away: it passes
// messages in, does what comes back, and decides nothing itself.
const seelen = window.__TAURI_INTERNALS__;
const label = seelen.metadata.currentWindow.label;
const [id, query] = atob(label.replaceAll("-", "+").replaceAll("_", "/")).split("?");

// ---- Messages in ----

const encoder = new TextEncoder();
const decoder = new TextDecoder();
let rust;

function pass(json) {
  const zone = -new Date().getTimezoneOffset();
  const text = encoder.encode(`{"now":${Date.now()},"zone":${zone},"msg":${json}}`);
  const at = rust.alloc(text.length);
  new Uint8Array(rust.memory.buffer, at, text.length).set(text);
  rust.receive(at, text.length);
}
const tell = (message) => pass(JSON.stringify(message));

// ---- Seelen's events ----

const wanted = new Set();
let socket;
let connected;

function connect() {
  connected = seelen.invoke("get_self_token").then(({ token, endpoint }) =>
    new Promise((done) => {
      socket = new WebSocket(`${endpoint}?token=${encodeURIComponent(token)}`);
      socket.onopen = () => {
        for (const event of wanted) subscribe("subscribe", event);
        done();
      };
      socket.onmessage = ({ data }) => {
        if (!data.startsWith('{"type":"event"')) return;
        if (data.slice(0, 80).includes(COPIES)) takeCopies(JSON.parse(data).payload);
        else pass(`{"data":${data}}`);
      };
      socket.onclose = () => {
        done();
        setTimeout(connect, 1000);
      };
    })
  );
}

function subscribe(type, event) {
  if (socket?.readyState !== WebSocket.OPEN) return connected;
  socket.send(JSON.stringify({ type, event }));
}

// ---- Copied pictures ----

// Seelen sends every picture whole, megabytes of text each time. Rust and the rows get small ones,
// because Rust's memory in a page never shrinks again. They go with their copy, and all of them
// when Rust stops listening.
const COPIES = "clipboard::data-changed";
const small = 68;
const shots = new Map();
let taking = Promise.resolve();

function takeCopies(copies) {
  taking = taking.then(() => lighten(copies)).catch((error) => console.error("notch: copies:", error));
}

async function lighten(copies) {
  const there = new Set(copies.history.map((copy) => copy.id));
  for (const id of [...shots.keys()]) if (!there.has(id)) letGo(id);
  const give = () => tell({ data: { event: COPIES, payload: copies } });
  // Without this Rust erases them anyway.
  const kept = localStorage.getItem("keepCopies") === "1";
  const pictures = copies.history.filter(({ content }) => content.bitmap);
  pictures.sort((a, b) => b.timestamp - a.timestamp);
  const fresh = [];
  pictures.forEach(({ id, content }, i) => {
    // As many as Rust has rows.
    if (kept && i < 40 && !shots.has(id)) fresh.push([id, content, content.bitmap]);
    content.bitmap = shots.get(id)?.url ?? "";
  });
  give();
  for (const [id, content, webp] of fresh) {
    if (!wanted.has(COPIES)) break;
    try {
      shots.set(id, await shrink(webp));
      content.bitmap = shots.get(id).url;
    } catch {
      // Not a picture the browser can read. Its row keeps the icon.
    }
  }
  if (!wanted.has(COPIES)) [...shots.keys()].forEach(letGo);
  else if (fresh.length) give();
}

async function shrink(webp) {
  const whole = new Blob([Uint8Array.from(atob(webp), (c) => c.charCodeAt(0))], { type: "image/webp" });
  const full = await createImageBitmap(whole);
  const { width, height } = full;
  const side = Math.min(width, height);
  const canvas = new OffscreenCanvas(small, small);
  const paint = canvas.getContext("2d");
  paint.imageSmoothingQuality = "high";
  paint.drawImage(full, (width - side) / 2, (height - side) / 2, side, side, 0, 0, small, small);
  full.close();
  return { whole, width, height, url: URL.createObjectURL(await canvas.convertToBlob()) };
}

function letGo(id) {
  URL.revokeObjectURL(shots.get(id).url);
  shots.delete(id);
}

/** The whole picture for the tooltip, as large as fits above or below any row. */
function enlarge({ whole, width, height }) {
  const part = Math.min(1, 360 / width, 160 / height);
  const image = new Image(width * part, height * part);
  image.onload = image.onerror = () => URL.revokeObjectURL(image.src);
  image.src = URL.createObjectURL(whole);
  return image;
}

// ---- The helper ----

// A small program of our own for what a page may not do. It ends with Seelen, so each notch
// starts it. A second one leaves at once.
const helper = "http://127.0.0.1:47613/__KEY__";
let tries = 0;

function follow() {
  const news = new EventSource(`${helper}/news`);
  news.onopen = () => (tries = 0);
  news.onmessage = ({ data }) => pass(`{"data":{"event":"helper","payload":${data}}}`);
  news.addEventListener("shortcut", ({ data }) => tell({ ui: { act: "fire", arg: JSON.parse(data) } }));
  news.addEventListener("beat", ({ data }) => dance(Number(data)));
  news.onerror = () => {
    news.close();
    if (tries === 0) tell({ data: { event: "helper", payload: {} } });
    if (tries++ % 20 === 0) startHelper();
    setTimeout(follow, 1500);
  };
}

async function startHelper() {
  const { APPDATA } = await seelen.invoke("get_user_envs");
  const path = `${APPDATA}\\com.seelen.seelen-ui\\widgets\\winloaf-notch\\winloaf-helper.exe`;
  await seelen.invoke("open_file", { path });
}

const help = (what, body) =>
  fetch(`${helper}/${what}`, { method: "POST", body: JSON.stringify(body) });

// Each bar passes the loudness on to the next one.
const loud = [0, 0, 0, 0];
function dance(now) {
  loud.unshift(now);
  loud.length = 4;
  const bars = document.querySelector("#notch:not(.open) .bars")?.children;
  if (bars) loud.forEach((l, i) => bars[i].style.setProperty("--now", l));
}

// ---- What Rust can ask for ----

const timers = {};
const can = {
  call({ cmd, args, reply }) {
    const answer = seelen.invoke(cmd, args);
    if (!reply) return answer;
    answer.then(
      (value) =>
        reply === COPIES ? takeCopies(value) : tell({ data: { event: reply, payload: value ?? null } }),
      (error) => {
        console.error(`notch: ${cmd} failed:`, error);
        tell({ failed: reply });
      },
    );
  },
  helper({ what, body, reply }) {
    const failed = () => reply && tell({ failed: reply });
    help(what, body).then((response) => response.json()).then((payload) => {
      if (payload?.done === false) failed();
      else if (reply) tell({ data: { event: reply, payload } });
    }, failed);
  },
  listen(event) {
    wanted.add(event);
    return subscribe("subscribe", event);
  },
  unlisten(event) {
    wanted.delete(event);
    subscribe("unsubscribe", event);
    if (event === COPIES) takeCopies({ history: [] });
  },
  after({ name, ms }) {
    clearTimeout(timers[name]);
    timers[name] = setTimeout(() => tell({ timer: name }), ms);
  },
  save: ({ key, value }) => localStorage.setItem(key, value),
  ghost: (value) => seelen.invoke("plugin:window|set_ignore_cursor_events", { label, value }),
  show: (on) => seelen.invoke(`plugin:window|${on ? "show" : "hide"}`, { label }),
  log: (text) => console.error(`notch: ${text}`),
  beep() {
    const audio = new AudioContext();
    [784, 988, 1319].forEach((pitch, i) => {
      const at = audio.currentTime + i * 0.16;
      const tone = new OscillatorNode(audio, { frequency: pitch });
      const volume = new GainNode(audio, { gain: 0 });
      volume.gain.setValueAtTime(0, at);
      volume.gain.linearRampToValueAtTime(0.18, at + 0.02);
      volume.gain.exponentialRampToValueAtTime(0.001, at + 0.6);
      tone.connect(volume).connect(audio.destination);
      tone.start(at);
      tone.stop(at + 0.6);
    });
    setTimeout(() => audio.close(), 2000);
  },
  paint(html) {
    draft.innerHTML = html;
    match(document.getElementById("notch"), draft.content.firstElementChild);
    const height = settled(() => document.querySelector(".card").offsetHeight);
    for (const row of arrived.splice(0)) enter(row);
    if (!over?.closest(".open, .alert")) hint(null);
    if (typing && !typing.isConnected) giveBack();
    if (height === measured) return;
    // It shrinks once the leaving rows have faded, or it would cut off the ones below them.
    const early = height < measured && leaving.size;
    measured = height;
    if (early) setTimeout(() => tell({ height: measured }), going.duration * faded);
    else tell({ height });
  },
};

async function work(todo) {
  for (const step of todo) {
    const [[name, value]] = Object.entries(step);
    try {
      await can[name](value);
    } catch (error) {
      console.error(`notch: ${name} ${value.cmd ?? ""} failed:`, error);
    }
  }
}

// ---- Painting ----

const draft = document.createElement("template");
let measured = 0;
let held = null;

/** Makes `old` look like `next` but keeps its elements, so animations and drags carry on. */
function match(old, next) {
  if (old.nodeName !== next.nodeName || old.dataset?.key !== next.dataset?.key) {
    old.replaceWith(next.cloneNode(true));
    return;
  }
  // These move on their own.
  if (old.className === "bars") return;
  if (old.nodeType === Node.TEXT_NODE) {
    if (old.data !== next.data) old.data = next.data;
    return;
  }
  for (const { name, value } of next.attributes) {
    if (old.getAttribute(name) !== value) old.setAttribute(name, value);
  }
  for (const { name } of [...old.attributes]) {
    if (!next.hasAttribute(name)) old.removeAttribute(name);
  }
  if (old.type === "range" && old !== held) old.value = next.getAttribute("value");
  if (old.nodeName === "UL") {
    matchRows(old, next);
    return;
  }
  const before = [...old.childNodes];
  const after = [...next.childNodes];
  after.forEach((node, i) => before[i] ? match(before[i], node) : old.append(node));
  before.slice(after.length).forEach((node) => node.remove());
}

// Rows are told apart by key, so each one folds away from where it was.

const still = matchMedia("(prefers-reduced-motion: reduce)");
const ease = "cubic-bezier(0.22, 1, 0.3, 1)";
const folded = { height: 0, marginBottom: 0, paddingBlock: 0, opacity: 0 };
const coming = { duration: 380, easing: ease };
const going = { duration: 420, fill: "forwards" };
/** The part of it in which a row fades. In the rest the others close the gap. */
const faded = 0.4;
const arrived = [];
const arriving = new Set();
const leaving = new Set();

function matchRows(list, next) {
  const rows = new Map();
  for (const row of list.children) if (!leaving.has(row)) rows.set(row.dataset.key, row);
  const wanted = new Set([...next.children].map((row) => row.dataset.key));
  [...rows.values()].filter((row) => !wanted.has(row.dataset.key)).forEach(leave);

  const after = (row) => {
    while (leaving.has(row)) row = row.nextElementSibling;
    return row;
  };
  let place = after(list.firstElementChild);
  for (const node of next.children) {
    const row = rows.get(node.dataset.key);
    if (!row) {
      arrived.push(list.insertBefore(node.cloneNode(true), place));
      continue;
    }
    match(row, node);
    if (row === place) place = after(row.nextElementSibling);
    else list.insertBefore(row, place);
  }
}

/** Measures as if all rows were done moving, so the card heads straight for its final size. */
function settled(measure) {
  const times = [...arriving].map((motion) => [motion, motion.currentTime]);
  for (const [motion] of times) motion.currentTime = coming.duration;
  for (const row of leaving) row.style.display = "none";
  const result = measure();
  for (const row of leaving) row.style.display = "";
  for (const [motion, time] of times) motion.currentTime = time;
  return result;
}

function enter(row) {
  if (still.matches) return;
  const height = `${row.offsetHeight}px`;
  const motion = row.animate([{ ...folded, transform: "translateY(-10px)" }, { height }], coming);
  arriving.add(motion);
  const done = () => arriving.delete(motion);
  motion.finished.then(done, done);
}

function leave(row, index) {
  const gone = () => {
    leaving.delete(row);
    row.remove();
  };
  if (still.matches) return gone();
  leaving.add(row);
  row.inert = true;
  const height = `${row.offsetHeight}px`;
  // Many go one after another.
  row.animate(
    [
      { height, easing: "ease-out" },
      { height, opacity: 0, transform: "translateX(28px)", offset: faded, easing: ease },
      { ...folded, transform: "translateX(28px)" },
    ],
    { ...going, delay: Math.min(index, 8) * 35 },
  ).finished.then(gone, gone);
}

// ---- Tooltips ----

const tip = document.body.appendChild(document.createElement("div"));
tip.id = "tip";
let over = null;
let soon;

function hint(element) {
  if (element === over) return;
  over = element;
  clearTimeout(soon);
  // The first one waits. Beside one that is showing, the next does not.
  if (element) soon = setTimeout(explain, tip.className ? 0 : 500);
  else soon = setTimeout(hush, 80);
}

function hush() {
  clearTimeout(soon);
  tip.className = "";
  // A picture takes its memory along once it has faded.
  soon = setTimeout(() => tip.querySelector("img")?.remove(), 200);
}

function explain() {
  tip.textContent = over.dataset.tip;
  const shot = over.querySelector(".shot") && shots.get(over.dataset.arg);
  if (shot) tip.prepend(enlarge(shot));
  const { left, top, bottom, width } = over.getBoundingClientRect();
  const [wide, high] = [tip.offsetWidth, tip.offsetHeight];
  const x = Math.max(4, Math.min(left + (width - wide) / 2, innerWidth - wide - 4));
  const y = bottom + 7 + high < innerHeight ? bottom + 7 : top - 7 - high;
  tip.style.translate = `${x}px ${y}px`;
  // In place before it shows, so only one that is showing glides.
  tip.offsetWidth;
  tip.className = "on";
}

addEventListener("pointermove", ({ target }) => hint(target.closest("[data-tip]")));
addEventListener("pointerout", ({ relatedTarget }) => relatedTarget || hint(null));
addEventListener("pointerdown", hush);
addEventListener("wheel", hush);

// ---- Typing ----

// The notch never has the keyboard, except while something is typed into it.
let typing = null;

async function type(field) {
  typing = field;
  tell({ ui: { act: "typing", value: 1 } });
  await seelen.invoke("plugin:window|set_focusable", { label, value: true });
  await seelen.invoke("request_focus");
  field.focus();
  // Without the keyboard nobody would ever notice that the user is done.
  setTimeout(() => typing === field && !document.hasFocus() && giveBack(), 500);
}

async function giveBack() {
  typing = null;
  tell({ ui: { act: "typing", value: 0 } });
  // If the user went to another window, that one has it already.
  const mine = document.hasFocus();
  await seelen.invoke("plugin:window|set_focusable", { label, value: false });
  if (!mine) return;
  // Windows lets nobody pass it on, but whoever had it before gets it when this window hides.
  await can.show(false);
  await can.show(true);
}

function send(field) {
  const { send: act = "reply", arg } = field.dataset;
  tell({ ui: { act, arg, text: field.value } });
  // A reply stays until it got there. A note is written down at once, and the next can follow.
  if (act === "reply") return;
  field.value = "";
  field.focus();
}

addEventListener("pointerdown", ({ target }) => {
  if (target.type === "text" && target !== typing) type(target);
});
// The button beside the field belongs to it.
addEventListener("focusout", ({ relatedTarget }) => {
  if (typing && !typing.parentElement.contains(relatedTarget)) giveBack();
});
/** Takes the keys of a shortcut. The browser has the same numbers for them as Windows. */
function catchKeys(event) {
  event.preventDefault();
  const { keyCode, altKey, ctrlKey, shiftKey, metaKey } = event;
  const mods = altKey + 2 * ctrlKey + 4 * shiftKey + 8 * metaKey;
  if (keyCode === 27 && !mods) return typing.blur();
  const clear = keyCode === 8 && !mods;
  // Ctrl, Alt, Shift or Windows alone: the other key is still to come.
  if ([16, 17, 18, 91, 92].includes(keyCode)) return;
  tell({ ui: { act: "bind", arg: typing.dataset.catch, value: clear ? 0 : keyCode, text: `${mods}` } });
  if (clear || mods & 11 || (keyCode > 111 && keyCode < 136)) typing.blur();
}

addEventListener("keydown", (event) => {
  const { key, target, isComposing } = event;
  if (!typing) return;
  if (typing.dataset.catch) return catchKeys(event);
  if (key === "Enter" && target === typing && !isComposing) send(target);
  if (key === "Escape") target.blur();
});

// ---- What the user does ----

const act = ({ dataset }, name = dataset.act, value = 0) =>
  tell({ ui: { act: name, arg: dataset.arg ?? "", value } });
const pressed = ({ target }) => target.closest("[data-act]");
const isTray = (element) => element?.dataset.act === "tray";

addEventListener("click", (event) => {
  const element = pressed(event);
  // The second click of a double click is not another click.
  if (!element || element.type === "range" || (isTray(element) && event.detail > 1)) return;
  if (element.dataset.act === "send") send(element.previousElementSibling);
  else act(element);
});
addEventListener("dblclick", (event) => isTray(pressed(event)) && act(pressed(event), "tray-open"));
addEventListener("contextmenu", (event) => isTray(pressed(event)) && act(pressed(event), "tray-menu"));

// Over the top row the wheel goes through the tabs.
addEventListener("wheel", ({ target, wheelDelta }) => {
  if (target.closest("header")) tell({ ui: { act: "wheel", value: -wheelDelta } });
});
addEventListener("pointerdown", ({ target }) => {
  if (target.type === "range") act((held = target), "drag", 1);
});
for (const end of ["pointerup", "pointercancel"]) {
  addEventListener(end, () => {
    if (!held) return;
    report();
    act(held, "drag", 0);
    held = null;
  });
}
// Twenty changes a second are smooth enough, and the last one always arrives.
let sent = 0;
let waiting;
let moved = null;
function report() {
  clearTimeout(waiting);
  if (!moved) return;
  sent = performance.now();
  act(moved, moved.dataset.act, Number(moved.value));
  moved = null;
}
addEventListener("input", ({ target }) => {
  if (target.type !== "range") return;
  moved = target;
  clearTimeout(waiting);
  waiting = setTimeout(report, Math.max(0, sent + 50 - performance.now()));
});
seelen.invoke("plugin:event|listen", {
  event: "tauri://move",
  target: { kind: "Window", label },
  handler: seelen.transformCallback(({ payload }) => tell({ moved: [payload.x, payload.y] })),
});
// The notch on another monitor saved something. Seelen puts the widget's id before each key.
addEventListener("storage", ({ key, newValue }) => {
  if (key?.startsWith(`${id}:`) && newValue !== null) {
    tell({ saved: { key: key.slice(id.length + 1), value: newValue } });
  }
});

// ---- Start ----

const code = Uint8Array.from(atob("__WASM__"), (c) => c.charCodeAt(0));
const page = {
  run(at, length) {
    const todo = JSON.parse(decoder.decode(new Uint8Array(rust.memory.buffer, at, length)));
    // Rust is still busy with the message that caused this.
    queueMicrotask(() => work(todo));
  },
};
rust = (await WebAssembly.instantiate(code, { page })).instance.exports;
connect();
follow();
const saved = {};
for (const key of ["timer", "seen", "showText", "keepCopies", "reminders", "shortcuts"]) {
  const value = localStorage.getItem(key);
  if (value !== null) saved[key] = value;
}
tell({ start: { monitor: new URLSearchParams(query).get("monitorId") ?? "", saved } });
