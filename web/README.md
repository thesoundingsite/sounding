# web/ — the shared stylesheet

The served pages are Leptos (`web-rs/`), nix-built into the `web/dist`
symlink: `nix build .#web-dist-cut -o web/dist` (the development build;
the hosted site serves `web-dist-accounting-cut`, see `../README.md`). The approved copy is
`web-rs/copy/i18n/en.ftl`, the copy crate's auditable surface. What lives
here:

| Path | What |
|---|---|
| `src/theme.css` | the theme every Sounding site shares: colour and type tokens, the `data-theme` choice, the appearance control, the shared footer. Linked ahead of `styles.css` |
| `src/styles.css` | the product pages' stylesheet, pulled by `web-rs`'s trunk builds and the nix dists |
| `how/` | the "How it works" page: plain files, no wasm (its README) |
| `THIRD-PARTY.md` | the licenses of what the bundle links beyond this tree's own MIT code |
| `dist/` | the nix-built compose the dev relayd serves (a symlink, untracked) |

`dist/` is only as fresh as the last build that wrote it; rebuild it by hand
with the command above. The bundle's `/wasm/join/*` filenames carry no
content hash, so after a rebuild the browser must bypass its cache (a hard
reload) or it keeps running the previous module against the new HTML.

## The theme on another site

A Sounding site without the wasm (the blog, the pricing demo) takes the
same look and the same light/dark/auto control from three files, copied
verbatim:

1. `src/theme.css`, linked ahead of the site's own stylesheet. A site may
   override tokens after it (the pricing demo its accent and font), never
   edit the copy.
2. `../web-rs/prefs/theme.js`, a classic script in the `<head>`: not
   `async`, `defer` or a module, so a stored choice is applied before the
   first paint.
3. `../web-rs/prefs/theme-switch.html`, pasted where the control goes.

The choice lives in that site's own `localStorage` under the key `theme`;
each subdomain keeps its own, so a choice made on one site does not follow
a person to another. Anything on the page that switches on
`prefers-color-scheme` by itself (a `media` attribute on a `<link>` or a
`<picture>` source) does not see a manual choice; key it on
`:root[data-theme]` and the system preference together instead.

## The footer on another site

Every Sounding site ends with the same footer: the lockup, links to the four sites
(thesounding.site, free.thesounding.site, pricing.thesounding.site,
blog.thesounding.site) and the source repository, then the AI:X badge
(0rwx.com). The product's pages mount it from `PageFooter` in
`../web-rs/prefs/src/footer.rs`. A site without the wasm takes it from:

1. `../web-rs/prefs/footer.html`, the component's English render, pasted
   inside the site's own `<footer>`. Change the component, never this copy
   alone: `tests/render.rs` pins the two together.
2. `../web-rs/prefs/0rwx/`, 0rwx's two badge images (released into the
   public domain on 0rwx.com), served from `/0rwx/`, the directory the
   pasted copy names.
3. `src/theme.css` (above), which styles the footer and shows the badge for
   the scheme in force, the manual choice included.
4. `../web-rs/prefs/brand/` beside that copy of `theme.css`, for the
   lockup's typeface (below).

The links are absolute, since the same markup lands on four origins.

## The lockup and the icons on another site

The lockup is the logo and the domain, thesounding.site, as one link. The
product's header opens with it (`Lockup` in `../web-rs/prefs/src/brand.rs`)
and so does the footer. A site without the wasm that wants it in its own
header pastes `../web-rs/prefs/lockup.html`, pinned to the component the
same way; adding `lockup-steps` to its class lets it step down on a narrow
header as the product's does.

The logo is inline SVG coloured from the theme's tokens, so it follows the
appearance choice; the word is set in Space Grotesk, which `theme.css`
loads from `brand/` beside itself. So a site that copies `theme.css` also
serves `../web-rs/prefs/brand/` (the font, its licence, and the icons) in
the same directory, and a site with a Content-Security-Policy allows
`font-src 'self'` and `img-src 'self'`. The icons' `<link>` tags are in
any of the product's shells (`../web-rs/app/index.html`); `brand/README.md`
says what each file is and how the font was cut.
