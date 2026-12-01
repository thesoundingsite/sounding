// The overview: the walk in plain words, for people who don't care how the
// cryptography works. Four steps per part, no protocol names. Same
// components as scenes.js; `tier` is "hosted" or "free".
//
// Every word comes from the copy catalog (t, from copy.js); the words and
// numbers shown are made-up data. Simplified on purpose: the free version's
// browser reaches the public services when the link is made, and the
// handshake, the setup traffic and the evaluation are each one picture.

import { Box, Wire, send, fadeIn, lockIcon, chain } from "./components.js";
import { t } from "./copy.js";

const VIEW = [960, 470];
const CHECK_WORDS = "harbor maple comet violet";
const YOURS = 72000;
const THEIRS = 65000;
// The made-up numbers make a deal possible.
const ANSWER = t("how-page-answer-yes");

const L = {
  you: { x: 30, y: 120, w: 300, h: 250 },
  them: { x: 630, y: 120, w: 300, h: 250 },
  server: { x: 400, y: 165, w: 160, h: 130 },
  intro: { x: 400, y: 14, w: 160, h: 74 },
  lane: 220,
};
const ACROSS = `M${L.you.x + L.you.w} ${L.lane}H${L.them.x}`;
const fmt = (n) => n.toLocaleString("en-US");

function people(stage) {
  const opts = { rowH: 30 };
  const you = new Box(stage, { ...L.you, ...opts, title: t("how-overview-box-you") });
  const them = new Box(stage, { ...L.them, ...opts, title: t("how-overview-box-them") });
  you.row0 = them.row0 = L.you.y + 62;
  return { you, them };
}

function server(stage) {
  return new Box(stage, {
    ...L.server, kind: "server", title: t("how-overview-box-server"), sub: t("how-overview-box-server-sub"), row0: L.lane + 42,
  });
}

const GLYPHS = "▖▗▘▙▚▛▜▝▞▟#%&@?*";
const scrambled = (n) => Array.from({ length: n }, () => GLYPHS[Math.floor(Math.random() * GLYPHS.length)]).join("");

/** Cycles a text element through scrambled strings, ending on `final`. */
function scramble(tl, node, final, ms = 900) {
  return tl.tween(ms, (p) => (node.textContent = p < 1 ? scrambled(final.length) : final));
}

function crossing(stage, tl, wire, opts) {
  return Promise.all([send(stage, tl, wire, opts), send(stage, tl, wire, { ...opts, reverse: true })]);
}

// ---------------------------------------------------------------------------

/** Connecting, simply. */
export function simpleConnect(tier = "hosted") {
  const hosted = tier === "hosted";
  return {
    // Only the free version uses the space above the browsers.
    viewBox: hosted ? [0, 100, 960, 380] : VIEW,
    holdMs: 3000,
    setup(stage) {
      const { you, them } = people(stage);
      const yx = L.you.x + L.you.w / 2;
      const tx = L.them.x + L.them.w / 2;
      const ctx = {
        stage, you, them,
        link: new Wire(stage, `M${yx} ${L.you.y + L.you.h}C${yx} 455 ${tx} 455 ${tx} ${L.them.y + L.them.h}`, {
          cls: "wire dashed", label: t("how-overview-wire-link"), labelDy: 18,
        }),
      };
      if (hosted) {
        ctx.server = server(stage);
        ctx.youWire = new Wire(stage, `M${L.you.x + L.you.w} ${L.lane}H${L.server.x}`);
        ctx.themWire = new Wire(stage, `M${L.them.x} ${L.lane}H${L.server.x + L.server.w}`);
        ctx.across = new Wire(stage, ACROSS, { cls: "ghost" });
        ctx.server.row(0, "", "muted");
      } else {
        ctx.intro = new Box(stage, {
          ...L.intro, kind: "server", title: t("how-overview-box-services"), sub: t("how-overview-box-services-sub"), stack: 2,
        });
        const ix = L.intro.x + L.intro.w / 2;
        ctx.youWire = new Wire(stage, `M${yx} ${L.you.y}C${yx} 50 ${ix - 120} 51 ${L.intro.x} 51`);
        ctx.themWire = new Wire(stage, `M${tx} ${L.them.y}C${tx} 50 ${ix + 120} 51 ${L.intro.x + L.intro.w} 51`);
        ctx.viaIntro = new Wire(stage,
          `M${tx} ${L.them.y}C${tx} 50 ${ix + 120} 51 ${L.intro.x + L.intro.w} 51H${L.intro.x}C${ix - 120} 51 ${yx} 50 ${yx} ${L.you.y}`,
          { cls: "ghost" });
        ctx.across = new Wire(stage, ACROSS, { label: t("how-overview-wire-direct"), labelDy: -12 });
      }
      ctx.tunnel = new Wire(stage, ACROSS, { cls: "tunnel", layer: "tunnels" });
      return ctx;
    },
    steps: [
      {
        title: t("how-overview-make-title"),
        text: [hosted ? t("how-overview-make-text-hosted") : t("how-overview-make-text-free")],
        async run({ stage, you, youWire }, tl) {
          await youWire.draw(tl, 500);
          await send(stage, tl, youWire, { label: t("how-overview-pkt-get-app"), kind: "clear", ms: 800 });
          await send(stage, tl, youWire, { label: t("how-overview-pkt-app"), kind: "clear", reverse: true, ms: 800 });
          await you.tag(tl, t("how-page-app-loaded"));
          if (hosted) {
            await send(stage, tl, youWire, { label: t("how-overview-pkt-make-link"), kind: "clear", ms: 800 });
            await send(stage, tl, youWire, { label: t("how-overview-pkt-link"), kind: "clear", reverse: true, ms: 800 });
          } else {
            await send(stage, tl, youWire, { label: t("how-overview-pkt-checking-in"), kind: "note", ms: 900 });
          }
          await you.show(tl, 0, t("how-overview-link-ready"), "ok");
        },
      },
      {
        title: t("how-overview-send-title"),
        text: [t("how-overview-send-text")],
        async run({ stage, them, link, themWire }, tl) {
          await link.draw(tl, 500);
          await send(stage, tl, link, { label: t("how-overview-pkt-link"), kind: "clear", ms: 1800 });
          await themWire.draw(tl, 500);
          await send(stage, tl, themWire, { label: t("how-overview-pkt-get-app"), kind: "clear", ms: 800 });
          await send(stage, tl, themWire, { label: t("how-overview-pkt-app"), kind: "clear", reverse: true, ms: 800 });
          await them.tag(tl, t("how-page-app-loaded"));
          await them.show(tl, 0, t("how-overview-opened"), "ok");
        },
      },
      {
        title: hosted ? t("how-overview-meet-title") : t("how-overview-introduced-title"),
        text: hosted
          ? [t("how-overview-meet-text")]
          : [t("how-overview-introduced-text"), t("how-overview-introduced-address")],
        async run(ctx, tl) {
          const { stage, you, them, themWire } = ctx;
          if (hosted) {
            await Promise.all([
              send(stage, tl, ctx.youWire, { label: t("how-overview-pkt-hello"), kind: "note", ms: 800 }),
              send(stage, tl, themWire, { label: t("how-overview-pkt-hello"), kind: "note", ms: 800 }),
            ]);
            await ctx.server.show(tl, 0, t("how-overview-passing"), "muted");
            await ctx.tunnel.draw(tl, 500);
            you.row(1, t("how-overview-connected"), "muted");
            await them.show(tl, 1, t("how-overview-connected"), "muted");
          } else {
            await send(stage, tl, ctx.viaIntro, { label: t("how-overview-pkt-hello"), kind: "sealed", ms: 1500 });
            await send(stage, tl, ctx.viaIntro, { label: t("how-overview-pkt-here"), kind: "sealed", reverse: true, ms: 1500 });
            await ctx.across.draw(tl, 700);
            await Promise.all([ctx.youWire.fade(tl, 500), themWire.fade(tl, 500)]);
            await ctx.tunnel.draw(tl, 500);
            you.row(1, t("how-overview-connected-directly"), "muted");
            await them.show(tl, 1, t("how-overview-connected-directly"), "muted");
          }
        },
      },
      {
        title: t("how-overview-words-title"),
        text: [t("how-overview-words-text")],
        async run({ stage, you, them, across }, tl) {
          await Promise.all([
            you.show(tl, 2, CHECK_WORDS, "secret"),
            them.show(tl, 2, CHECK_WORDS, "secret"),
          ]);
          await crossing(stage, tl, across, { kind: "sealed", ms: 1200 });
          you.row(3, t("how-overview-same-words"), "ok");
          await them.show(tl, 3, t("how-overview-same-words"), "ok");
          await Promise.all([you.pulse(tl), them.pulse(tl)]);
        },
      },
    ],
  };
}

/** Comparing, simply. */
export function simpleCompare(tier = "hosted") {
  const hosted = tier === "hosted";
  return {
    viewBox: [0, 100, 960, 290],
    holdMs: 3000,
    setup(stage) {
      return this.build(stage);
    },
    /** The starting picture, reusing a connect scene's context `prev` if given. */
    build(stage, prev = {}) {
      const { you, them } = prev.you ? prev : people(stage);
      const ctx = { stage, you, them };
      const shown = (w) => {
        w.path.style.opacity = 1;
        if (w.label) w.label.style.opacity = 1;
        return w;
      };
      if (hosted) {
        ctx.server = prev.server ?? server(stage);
        shown(prev.youWire ?? new Wire(stage, `M${L.you.x + L.you.w} ${L.lane}H${L.server.x}`));
        shown(prev.themWire ?? new Wire(stage, `M${L.them.x} ${L.lane}H${L.server.x + L.server.w}`));
        ctx.across = prev.across ?? new Wire(stage, ACROSS, { cls: "ghost" });
        ctx.server.row(0, t("how-overview-passing"), "muted");
      } else {
        ctx.across = shown(prev.across ?? new Wire(stage, ACROSS, { label: t("how-overview-wire-direct"), labelDy: -12 }));
      }
      shown(prev.tunnel ?? new Wire(stage, ACROSS, { cls: "tunnel", layer: "tunnels" }));
      you.row(0, t("how-overview-same-words"), "ok");
      them.row(0, t("how-overview-same-words"), "ok");
      return ctx;
    },
    steps: [
      {
        title: t("how-overview-numbers-title"),
        text: [t("how-overview-numbers-text")],
        async run({ you, them }, tl) {
          const a = you.row(1, fmt(YOURS), "big secret");
          const b = them.row(1, fmt(THEIRS), "big secret");
          const la = lockIcon(you.g, you.x + 140, you.slotY(1) - 15, 1.8, "ink");
          const lb = lockIcon(them.g, them.x + 140, them.slotY(1) - 15, 1.8, "ink");
          await fadeIn(tl, [a, b, la, lb], 400);
          you.row(2, t("how-overview-stays"), "muted");
          await them.show(tl, 2, t("how-overview-stays"), "muted");
        },
      },
      {
        title: t("how-overview-pieces-title"),
        text: [hosted ? t("how-overview-pieces-text-hosted") : t("how-overview-pieces-text-free")],
        async run({ stage, you, them, across }, tl) {
          await tl.stagger(220, Array.from({ length: 8 }, (_, k) => () =>
            send(stage, tl, across, { label: scrambled(4), kind: "sealed", reverse: k % 2 === 1, ms: 1000 })));
          const a = you.row(3, "", "muted");
          const b = them.row(3, "", "muted");
          await Promise.all([
            scramble(tl, a, t("how-overview-their-pieces", { pieces: scrambled(8) }), 700),
            scramble(tl, b, t("how-overview-their-pieces", { pieces: scrambled(8) }), 700),
          ]);
        },
      },
      {
        title: t("how-overview-work-title"),
        text: [t("how-overview-work-text"), t("how-overview-work-unscrambled")],
        async run({ stage, you, them, across }, tl) {
          const working = t("how-overview-working");
          const a = you.row(4, working, "muted");
          const b = them.row(4, working, "muted");
          await Promise.all([
            tl.tween(1800, (p) => {
              const dots = ".".repeat(Math.floor(p * 9) % 4);
              a.textContent = b.textContent = `${working}${dots}`;
            }),
            crossing(stage, tl, across, { kind: "sealed", ms: 1400 }),
          ]);
        },
      },
      {
        title: t("how-overview-answer-title"),
        text: hosted
          ? [t("how-overview-answer-text"), t("how-overview-answer-server")]
          : [t("how-overview-answer-text")],
        async run({ you, them, server: srv }, tl) {
          you.row(4, ANSWER, "ok big-ish");
          await them.show(tl, 4, ANSWER, "ok big-ish");
          await Promise.all([you.pulse(tl, 800), them.pulse(tl, 800)]);
          if (srv) await srv.show(tl, 0, t("how-overview-saw-neither"), "muted");
        },
      },
    ],
  };
}

// ---------------------------------------------------------------------------
// Start to finish in one walk: connect, clear away what is finished, compare.

/** Getting connected, then comparing, on one stage. */
export function simpleWalk(tier = "hosted") {
  const hosted = tier === "hosted";
  const first = simpleConnect(tier);
  const second = simpleCompare(tier);
  return chain({
    label: hosted ? t("how-overview-hosted-label") : t("how-overview-free-label"),
    intro: [hosted ? t("how-overview-hosted-intro") : t("how-overview-free-intro"), t("how-page-press-play")],
    first,
    second,
    parts: [t("how-overview-part-connecting"), t("how-overview-part-comparing")],
    bridge: {
      title: hosted ? t("how-overview-ready-title") : t("how-overview-aside-title"),
      text: [hosted ? t("how-overview-ready-text") : t("how-overview-aside-text")],
      async run(a, tl) {
        await Promise.all([a.link.fade(tl), a.intro ? a.intro.fadeOut(tl) : null]);
        await Promise.all([a.you, a.them, a.server].filter(Boolean).map((b) => b.clear(tl)));
        await a.stage.zoomTo(tl, second.viewBox);
        const b = second.build(a.stage, a);
        const rows = [b.you, b.them, b.server].filter(Boolean).flatMap((box) => box.rows.filter(Boolean));
        await fadeIn(tl, rows, 400);
        return b;
      },
    },
  });
}
