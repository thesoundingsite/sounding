// Reusable pieces for the Sounding explainer animations: an SVG stage,
// boxes (browsers and servers), wires, packets that travel along wires,
// rows of bits, and a player that walks a scene's steps.
//
// Nothing here knows about the paid or the free service. A scene (scenes.js)
// arranges these pieces; the same pieces draw a relay, a DERP server or a
// STUN server, and a packet travels any wire it is given.

const NS = "http://www.w3.org/2000/svg";

/** Creates an SVG element with attributes, appended to `parent` if given. */
export function el(tag, attrs = {}, parent) {
  const node = document.createElementNS(NS, tag);
  for (const [k, v] of Object.entries(attrs)) node.setAttribute(k, v);
  if (parent) parent.appendChild(node);
  return node;
}

const easeInOut = (t) => (t < 0.5 ? 2 * t * t : 1 - (-2 * t + 2) ** 2 / 2);
export const linear = (t) => t;

/** Thrown into a scene's awaits when its timeline is cancelled. */
export const CANCELLED = Symbol("cancelled");

/**
 * Time for one run of a scene. Tweens advance only while `playing`, scaled
 * by `speed`. In `instant` mode every tween jumps to its end at once, which
 * is how the player fast-forwards to a step and how reduced motion works.
 * Once cancelled, every pending and future tween rejects with CANCELLED.
 */
export class Timeline {
  constructor({ speed = 1, playing = true, instant = false } = {}) {
    this.speed = speed;
    this.playing = playing;
    this.instant = instant;
    this.dead = false;
    this.active = new Set();
    this.last = performance.now();
    this.frame = requestAnimationFrame((now) => this.tick(now));
  }

  tick(now) {
    if (this.dead) return;
    const dt = this.playing ? (now - this.last) * this.speed : 0;
    this.last = now;
    for (const tw of [...this.active]) {
      tw.elapsed += dt;
      const p = Math.min(1, tw.elapsed / tw.ms);
      tw.fn(tw.ease(p));
      if (p >= 1) {
        this.active.delete(tw);
        tw.resolve();
      }
    }
    this.frame = requestAnimationFrame((t) => this.tick(t));
  }

  /** Calls fn(progress 0..1) over `ms` of scene time. */
  tween(ms, fn, ease = easeInOut) {
    if (this.dead) return Promise.reject(CANCELLED);
    if (this.instant || ms <= 0) {
      fn(1);
      return Promise.resolve();
    }
    return new Promise((resolve, reject) => {
      this.active.add({ ms, fn, ease, elapsed: 0, resolve, reject });
    });
  }

  wait(ms) {
    return this.tween(ms, () => {});
  }

  /** Runs async fns with staggered starts, resolving when all finish. */
  stagger(gapMs, fns) {
    return Promise.all(fns.map((f, i) => this.wait(i * gapMs).then(f)));
  }

  cancel() {
    this.dead = true;
    cancelAnimationFrame(this.frame);
    for (const tw of this.active) tw.reject(CANCELLED);
    this.active.clear();
  }
}

/** An SVG drawing surface with layers, so packets always draw over boxes. */
export class Stage {
  // viewBox is [w, h] or [x, y, w, h].
  constructor(container, viewBox) {
    container.replaceChildren();
    const [x, y, w, h] = viewBox.length === 2 ? [0, 0, ...viewBox] : viewBox;
    this.view = [x, y, w, h];
    this.svg = el("svg", {
      viewBox: `${x} ${y} ${w} ${h}`,
      class: "stage",
      role: "img",
    }, container);
    this.layer = {
      tunnels: el("g", { class: "l-tunnels" }, this.svg),
      wires: el("g", { class: "l-wires" }, this.svg),
      nodes: el("g", { class: "l-nodes" }, this.svg),
      packets: el("g", { class: "l-packets" }, this.svg),
      notes: el("g", { class: "l-notes" }, this.svg),
    };
  }

  /** Moves the viewBox to [x, y, w, h] over `ms`, e.g. to close up empty space. */
  zoomTo(tl, to, ms = 700) {
    const from = this.view;
    return tl.tween(ms, (p) => {
      this.view = from.map((v, i) => v + (to[i] - v) * p);
      this.svg.setAttribute("viewBox", this.view.map((v) => v.toFixed(1)).join(" "));
    });
  }
}

/** Fades an element (or several) in over `ms`. */
export function fadeIn(tl, nodes, ms = 300) {
  const list = Array.isArray(nodes) ? nodes : [nodes];
  for (const n of list) n.style.opacity = 0;
  return tl.tween(ms, (p) => list.forEach((n) => (n.style.opacity = p)));
}

/**
 * A box on the stage: `kind` "browser" draws a window with a title bar,
 * "server" a plain labelled box, "group" a labelled outline around other
 * boxes. Text rows sit at fixed slots so scenes can
 * say "row 3" and get a stable layout.
 */
export class Box {
  constructor(stage, { x, y, w, h, title, sub, kind = "browser", rowH = 22, row0, stack = 0 }) {
    Object.assign(this, { stage, x, y, w, h, kind, rowH });
    this.g = el("g", { class: `box ${kind}` }, stage.layer.nodes);
    // `stack` draws that many cards peeking out behind: several of a thing.
    for (let k = stack; k > 0; k--) {
      el("rect", { x: x + 6 * k, y: y - 5 * k, width: w, height: h, rx: 10, class: "frame stacked" }, this.g);
    }
    this.frame = el("rect", { x, y, width: w, height: h, rx: 10, class: "frame" }, this.g);
    if (kind === "group") {
      // A labelled outline around other boxes: one name for several parts.
      this.titleText = this.text(x + 12, y + 18, title, "title");
    } else if (kind === "browser") {
      el("path", {
        d: `M${x} ${y + 26}H${x + w}`,
        class: "bar-line",
      }, this.g);
      for (let i = 0; i < 3; i++) {
        el("circle", { cx: x + 14 + i * 11, cy: y + 13, r: 3.2, class: "dot" }, this.g);
      }
      this.text(x + 54, y + 17.5, title, "title");
      this.row0 = y + 50;
    } else {
      this.text(x + w / 2, y + 22, title, "title", "middle");
      if (sub) this.text(x + w / 2, y + 38, sub, "sub", "middle");
      this.row0 = y + (sub ? 62 : 48);
    }
    if (row0 !== undefined) this.row0 = row0;
    this.rows = [];
  }

  text(x, y, str, cls, anchor = "start") {
    const t = el("text", { x, y, class: cls, "text-anchor": anchor }, this.g);
    t.textContent = str;
    return t;
  }

  /** The baseline y of row i. */
  slotY(i) {
    return this.row0 + i * this.rowH;
  }

  /** Sets row i to `str` with a style class; returns the text element. */
  row(i, str, cls = "") {
    let t = this.rows[i];
    if (!t) {
      t = this.text(this.x + 14, this.slotY(i), "", "");
      this.rows[i] = t;
    }
    t.textContent = str;
    t.setAttribute("class", `row ${cls}`);
    return t;
  }

  /** Sets row i and fades it in. */
  show(tl, i, str, cls = "", ms = 300) {
    return fadeIn(tl, this.row(i, str, cls), ms);
  }

  /** A point on the box edge: side is "left", "right", "top" or "bottom". */
  pt(side, along = 0.5) {
    const { x, y, w, h } = this;
    switch (side) {
      case "left": return { x, y: y + h * along };
      case "right": return { x: x + w, y: y + h * along };
      case "top": return { x: x + w * along, y };
      default: return { x: x + w * along, y: y + h };
    }
  }

  /** Shows a short tag at the right of a browser's title bar ("app loaded"). */
  tag(tl, str, ms = 300) {
    if (!this.tagText) this.tagText = this.text(this.x + this.w - 12, this.y + 17.5, "", "tag", "end");
    this.tagText.textContent = str;
    return fadeIn(tl, this.tagText, ms);
  }

  /** Moves the box's top edge to `y` and its height to `h` (a group closing up). */
  reshape(tl, { y, h }, ms = 600) {
    const y0 = this.y, h0 = this.h;
    return tl.tween(ms, (p) => {
      this.y = y0 + (y - y0) * p;
      this.h = h0 + (h - h0) * p;
      this.frame.setAttribute("y", this.y);
      this.frame.setAttribute("height", this.h);
      if (this.titleText) this.titleText.setAttribute("y", this.y + 18);
    });
  }

  /** Fades the whole box out of the picture. */
  async fadeOut(tl, ms = 500) {
    await tl.tween(ms, (p) => (this.g.style.opacity = 1 - p));
    this.g.style.display = "none";
  }

  /** Fades every text row out and forgets them, so row(i) starts afresh. */
  async clear(tl, ms = 300) {
    const rows = this.rows.filter(Boolean);
    this.rows = [];
    await tl.tween(ms, (p) => rows.forEach((r) => (r.style.opacity = 1 - p)));
    rows.forEach((r) => r.remove());
  }

  /** Briefly outlines the box in the accent colour. */
  async pulse(tl, ms = 600) {
    this.g.classList.add("pulse");
    await tl.wait(ms);
    this.g.classList.remove("pulse");
  }
}

/**
 * A connection between two places. `d` is any SVG path; a packet travels it
 * from start to end, or end to start with `reverse`. Solid wires draw on;
 * dashed ones (class "dashed") fade in.
 */
export class Wire {
  constructor(stage, d, { cls = "wire", label, labelAt = 0.5, labelDy = -8, layer = "wires" } = {}) {
    this.path = el("path", { d, class: cls }, stage.layer[layer]);
    this.len = this.path.getTotalLength();
    this.path.style.opacity = 0;
    this.label = null;
    if (label) {
      const p = this.path.getPointAtLength(this.len * labelAt);
      this.label = el("text", {
        x: p.x, y: p.y + labelDy, class: "wire-label", "text-anchor": "middle",
      }, stage.layer.wires);
      this.label.textContent = label;
      this.label.style.opacity = 0;
    }
  }

  async draw(tl, ms = 600) {
    const { path, len } = this;
    const dashed = path.classList.contains("dashed") || path.classList.contains("tunnel");
    path.style.opacity = 1;
    if (dashed) {
      await fadeIn(tl, path, ms);
    } else {
      path.style.strokeDasharray = len;
      await tl.tween(ms, (p) => (path.style.strokeDashoffset = len * (1 - p)));
      path.style.strokeDasharray = "";
      path.style.strokeDashoffset = "";
    }
    if (this.label) await fadeIn(tl, this.label, 250);
  }

  async fade(tl, ms = 400) {
    const nodes = [this.path, this.label].filter(Boolean);
    await tl.tween(ms, (p) => nodes.forEach((n) => (n.style.opacity = 1 - p)));
  }

  at(t) {
    return this.path.getPointAtLength(this.len * t);
  }
}

/**
 * A small padlock whose body's top-left corner is at (x, y), 9 by 6.5 units
 * before `scale`. `cls` lets the page colour it per use.
 */
export function lockIcon(parent, x, y, scale = 1, cls = "") {
  const g = el("g", { class: `lock ${cls}`, transform: `translate(${x} ${y}) scale(${scale})` }, parent);
  el("path", { d: "M1.5 0v-2a3 3 0 0 1 6 0v2", class: "lock-shackle" }, g);
  el("rect", { x: 0, y: 0, width: 9, height: 6.5, rx: 1.2, class: "lock-body" }, g);
  return g;
}

/**
 * Sends a packet along a wire. `kind` picks its look:
 *  - "clear": an ordinary HTTPS request the server reads;
 *  - "opaque": public values the server sees but cannot use (the handshake);
 *  - "sealed": end-to-end ciphertext, drawn with a lock;
 *  - "note": a control message to the server, carrying nothing secret.
 * Resolves when it arrives. `onArrive` runs at arrival, before removal.
 */
export async function send(stage, tl, wire, {
  label = "", kind = "sealed", reverse = false, ms = 900, keep = false, onArrive,
} = {}) {
  const g = el("g", { class: `pkt ${kind}` }, stage.layer.packets);
  const rect = el("rect", { rx: 8, height: 17, y: -8.5 }, g);
  const t = el("text", { class: "pkt-label", "text-anchor": "middle", y: 4 }, g);
  t.textContent = label;
  const lock = kind === "sealed";
  const tw = label ? t.getComputedTextLength() : 0;
  const w = Math.max(18, tw + (lock ? 28 : 16));
  rect.setAttribute("width", w);
  rect.setAttribute("x", -w / 2);
  if (lock) {
    t.setAttribute("x", 6);
    lockIcon(g, -w / 2 + 8, -1.5);
  }
  const place = (p) => {
    const q = reverse ? 1 - p : p;
    const pt = wire.at(q);
    g.setAttribute("transform", `translate(${pt.x.toFixed(1)},${pt.y.toFixed(1)})`);
  };
  place(0);
  try {
    await tl.tween(ms, place);
  } finally {
    if (!keep) g.remove();
  }
  if (onArrive) onArrive();
  return g;
}

/**
 * A row of `n` small cells for bits: filled = 1, hollow = 0. `masked` cells
 * draw in the accent hatch, so a reader can tell plain bits from masked ones.
 */
export class BitRow {
  constructor(parent, x, y, { n = 32, cell = 6.6, gap = 0.6, label } = {}) {
    this.g = el("g", { class: "bits" }, parent);
    this.cells = [];
    for (let i = 0; i < n; i++) {
      this.cells.push(el("rect", {
        x: x + i * cell, y: y - cell, width: cell - gap, height: cell - gap, rx: 1, class: "bit",
      }, this.g));
    }
    if (label) {
      const t = el("text", { x: x + n * cell + 6, y: y - 0.5, class: "bits-label" }, this.g);
      t.textContent = label;
    }
  }

  set(i, v, cls = "plain") {
    this.cells[i].setAttribute("class", `bit ${cls} b${v ? 1 : 0}`);
  }

  setAll(bits, cls) {
    bits.forEach((v, i) => this.set(i, v, cls));
  }

  /** Reveals bits one by one, lowest first, over `ms`. */
  async fill(tl, bits, cls, ms = 600) {
    let shown = 0;
    await tl.tween(ms, (p) => {
      const upto = Math.round(p * bits.length);
      for (; shown < upto; shown++) this.set(shown, bits[shown], cls);
    }, linear);
  }
}

/** n deterministic pseudo-random bits from a seed (mulberry32). */
export function randomBits(seed, n = 32) {
  let a = seed >>> 0;
  const out = [];
  for (let i = 0; i < n; i++) {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    out.push(((t ^ (t >>> 14)) >>> 0) & 1);
  }
  return out;
}

/** A u32 as bits, lowest first. */
export function bitsOf(value, n = 32) {
  return Array.from({ length: n }, (_, i) => (value >>> i) & 1);
}


/**
 * Walks a scene's steps: play/pause, back, next, restart, speed, and a
 * button per step. The model is one number, `done`: the stage shows the
 * first `done` steps complete. Any jump rebuilds the stage and
 * fast-forwards through those steps; Play animates from step `done` on.
 * With reduced motion nothing autoplays, and Play and Next both land the
 * next step in its end state at once.
 *
 * A scene is { viewBox: [w, h], label, intro, holdMs?, setup(stage) -> ctx,
 *   steps: [{ title, text, run: async (ctx, tl) => {} }] }. `intro` and
 * each `text` are lists of paragraphs: a string, or { aside: string } for
 * a quieter note. They are set as text, never parsed as markup.
 *
 * `labels` names the controls, in the page's language: restart, back,
 * play, pause, replay, next and speed, the three hints restartHint,
 * backHint, playHint and nextHint, and stepOf(step, count).
 */
export class Player {
  constructor(root, scene, { reducedMotion = false, labels } = {}) {
    this.root = root;
    this.scene = scene;
    this.reduced = reducedMotion;
    this.labels = labels;
    this.speed = 1;
    this.tl = null;
    this.running = -1; // the step being animated, or -1
    this.build();
    this.show(0);
  }

  build() {
    const r = this.root;
    r.replaceChildren();
    r.classList.add("player");
    this.stageBox = document.createElement("div");
    this.stageBox.className = "stage-box";
    const controls = document.createElement("div");
    controls.className = "controls";
    const btn = (label, title, onClick) => {
      const b = document.createElement("button");
      b.type = "button";
      b.textContent = label;
      b.title = title;
      b.addEventListener("click", onClick);
      controls.appendChild(b);
      return b;
    };
    const L = this.labels;
    btn(L.restart, L.restartHint, () => this.restart());
    btn(L.back, L.backHint, () => this.back());
    this.playBtn = btn(L.play, L.playHint, () => this.togglePlay());
    btn(L.next, L.nextHint, () => this.next());
    const speed = document.createElement("select");
    speed.title = L.speed;
    speed.setAttribute("aria-label", L.speed);
    for (const [v, l] of [[0.5, "0.5×"], [1, "1×"], [2, "2×"]]) {
      const o = document.createElement("option");
      o.value = v;
      o.textContent = l;
      o.selected = v === 1;
      speed.appendChild(o);
    }
    speed.addEventListener("change", () => {
      this.speed = Number(speed.value);
      if (this.tl) this.tl.speed = this.speed;
    });
    controls.appendChild(speed);
    this.status = document.createElement("span");
    this.status.className = "status";
    controls.appendChild(this.status);

    this.chapters = document.createElement("ol");
    this.chapters.className = "chapters";
    let part = null;
    this.scene.steps.forEach((s, i) => {
      if (s.part && s.part !== part) {
        part = s.part;
        const label = document.createElement("li");
        label.className = "part";
        label.textContent = part;
        this.chapters.appendChild(label);
      }
      const li = document.createElement("li");
      const b = document.createElement("button");
      b.type = "button";
      b.textContent = s.title;
      b.addEventListener("click", () => this.jump(i));
      li.appendChild(b);
      this.chapters.appendChild(li);
    });

    this.caption = document.createElement("div");
    this.caption.className = "caption";
    this.caption.setAttribute("aria-live", "polite");

    r.append(this.stageBox, controls, this.chapters, this.caption);
  }

  get count() {
    return this.scene.steps.length;
  }

  /** Captions step i, or the intro for -1; marks the chapter buttons. */
  renderCaption(i) {
    const paragraphs = (list) => list.map((item) => {
      const p = document.createElement("p");
      if (typeof item === "string") {
        p.textContent = item;
      } else {
        p.textContent = item.aside;
        p.className = "aside";
      }
      return p;
    });
    if (i < 0) {
      this.caption.replaceChildren(...paragraphs(this.scene.intro));
    } else {
      const s = this.scene.steps[i];
      const text = typeof s.text === "function" ? s.text(this.ctx) : s.text;
      const h3 = document.createElement("h3");
      h3.textContent = `${i + 1}. ${s.title}`;
      this.caption.replaceChildren(h3, ...paragraphs(text));
    }
    [...this.chapters.querySelectorAll("button")].forEach((b, k) => {
      b.setAttribute("aria-current", k === i ? "step" : "false");
      b.classList.toggle("done", k < i || (k === i && this.running !== i));
    });
    this.status.textContent = i < 0 ? "" : this.labels.stepOf(i + 1, this.count);
  }

  stop() {
    if (this.tl) this.tl.cancel();
    this.tl = null;
    this.running = -1;
  }

  /** Rebuilds the stage with the first n steps complete. */
  async show(n) {
    this.stop();
    const token = (this.token = Symbol());
    const stage = new Stage(this.stageBox, this.scene.viewBox);
    stage.svg.setAttribute("aria-label", this.scene.label);
    this.ctx = this.scene.setup(stage);
    const ff = new Timeline({ instant: true });
    try {
      for (let k = 0; k < n; k++) await this.scene.steps[k].run(this.ctx, ff);
    } finally {
      ff.cancel();
    }
    if (token !== this.token) return false;
    this.done = n;
    this.renderCaption(n - 1);
    this.playBtn.textContent = n === this.count ? this.labels.replay : this.labels.play;
    return true;
  }

  /** Animates from step `done` to the end, unless reduced motion. */
  async play() {
    if (this.reduced) return this.next();
    const token = this.token;
    const tl = (this.tl = new Timeline({ speed: this.speed }));
    this.playBtn.textContent = this.labels.pause;
    try {
      for (let i = this.done; i < this.count; i++) {
        this.running = i;
        this.renderCaption(i);
        await this.scene.steps[i].run(this.ctx, tl);
        this.running = -1;
        this.done = i + 1;
        this.renderCaption(i);
        if (i < this.count - 1) await tl.wait(this.scene.holdMs ?? 2400);
      }
    } catch (e) {
      if (e !== CANCELLED) throw e;
      return;
    }
    if (token !== this.token) return;
    this.tl = null;
    this.playBtn.textContent = this.labels.replay;
  }

  togglePlay() {
    if (this.tl) {
      this.tl.playing = !this.tl.playing;
      this.playBtn.textContent = this.tl.playing ? this.labels.pause : this.labels.play;
    } else if (this.done === this.count) {
      this.restart();
    } else {
      this.play();
    }
  }

  async restart() {
    if (await this.show(0)) this.play();
  }

  /** Lands the next step (or the one playing) in its end state, paused. */
  next() {
    const target = this.running >= 0 ? this.running + 1 : this.done + 1;
    return this.show(Math.min(this.count, target));
  }

  back() {
    const from = this.running >= 0 ? this.running : this.done;
    return this.show(Math.max(0, from - 1));
  }

  /** Shows the steps before i complete, then plays step i onward. */
  async jump(i) {
    if (!(await this.show(i))) return;
    if (this.reduced) this.show(i + 1);
    else this.play();
  }
}

/**
 * Joins two scenes into one walk: `first`'s steps, a `bridge` step, then
 * `second`'s steps. The bridge's run(firstCtx, tl) tidies the stage and
 * returns the context `second`'s steps run on (typically from second's
 * build(stage, firstCtx), which reuses what is already drawn). Each part's
 * steps are labelled `parts[0]` and `parts[1]` in the step list.
 */
export function chain({ label, intro, first, second, bridge, parts = [] }) {
  const wrap = (s, key, part) => ({
    ...s,
    part,
    text: typeof s.text === "function" ? (ctx) => s.text(ctx[key]) : s.text,
    run: (ctx, tl) => s.run(ctx[key], tl),
  });
  return {
    label,
    intro,
    viewBox: first.viewBox,
    holdMs: first.holdMs,
    setup: (stage) => ({ a: first.setup(stage), b: null }),
    steps: [
      ...first.steps.map((s) => wrap(s, "a", parts[0])),
      {
        title: bridge.title,
        text: bridge.text,
        part: parts[1],
        run: async (ctx, tl) => {
          ctx.b = await bridge.run(ctx.a, tl);
        },
      },
      ...second.steps.map((s) => wrap(s, "b", parts[1])),
    ],
  };
}
