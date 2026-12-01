# web/how/ — the "How it works" page

One page that walks through a whole Sounding, from connecting to the
answer, as an SVG animation. It opens on the **Overview** (plain words, four
steps per part) and switches to **Detailed** (every message, who can read
it); a second switch picks the **Hosted** or the **Free** version. Each
site's build sets `data-default-tier` on `<html>` to its own version;
`?view=detailed` and `?tier=free` override.

Plain files, no wasm and no build step: the page is the source. It is
served under the same Content-Security-Policy as every other page, so the
shell carries no inline script or style (`web-rs/prefs/tests/how.rs` pins
that, and the pasted lockup, appearance control and footer).

| File | What |
|---|---|
| `index.html` | the shell: header, the two switches, the walk, the footer |
| `how.js` | the entry: the four walks by view and tier |
| `page.js` | mounts the player and wires the two switches |
| `components.js` | the drawing pieces, with no knowledge of either service: stage, boxes (browsers, servers, groups, stacks), wires, packets, bit rows, the timeline, the player, and `chain()`, which joins two scenes with a bridge step |
| `scenes.js` | the detailed walks: `hostedWalk()`, `freeWalk()`, and the scenes they join |
| `simple-scenes.js` | the overview walks: `simpleWalk(tier)` and its scenes |
| `styles.css` | the page's sheet, after `../src/theme.css`, whose tokens it builds on |
| `copy.js` | `t(id, args)`: the page's strings, and the shell's text by `data-copy` |
| `copy.en.js` | **generated**: the catalog's `how-*` entries as a module (below) |

## Its words

Every word the page shows is an entry in the copy catalog,
`web-rs/copy/i18n/en.ftl`, under `## howPage`, `## howOverview` and
`## howDetailed`, reviewed like the rest of the site's copy. The scripts
name entries by id (`t("how-detailed-pay-title")`) and keep only made-up
data (the Sounding id, the words, the numbers). `copy.en.js` is generated;
after changing a `how-*` entry, regenerate it from `web-rs/`:

    cargo run --locked -p sounding-web-copy --bin emit -- how > ../web/how/copy.en.js

`web-rs/prefs/tests/how.rs` fails until it is current, and fails if the page
names an id the catalog lacks, if an entry goes unnamed, or if the shell's
own text (shown before the script runs) differs from the catalog. It cannot
see a new English literal written straight into a script: use `t()`.

To look at it from this tree, serve this tree's root over HTTP (ES modules do not
load from `file://`) and open `/web/how/`.

The hosted site serves it at `/about/how` (`nix/how-dist.nix`, composed into
`web-dist-cut` and `web-dist-accounting-cut`): the build copies in the stylesheet, theme script, brand
directory and badges the shell names by source-tree path, and points the
shell at them by absolute path under `/about/how/`.

## What is real and what is made up

Real: the order of events, who talks to whom, which messages a server can
read, that the check words and the numbers never cross the wire, that the
Initiator evaluates and sees the answer first, and the frame meter's
totals (about 75 frames and 182 KB per Sounding on the 32-bit carry chain,
`docs/protocol.md` §4).

Made up: the Sounding id, the DERP server names, the token, the check
words, the fingerprint, the two numbers, every mask, and how the frame
totals are spread across the steps.

Simplified: the detailed masked-input step shows each side sending its
masked bits, where the real exchange also hands the evaluator a key per
masked bit (the caption says so); the preprocessing burst is 16 drawn
packets, not 35 round trips. The overview folds the handshake, the setup
traffic and the evaluation into one picture each, and on free shows the
page host and the introducers as one stack of public services.

With `prefers-reduced-motion: reduce`, nothing autoplays: Play and Next
land each step in its end state.
