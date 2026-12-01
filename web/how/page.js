// The page glue: one Player for the walk, and the two switches that pick
// which walk it plays. View is "overview" (the default) or "detailed";
// tier is "hosted" or "free", defaulting to <html data-default-tier>, which
// each site's build sets to its own. ?view= and ?tier= override both.

import { Player } from "./components.js";
import { t, fillShell } from "./copy.js";

/** The player's control labels, from the catalog. */
const labels = {
  restart: t("how-page-restart"),
  restartHint: t("how-page-restart-hint"),
  back: t("how-page-back"),
  backHint: t("how-page-back-hint"),
  play: t("how-page-play"),
  pause: t("how-page-pause"),
  replay: t("how-page-replay"),
  playHint: t("how-page-play-hint"),
  next: t("how-page-next"),
  nextHint: t("how-page-next-hint"),
  speed: t("how-page-speed"),
  stepOf: (step, count) => t("how-page-step-of", { step, count }),
};

const pick = (value, allowed, fallback) => (allowed.includes(value) ? value : fallback);

/** scenes[view][tier]() makes the walk to show. */
export function mountWalk(scenes) {
  fillShell();
  const main = document.querySelector("main.how");
  const root = document.getElementById("walk");
  const reducedMotion = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const note = document.getElementById("rm-note");
  if (note) note.hidden = !reducedMotion;

  const query = new URLSearchParams(location.search);
  const state = {
    view: pick(query.get("view"), ["overview", "detailed"], "overview"),
    tier: pick(query.get("tier"), ["hosted", "free"], pick(document.documentElement.dataset.defaultTier, ["hosted", "free"], "hosted")),
  };
  const viewButtons = [...main.querySelectorAll("[data-view]")];
  const tierButtons = [...main.querySelectorAll("[data-tier]")];
  let player = null;

  const show = () => {
    if (player) player.stop();
    main.dataset.view = state.view;
    root.classList.toggle("overview", state.view === "overview");
    viewButtons.forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.view === state.view)));
    tierButtons.forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.tier === state.tier)));
    player = new Player(root, scenes[state.view][state.tier](), { reducedMotion, labels });
  };
  viewButtons.forEach((b) => b.addEventListener("click", () => {
    state.view = b.dataset.view;
    show();
  }));
  tierButtons.forEach((b) => b.addEventListener("click", () => {
    state.tier = b.dataset.tier;
    show();
  }));
  show();
}
