// The detailed walks: how two browsers connect for a hosted Sounding or a
// free one, and how they run the comparison once connected. The comparison
// scene takes a carrier, "relay" (hosted) or "direct" (the free tier's data
// channel), so the same steps draw either way.
//
// Every word comes from the copy catalog (t, from copy.js). What stays here
// is made-up data: the Sounding id, the words, the two numbers, every mask,
// and how the frame totals (docs/protocol.md §4's measurements) are spread
// over the steps. What is real: the order of events, who talks to whom, and
// what each party and server can see.

import { Box, Wire, BitRow, send, fadeIn, el, bitsOf, randomBits, chain } from "./components.js";
import { t } from "./copy.js";

const VIEW = [960, 560];
const ID = "7f3k";
const CHECK_WORDS = "harbor maple comet violet";
const FINGERPRINT = "pebble falcon tulip ember";
const CEILING = 72000;
const FLOOR = 65000;
const fmtNumber = (n) => n.toLocaleString("en-US");

// One layout shared by both scenes, so the browsers sit in the same place.
const L = {
  init: { x: 20, y: 170, w: 270, h: 300 },
  resp: { x: 670, y: 170, w: 270, h: 300 },
  relay: { x: 385, y: 230, w: 190, h: 185 },
  acct: { x: 385, y: 30, w: 190, h: 104 },
  // thesounding.site: one site to a browser, the account side and the relay inside.
  site: { x: 370, y: 4, w: 220, h: 426 },
  lane: 310, // the y of the browser-to-browser line
};
const ACROSS = `M${L.init.x + L.init.w} ${L.lane}H${L.resp.x}`;

// The second person is the Respondent on hosted and the joiner on free.
function browsers(stage, hosted = true) {
  return {
    I: new Box(stage, { ...L.init, title: t("how-detailed-box-initiator") }),
    R: new Box(stage, { ...L.resp, title: hosted ? t("how-detailed-box-respondent") : t("how-detailed-box-joiner") }),
  };
}

function relayBox(stage) {
  const box = new Box(stage, {
    ...L.relay, kind: "server", title: t("how-detailed-box-soundings"), sub: t("how-detailed-box-soundings-sub"), row0: L.lane + 28,
  });
  // The lane runs through the relay: every frame between the browsers passes it.
  el("path", { d: `M${L.relay.x} ${L.lane}H${L.relay.x + L.relay.w}`, class: "wire through" }, box.g);
  return box;
}

/** Both packets at once, one each way along `wire`. */
function crossing(stage, tl, wire, opts) {
  return Promise.all([
    send(stage, tl, wire, opts),
    send(stage, tl, wire, { ...opts, reverse: true }),
  ]);
}

// ---------------------------------------------------------------------------
// Scene 1: connecting, hosted

export const hostedConnect = {
  viewBox: VIEW,
  setup(stage) {
    const { I, R } = browsers(stage);
    const site = new Box(stage, { ...L.site, kind: "group", title: t("how-detailed-box-site") });
    const relay = relayBox(stage);
    const acct = new Box(stage, { ...L.acct, kind: "server", title: t("how-detailed-box-accounts"), sub: t("how-detailed-box-accounts-sub") });
    const ix = L.init.x + L.init.w / 2;
    const rx = L.resp.x + L.resp.w / 2;
    const ctx = {
      stage, I, R, site, relay, acct,
      iRelay: new Wire(stage, `M${L.init.x + L.init.w} ${L.lane}H${L.relay.x}`, { label: t("how-detailed-wire-https"), labelAt: 0.5 }),
      rRelay: new Wire(stage, `M${L.resp.x} ${L.lane}H${L.relay.x + L.relay.w}`, { label: t("how-detailed-wire-https"), labelAt: 0.5 }),
      across: new Wire(stage, ACROSS, { cls: "ghost" }),
      iAcct: new Wire(stage, `M${ix} ${L.init.y}C${ix} ${L.acct.y + 56} ${L.acct.x - 80} ${L.acct.y + 56} ${L.acct.x} ${L.acct.y + 56}`),
      acctRelay: new Wire(stage, `M${L.acct.x + L.acct.w / 2} ${L.acct.y + L.acct.h}V${L.relay.y}`),
      oob: new Wire(stage, `M${ix} ${L.init.y + L.init.h}C${ix} 548 ${rx} 548 ${rx} ${L.resp.y + L.resp.h}`, {
        cls: "wire dashed", label: t("how-detailed-wire-own-channel"), labelAt: 0.5, labelDy: 18,
      }),
      tunnel: new Wire(stage, ACROSS, { cls: "tunnel", layer: "tunnels" }),
    };
    I.row(0, t("how-detailed-role-ceiling"));
    R.row(0, t("how-detailed-no-link"), "muted");
    return ctx;
  },
  steps: [
    {
      title: t("how-detailed-make-title"),
      text: [t("how-detailed-make-text-download"), t("how-detailed-make-text-create")],
      async run({ stage, I, relay, iRelay }, tl) {
        await iRelay.draw(tl, 500);
        await send(stage, tl, iRelay, { label: t("how-detailed-pkt-get-root"), kind: "clear", ms: 700 });
        await send(stage, tl, iRelay, { label: t("how-detailed-pkt-page"), kind: "clear", reverse: true, ms: 800 });
        await I.tag(tl, t("how-page-app-loaded"));
        await send(stage, tl, iRelay, { label: t("how-detailed-pkt-create"), kind: "clear" });
        await relay.show(tl, 0, t("how-detailed-relay-draft", { id: ID }));
        await send(stage, tl, iRelay, { label: t("how-detailed-pkt-link"), kind: "clear", reverse: true });
        await I.show(tl, 1, t("how-detailed-link", { id: ID }));
        await I.show(tl, 2, t("how-detailed-check-words", { words: CHECK_WORDS }), "secret");
      },
    },
    {
      title: t("how-detailed-pay-title"),
      text: [
        t("how-detailed-pay-text-one-site"),
        t("how-detailed-pay-text-settle", { id: ID }),
        t("how-detailed-pay-text-respondent"),
      ],
      async run({ stage, relay, acct, iAcct, acctRelay }, tl) {
        await iAcct.draw(tl, 500);
        await send(stage, tl, iAcct, { label: t("how-detailed-pkt-spend"), kind: "clear" });
        await acct.show(tl, 0, t("how-detailed-ledger"));
        await acctRelay.draw(tl, 300);
        await send(stage, tl, acctRelay, { label: t("how-detailed-pkt-settle", { id: ID }), kind: "note", ms: 600 });
        await relay.show(tl, 0, t("how-detailed-relay-paid", { id: ID }));
      },
    },
    {
      title: t("how-detailed-send-title"),
      text: [t("how-detailed-send-text-fragment"), t("how-detailed-send-text-open", { id: ID })],
      async run({ stage, R, oob, rRelay }, tl) {
        await oob.draw(tl, 500);
        await send(stage, tl, oob, { label: t("how-detailed-pkt-invite", { id: ID }), kind: "clear", ms: 1600 });
        await R.show(tl, 0, t("how-detailed-opened", { id: ID }));
        await rRelay.draw(tl, 500);
        await send(stage, tl, rRelay, { label: t("how-detailed-pkt-get-join", { id: ID }), kind: "clear", ms: 700 });
        await send(stage, tl, rRelay, { label: t("how-detailed-pkt-page"), kind: "clear", reverse: true, ms: 800 });
        await R.tag(tl, t("how-page-app-loaded"));
        await R.show(tl, 1, t("how-detailed-fragment"), "secret");
        await R.show(tl, 2, t("how-detailed-role-floor"));
      },
    },
    {
      title: t("how-detailed-join-title"),
      text: [t("how-detailed-join-text")],
      async run({ stage, I, R, relay, iRelay, rRelay }, tl) {
        iRelay.label.textContent = rRelay.label.textContent = t("how-detailed-wire-websocket");
        await send(stage, tl, iRelay, { label: t("how-detailed-pkt-join-creator"), kind: "note" });
        await relay.show(tl, 1, t("how-detailed-initiator-here"));
        await I.show(tl, 3, t("how-detailed-waiting"), "muted");
        await send(stage, tl, rRelay, { label: t("how-detailed-pkt-join-secret"), kind: "note" });
        await relay.show(tl, 2, t("how-detailed-respondent-here"));
        I.row(3, t("how-detailed-both-here"), "muted");
        await R.show(tl, 3, t("how-detailed-both-here"), "muted");
      },
    },
    {
      title: t("how-detailed-words-title"),
      text: [t("how-detailed-words-text-handshake"), t("how-detailed-words-text-guess")],
      async run({ stage, I, R, relay, across }, tl) {
        I.row(4, t("how-detailed-checking"), "muted");
        await R.show(tl, 4, t("how-detailed-checking"), "muted");
        await crossing(stage, tl, across, { label: t("how-detailed-pkt-spake"), kind: "opaque", ms: 1300 });
        await crossing(stage, tl, across, { label: t("how-detailed-pkt-key-check"), kind: "opaque", ms: 1300 });
        await relay.show(tl, 3, t("how-detailed-sees-opaque"), "muted");
        I.row(4, t("how-detailed-confirmed"), "ok");
        R.row(4, t("how-detailed-confirmed"), "ok");
        await Promise.all([I.pulse(tl), R.pulse(tl)]);
      },
    },
    {
      title: t("how-detailed-seal-title"),
      text: [t("how-detailed-seal-text-check"), t("how-detailed-seal-text-relay")],
      async run({ stage, I, R, relay, across, tunnel }, tl) {
        await tunnel.draw(tl, 500);
        await crossing(stage, tl, across, { label: t("how-detailed-pkt-circuit-check"), kind: "sealed", ms: 1300 });
        relay.row(3, t("how-detailed-sees-ciphertext"), "muted");
        I.row(5, t("how-detailed-sealed"), "ok");
        await R.show(tl, 5, t("how-detailed-sealed"), "ok");
      },
    },
  ],
};

// ---------------------------------------------------------------------------
// Scene 2: the comparison, over either carrier

/** The comparison scene. `carrier` is "relay" (hosted) or "direct" (free). */
export function comparison(carrier = "relay") {
  const viaRelay = carrier === "relay";
  const ceilBits = bitsOf(CEILING);
  const floorBits = bitsOf(FLOOR);
  const xor = (a, b) => a.map((v, i) => v ^ b[i]);
  const ceilMasked = xor(ceilBits, randomBits(11));
  const floorMasked = xor(floorBits, randomBits(29));
  const carryMasked = randomBits(47);
  // The made-up numbers make a deal possible (ceiling >= floor).
  const answer = t("how-page-answer-yes");

  return {
    viewBox: [0, 150, 960, 330],
    setup(stage) {
      return this.build(stage);
    },
    /**
     * The scene's starting picture. `prev` is a connect scene's context to
     * reuse (its browsers, relay, wires and tunnel), with the rows cleared;
     * without it, everything is drawn fresh.
     */
    build(stage, prev = {}) {
      const fresh = !prev.I;
      const { I, R } = fresh ? browsers(stage, viaRelay) : prev;
      const ctx = { stage, I, R, frames: 6, bytes: 2000 };
      const shown = (w) => {
        w.path.style.opacity = 1;
        if (w.label) w.label.style.opacity = 1;
        return w;
      };
      if (viaRelay) {
        ctx.relay = prev.relay ?? relayBox(stage);
        ctx.relay.row(0, t("how-detailed-relay-running", { id: ID }));
        ctx.iRelay = shown(prev.iRelay ?? new Wire(stage, `M${L.init.x + L.init.w} ${L.lane}H${L.relay.x}`));
        ctx.rRelay = shown(prev.rRelay ?? new Wire(stage, `M${L.resp.x} ${L.lane}H${L.relay.x + L.relay.w}`));
        ctx.across = prev.across ?? new Wire(stage, ACROSS, { cls: "ghost" });
      } else {
        ctx.across = shown(prev.across ?? new Wire(stage, ACROSS, { label: t("how-detailed-wire-direct"), labelDy: -14 }));
      }
      shown(prev.tunnel ?? new Wire(stage, ACROSS, { cls: "tunnel", layer: "tunnels" }));
      ctx.meter = el("text", { x: 480, y: 445, class: "meter", "text-anchor": "middle" }, stage.layer.notes);
      ctx.count = (frames, bytes) => {
        ctx.frames += frames;
        ctx.bytes += bytes;
        const args = { frames: ctx.frames, kilobytes: Math.round(ctx.bytes / 1000) };
        ctx.meter.textContent = viaRelay ? t("how-detailed-meter-relay", args) : t("how-detailed-meter-direct", args);
      };
      ctx.count(0, 0);
      I.row(0, t("how-detailed-confirmed"), "ok");
      R.row(0, t("how-detailed-confirmed"), "ok");
      ctx.iBits = new BitRow(I.g, I.x + 14, I.slotY(2));
      ctx.rBits = new BitRow(R.g, R.x + 14, R.slotY(2));
      ctx.iSeen = new BitRow(I.g, I.x + 14, I.slotY(5));
      ctx.rSeen = new BitRow(R.g, R.x + 14, R.slotY(5));
      ctx.carry = new BitRow(I.g, I.x + 14, I.slotY(7));
      for (const b of [ctx.iBits, ctx.rBits, ctx.iSeen, ctx.rSeen, ctx.carry]) b.g.style.opacity = 0;
      return ctx;
    },
    steps: [
      {
        title: t("how-detailed-numbers-title"),
        text: [t("how-detailed-numbers-text")],
        async run({ I, R, iBits, rBits }, tl) {
          await Promise.all([
            I.show(tl, 1, t("how-detailed-your-ceiling", { number: fmtNumber(CEILING) }), "secret"),
            R.show(tl, 1, t("how-detailed-your-floor", { number: fmtNumber(FLOOR) }), "secret"),
          ]);
          iBits.g.style.opacity = 1;
          rBits.g.style.opacity = 1;
          await Promise.all([iBits.fill(tl, ceilBits, "plain", 700), rBits.fill(tl, floorBits, "plain", 700)]);
        },
      },
      {
        title: t("how-detailed-random-title"),
        text: [
          t("how-detailed-random-text"),
          viaRelay ? t("how-detailed-random-text-garble-hosted") : t("how-detailed-random-text-garble-free"),
        ],
        async run({ stage, I, R, across, count }, tl) {
          const n = 16;
          await tl.stagger(170, Array.from({ length: n }, (_, k) => () =>
            send(stage, tl, across, { kind: "sealed", reverse: k % 2 === 1, ms: 800, onArrive: () => count(3, 8500) })));
          await send(stage, tl, across, {
            label: t("how-detailed-pkt-tables"), kind: "sealed", reverse: true, ms: 1100, onArrive: () => count(16, 32000),
          });
          await Promise.all([
            I.show(tl, 3, t("how-detailed-masks-ready"), "muted"),
            R.show(tl, 3, t("how-detailed-masks-ready"), "muted"),
          ]);
        },
      },
      {
        title: t("how-detailed-mask-title"),
        text: [
          viaRelay ? t("how-detailed-mask-text-hosted") : t("how-detailed-mask-text-free"),
          { aside: t("how-detailed-mask-simplified") },
        ],
        async run({ stage, I, R, across, iBits, rBits, iSeen, rSeen, count }, tl) {
          await Promise.all([iBits.fill(tl, ceilMasked, "masked", 500), rBits.fill(tl, floorMasked, "masked", 500)]);
          await crossing(stage, tl, across, { label: t("how-detailed-pkt-masked"), kind: "sealed", ms: 1200 });
          count(2, 6000);
          await Promise.all([
            I.show(tl, 4, t("how-detailed-their-bits"), "muted"),
            R.show(tl, 4, t("how-detailed-their-bits"), "muted"),
          ]);
          iSeen.g.style.opacity = 1;
          rSeen.g.style.opacity = 1;
          await Promise.all([iSeen.fill(tl, floorMasked, "masked", 500), rSeen.fill(tl, ceilMasked, "masked", 500)]);
          await Promise.all([iBits.fill(tl, ceilBits, "plain", 400), rBits.fill(tl, floorBits, "plain", 400)]);
        },
      },
      {
        title: t("how-detailed-evaluate-title"),
        text: [t("how-detailed-evaluate-text-chain"), t("how-detailed-evaluate-text-local")],
        async run({ I, R, carry }, tl) {
          await Promise.all([
            I.show(tl, 6, t("how-detailed-carry-chain"), "muted"),
            R.show(tl, 6, t("how-detailed-garbled"), "muted"),
            R.show(tl, 7, t("how-detailed-initiator-evaluates"), "muted"),
          ]);
          carry.g.style.opacity = 1;
          await carry.fill(tl, carryMasked, "masked", 2600);
        },
      },
      {
        title: t("how-detailed-open-title"),
        text: viaRelay
          ? [t("how-detailed-open-text-hosted"), t("how-detailed-open-text-partial")]
          : [t("how-detailed-open-text-free"), t("how-detailed-open-text-release")],
        async run({ stage, I, R, relay, rRelay, across, count }, tl) {
          if (viaRelay) {
            await send(stage, tl, rRelay, { label: t("how-detailed-pkt-releasing"), kind: "note", ms: 700 });
            await relay.show(tl, 1, t("how-detailed-release-on-record"), "muted");
          }
          await send(stage, tl, across, { label: t("how-detailed-pkt-shares"), kind: "sealed", reverse: true, ms: 1100, onArrive: () => count(1, 3000) });
          await I.show(tl, 8, answer, "ok");
          await I.pulse(tl, 400);
          await send(stage, tl, across, { label: t("how-detailed-pkt-mask"), kind: "sealed", ms: 1100, onArrive: () => count(1, 3000) });
          await R.show(tl, 8, answer, "ok");
          await R.pulse(tl, 400);
        },
      },
      {
        title: t("how-detailed-fingerprint-title"),
        text: viaRelay
          ? [
            t("how-detailed-fingerprint-text"),
            t("how-detailed-fingerprint-text-ack"),
            t("how-detailed-fingerprint-text-relay"),
          ]
          : [t("how-detailed-fingerprint-text"), t("how-detailed-fingerprint-text-direct")],
        async run({ stage, I, R, relay, iRelay, rRelay, meter }, tl) {
          await Promise.all([
            I.show(tl, 9, t("how-detailed-fingerprint", { words: FINGERPRINT }), "secret"),
            R.show(tl, 9, t("how-detailed-fingerprint", { words: FINGERPRINT }), "secret"),
          ]);
          if (viaRelay) {
            await Promise.all([
              send(stage, tl, iRelay, { label: t("how-detailed-pkt-ack"), kind: "note", ms: 700 }),
              send(stage, tl, rRelay, { label: t("how-detailed-pkt-ack"), kind: "note", ms: 700 }),
            ]);
            relay.row(0, t("how-detailed-relay-completed", { id: ID }), "ok");
            await relay.show(tl, 2, t("how-detailed-never-saw"), "muted");
          }
          meter.classList.add("final");
          await fadeIn(tl, meter, 300);
        },
      },
    ],
  };
}

// ---------------------------------------------------------------------------
// Scene 3: connecting, free (docs/free-tier.md, "The pairing flow")

// Three DERP servers stand in for a DERP map's regions; the names are made
// up. The page opens one WebSocket per region and keeps the first to open.
const DERPS = ["derp-a", "derp-b", "derp-c"];
const KEPT = 1;
const FREE_LINK = "#derp-b/9fq2….words";

export const freeConnect = {
  viewBox: VIEW,
  setup(stage) {
    const { I, R } = browsers(stage, false);
    const map = new Box(stage, { x: 20, y: 20, w: 170, h: 80, kind: "server", title: t("how-detailed-box-map"), sub: t("how-detailed-box-map-sub") });
    const derps = DERPS.map((name, k) =>
      new Box(stage, { x: 330 + k * 105, y: 20, w: 95, h: 96, kind: "server", title: t("how-detailed-box-derp"), sub: name }));
    const iStun = new Box(stage, {
      x: 318, y: 398, w: 152, h: 74, kind: "server", title: t("how-detailed-box-stun"), sub: t("how-detailed-box-stun-sub", { provider: "Cloudflare" }),
    });
    const rStun = new Box(stage, {
      x: 490, y: 398, w: 152, h: 74, kind: "server", title: t("how-detailed-box-stun"), sub: t("how-detailed-box-stun-sub", { provider: "Nextcloud" }),
    });
    // The free page is a directory of static files; any host can serve it.
    const pageHost = new Box(stage, {
      x: 760, y: 20, w: 180, h: 80, kind: "server", title: t("how-detailed-box-page-host"), sub: t("how-detailed-box-page-host-sub"),
    });
    const ix = L.init.x + L.init.w / 2;
    const rx = L.resp.x + L.resp.w / 2;
    const dBottom = (k, dx = 0) => ({ x: 330 + k * 105 + 47.5 + dx, y: 116 });
    const toDerp = (k) => {
      const b = dBottom(k, -8);
      return `M${ix} ${L.init.y}C${ix} 130 ${b.x} 150 ${b.x} ${b.y}`;
    };
    const b = dBottom(KEPT, -8);
    const c = dBottom(KEPT, 8);
    const ctx = {
      stage, I, R, map, derps, iStun, rStun, pageHost,
      iPage: new Wire(stage, `M${L.init.x + 230} ${L.init.y}C${L.init.x + 230} 145 720 150 ${pageHost.x} 60`),
      rPage: new Wire(stage, `M${L.resp.x + 180} ${L.resp.y}V${pageHost.y + pageHost.h}`),
      iMap: new Wire(stage, `M${L.init.x + 81} ${L.init.y}V100`),
      iDerp: DERPS.map((_, k) => new Wire(stage, toDerp(k))),
      rDerp: new Wire(stage, `M${rx} ${L.resp.y}C${rx} 130 ${c.x} 150 ${c.x} ${c.y}`),
      // Joiner to Initiator by way of the kept DERP server.
      viaDerp: new Wire(stage,
        `M${rx} ${L.resp.y}C${rx} 130 ${c.x} 150 ${c.x} ${c.y}L${b.x} ${b.y}C${b.x} 150 ${ix} 130 ${ix} ${L.init.y}`,
        { cls: "ghost" }),
      iStunWire: new Wire(stage, `M${L.init.x + L.init.w} 430H${iStun.x}`),
      rStunWire: new Wire(stage, `M${L.resp.x} 430H${rStun.x + rStun.w}`),
      oob: new Wire(stage, `M${ix} ${L.init.y + L.init.h}C${ix} 548 ${rx} 548 ${rx} ${L.resp.y + L.resp.h}`, {
        cls: "wire dashed", label: t("how-detailed-wire-own-channel"), labelAt: 0.5, labelDy: 18,
      }),
      across: new Wire(stage, ACROSS, { label: t("how-detailed-wire-direct"), labelDy: -14 }),
      tunnel: new Wire(stage, ACROSS, { cls: "tunnel", layer: "tunnels" }),
    };
    R.row(0, t("how-detailed-no-link"), "muted");
    return ctx;
  },
  steps: [
    {
      title: t("how-detailed-form-title"),
      text: [t("how-detailed-form-text-download"), t("how-detailed-form-text-options")],
      async run({ stage, I, pageHost, iPage }, tl) {
        await iPage.draw(tl, 400);
        await send(stage, tl, iPage, { label: t("how-detailed-pkt-get-page"), kind: "clear", ms: 800 });
        await send(stage, tl, iPage, { label: t("how-detailed-pkt-page"), kind: "clear", reverse: true, ms: 900 });
        await I.tag(tl, t("how-page-app-loaded"));
        await pageHost.show(tl, 0, t("how-detailed-saw-address"), "muted");
        await iPage.fade(tl, 300);
        await I.show(tl, 0, t("how-detailed-role-ceiling"));
        await I.show(tl, 1, t("how-detailed-check-words", { words: CHECK_WORDS }), "secret");
        await I.show(tl, 2, t("how-detailed-introducer-tailscale"), "muted");
        await I.show(tl, 3, t("how-detailed-stun", { provider: "Cloudflare" }), "muted");
      },
    },
    {
      title: t("how-detailed-pick-title"),
      text: [t("how-detailed-pick-text-open"), t("how-detailed-pick-text-login")],
      async run({ stage, I, map, derps, iMap, iDerp }, tl) {
        await iMap.draw(tl, 300);
        await send(stage, tl, iMap, { label: t("how-detailed-pkt-map-request"), kind: "clear", ms: 600 });
        await send(stage, tl, iMap, { label: t("how-detailed-pkt-map"), kind: "clear", reverse: true, ms: 600 });
        await map.show(tl, 0, t("how-detailed-saw-address"), "muted");
        await iMap.fade(tl, 300);
        await Promise.all(iDerp.map((w) => w.draw(tl, 500)));
        await Promise.all(iDerp.map((w, k) =>
          send(stage, tl, w, { label: t("how-detailed-pkt-open"), kind: "note", ms: k === KEPT ? 700 : 1000 })));
        await Promise.all(derps.map((d, k) =>
          k === KEPT ? d.show(tl, 0, t("how-detailed-kept"), "ok") : d.show(tl, 0, t("how-detailed-closed"), "muted")));
        await Promise.all(iDerp.filter((_, k) => k !== KEPT).map((w) => w.fade(tl, 400)));
        await send(stage, tl, iDerp[KEPT], { label: t("how-detailed-pkt-login"), kind: "note", ms: 800 });
        await I.show(tl, 4, t("how-detailed-free-link", { link: FREE_LINK }));
      },
    },
    {
      title: t("how-detailed-send-title"),
      text: [t("how-detailed-free-send-text-link"), t("how-detailed-free-send-text-open")],
      async run({ stage, R, pageHost, oob, rPage }, tl) {
        await oob.draw(tl, 500);
        await send(stage, tl, oob, { label: FREE_LINK, kind: "clear", ms: 1600 });
        await R.show(tl, 0, t("how-detailed-opened-link"));
        await rPage.draw(tl, 300);
        await send(stage, tl, rPage, { label: t("how-detailed-pkt-get-page"), kind: "clear", ms: 600 });
        await send(stage, tl, rPage, { label: t("how-detailed-pkt-page"), kind: "clear", reverse: true, ms: 700 });
        await R.tag(tl, t("how-page-app-loaded"));
        pageHost.row(0, t("how-detailed-saw-both"), "muted");
        await rPage.fade(tl, 300);
        await R.show(tl, 1, t("how-detailed-free-fragment"), "secret");
        await R.show(tl, 2, t("how-detailed-introducer", { host: DERPS[KEPT] }), "muted");
        await R.show(tl, 3, t("how-detailed-stun", { provider: "Nextcloud" }), "muted");
        await R.show(tl, 4, t("how-detailed-nothing-shared"), "muted");
      },
    },
    {
      title: t("how-detailed-hello-title"),
      text: [t("how-detailed-hello-text-press"), t("how-detailed-hello-text-sealed")],
      async run({ stage, I, R, derps, rDerp, viaDerp }, tl) {
        R.row(4, t("how-detailed-pressed"), "");
        await rDerp.draw(tl, 500);
        await R.show(tl, 5, t("how-detailed-saying-hello"), "muted");
        await send(stage, tl, viaDerp, { label: t("how-detailed-pkt-hello"), kind: "sealed", ms: 1500 });
        await derps[KEPT].show(tl, 1, t("how-detailed-sees-sizes"), "muted");
        await I.show(tl, 5, t("how-detailed-theyre-here"), "muted");
      },
    },
    {
      title: t("how-detailed-offer-title"),
      text: [t("how-detailed-offer-text-build"), t("how-detailed-offer-text-stun")],
      async run({ stage, I, R, iStun, rStun, iStunWire, rStunWire, viaDerp }, tl) {
        await iStunWire.draw(tl, 300);
        await send(stage, tl, iStunWire, { label: t("how-detailed-pkt-my-address"), kind: "clear", ms: 500 });
        await send(stage, tl, iStunWire, { label: t("how-detailed-pkt-address"), kind: "clear", reverse: true, ms: 500 });
        await iStun.show(tl, 0, t("how-detailed-saw-address"), "muted");
        await I.show(tl, 6, t("how-detailed-gathered"), "muted");
        await send(stage, tl, viaDerp, { label: t("how-detailed-pkt-offer"), kind: "sealed", reverse: true, ms: 1500 });
        R.row(5, t("how-detailed-got-offer"), "muted");
        await rStunWire.draw(tl, 300);
        await send(stage, tl, rStunWire, { label: t("how-detailed-pkt-my-address"), kind: "clear", ms: 500 });
        await send(stage, tl, rStunWire, { label: t("how-detailed-pkt-address"), kind: "clear", reverse: true, ms: 500 });
        await rStun.show(tl, 0, t("how-detailed-saw-address"), "muted");
        await R.show(tl, 6, t("how-detailed-gathered"), "muted");
        await send(stage, tl, viaDerp, { label: t("how-detailed-pkt-answer"), kind: "sealed", ms: 1500 });
      },
    },
    {
      title: t("how-detailed-direct-title"),
      text: [t("how-detailed-direct-text-open"), t("how-detailed-direct-text-trade")],
      async run({ I, R, derps, iDerp, rDerp, across }, tl) {
        await across.draw(tl, 700);
        await Promise.all([iDerp[KEPT].fade(tl, 500), rDerp.fade(tl, 500)]);
        derps[KEPT].row(0, t("how-detailed-closed"), "muted");
        I.row(7, t("how-detailed-connected-directly"), "ok");
        await R.show(tl, 7, t("how-detailed-connected-directly"), "ok");
        I.row(8, t("how-detailed-has-joiner-address"), "secret");
        await R.show(tl, 8, t("how-detailed-has-initiator-address"), "secret");
      },
    },
    {
      title: t("how-detailed-free-seal-title"),
      text: [t("how-detailed-free-seal-text-same"), t("how-detailed-free-seal-text-lockout")],
      async run({ stage, I, R, across, tunnel }, tl) {
        await crossing(stage, tl, across, { label: t("how-detailed-pkt-spake"), kind: "opaque", ms: 1100 });
        await crossing(stage, tl, across, { label: t("how-detailed-pkt-key-check"), kind: "opaque", ms: 1100 });
        I.row(9, t("how-detailed-confirmed"), "ok");
        await R.show(tl, 9, t("how-detailed-confirmed"), "ok");
        await tunnel.draw(tl, 500);
        await crossing(stage, tl, across, { label: t("how-detailed-pkt-circuit-check"), kind: "sealed", ms: 1100 });
        I.row(10, t("how-detailed-sealed"), "ok");
        await R.show(tl, 10, t("how-detailed-sealed"), "ok");
      },
    },
  ],
};

// ---------------------------------------------------------------------------
// The whole Sounding in one walk: connect, a bridge that clears away what
// is finished, then the comparison on the same stage.

const COMPARE_VIEW = [0, 150, 960, 330];

/** Fades the browsers' (and relay's) rows, zooms in, and builds the comparison on the stage. */
async function handOver(a, second, tl, boxes) {
  await Promise.all(boxes.map((b) => b.clear(tl)));
  await a.stage.zoomTo(tl, COMPARE_VIEW);
  const b = second.build(a.stage, a);
  const rows = [b.I, b.R, b.relay].filter(Boolean).flatMap((box) => box.rows.filter(Boolean));
  await fadeIn(tl, [...rows, b.meter], 400);
  return b;
}

export function hostedWalk() {
  const second = comparison("relay");
  return chain({
    label: t("how-detailed-hosted-label"),
    intro: [t("how-detailed-hosted-intro"), t("how-page-press-play")],
    first: hostedConnect,
    second,
    parts: [t("how-page-part-connecting"), t("how-page-part-comparing")],
    bridge: {
      title: t("how-detailed-aside-hosted-title"),
      text: [t("how-detailed-aside-hosted-text"), t("how-detailed-aside-hosted-relay")],
      async run(a, tl) {
        await Promise.all([a.acct.fadeOut(tl), a.iAcct.fade(tl), a.acctRelay.fade(tl), a.oob.fade(tl)]);
        await a.site.reshape(tl, { y: L.relay.y - 26, h: L.site.y + L.site.h - (L.relay.y - 26) });
        return handOver(a, second, tl, [a.I, a.R, a.relay]);
      },
    },
  });
}

export function freeWalk() {
  const second = comparison("direct");
  return chain({
    label: t("how-detailed-free-label"),
    intro: [t("how-detailed-free-intro"), t("how-page-press-play")],
    first: freeConnect,
    second,
    parts: [t("how-page-part-connecting"), t("how-page-part-comparing")],
    bridge: {
      title: t("how-detailed-aside-free-title"),
      text: [t("how-detailed-aside-free-text"), t("how-detailed-aside-free-alone")],
      async run(a, tl) {
        await Promise.all([
          a.map.fadeOut(tl), a.pageHost.fadeOut(tl), ...a.derps.map((d) => d.fadeOut(tl)),
          a.iStun.fadeOut(tl), a.rStun.fadeOut(tl),
          a.iStunWire.fade(tl), a.rStunWire.fade(tl), a.oob.fade(tl),
        ]);
        return handOver(a, second, tl, [a.I, a.R]);
      },
    },
  });
}
