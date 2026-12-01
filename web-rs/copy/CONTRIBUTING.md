# Contributing a translation

This crate holds every string the Sounding pages show, one file per
language, and the checks that keep those files honest. You need to read
the language you are editing; you do not need to know Rust.

## What the files are

- `i18n/en.ftl` — English, the source. Every other `i18n/<tag>.ftl` carries
  the same message ids in another language, in
  [Fluent](https://projectfluent.org/fluent/guide/).
- `i18n/xa.ftl` and `src/generated.rs` are generated from the catalogs —
  never edit them by hand. `src/lib.rs` holds the generator and the
  `LOCALES` table (one row of facts per language); `tests/` the checks;
  `review/` your review sheet (ignored by git).

## Editing a catalog

- Edit only `i18n/<tag>.ftl`. The id left of `=` never changes; the text
  right of it is yours. Never edit `en.ftl` to make a translation fit.
- The `###` lines at the top are the translator's notes: the glossary
  ("Sounding" is the product's name and stays untranslated in every
  catalog so far), the register, the decisions a reviewer should know.
  Read them first; add to them when you decide something.
- Every message in a translated catalog carries `# source-hash: <hash>`
  above it: the fingerprint of the English it was translated from. Leave
  it alone unless English changed under you (below). In `en.ftl` the `#`
  comments cite the document that sanctions a claim; the English of those
  claim-bearing entries is pinned word for word in `tests/pins.rs` and
  cannot change without a decision. Translate them faithfully — a
  softened, hedged or inverted claim is exactly the mistake the review
  exists to catch.
- `{ $name }` is a placeable filled in at runtime: keep it exactly as
  written and put it where your language wants it. `{ -role-label($role) }`
  and `{ -role-hint($role) }` reach the two shared terms at the top of the
  file; translate the terms' arms, keep their keys.
- A message whose whole content is `{ $credits -> … }` chooses by number.
  Arms are exact numbers (`[1]`) or CLDR plural categories (`[zero]`,
  `[one]`, `[two]`, `[few]`, `[many]`), and `*[other]` is always required.
  Your language's rule decides which categories exist — Spanish writes
  `[1]`, `[many]`, `*[other]`; Arabic all six — and the checks refuse a
  category the rule never produces as well as one it produces that no arm
  covers.

## Running the checks

At the root of this tree, `nix develop` opens a shell with everything
below (without Nix: cargo, rustfmt and cargo-nextest). Then:

    cd web-rs
    cargo nextest run --locked -p sounding-web-copy

What a failure means:

- `translations` — `<tag>: <id> — stale: translated from …, English is now
  <hash>`: English moved; re-translate or re-approve the entry and write
  the new hash. `no source-hash`: add the line. `missing from the
  catalog`: add the message (unless it is on `PENDING_FANOUT` in
  `src/lib.rs`, the maintainers' batch of English-only strings).
- `currency` — the committed `src/generated.rs` or `i18n/xa.ftl` no longer
  match the catalogs: regenerate (below). This is also where the
  generator's refusals surface, each naming the entry: `[x] is not a CLDR
  plural category`, `[x] is a category <Rule> never produces`, `<Rule>
  makes <n> [x], which no arm covers`, `a select needs *[other]`, `selector
  $x is not in the signature` (a placeable was renamed).
- `pins`, `vetoes` — English only: they fail when `en.ftl` changed.
- `plural`, `locale`, `roundtrip`, `self_contained`, `pseudo` — the crate's
  own machinery; a failure there is a bug, say so in your change.

## Regenerating

    cargo run --locked -p sounding-web-copy --bin emit

rewrites `i18n/xa.ftl` and `src/generated.rs` from the catalogs. Run it
after every catalog edit — the generated module carries every language's
text, so `currency` fails until you do — and commit the two with the
catalog. `emit -- hashes` prints every English id with its current hash.

## The review sheet, for your own eyes

    cargo run --locked -p sounding-web-copy --bin emit -- review <tag>

prints every entry with the English beside your text, stale and missing
ones marked. For an independent crude check, from the root of the tree
inside `nix develop` (Linux; a large first download; wired for ar, de, es,
fr, he, pt, ru, zh):

    nix run .#backtranslate-catalog -- <tag>

writes `web-rs/copy/review/<tag>.md` with a machine's English back beside
each line. It shows dropped negations, wrong senses and mangled
placeables; it is a reading aid, never a verdict.

## Adding a language

The order matters: the committed module matches on every language, so
the code half must come after the generator has seen the catalog.

1. Write `i18n/<tag>.ftl` with every id in `en.ftl`, header notes and all.
2. In `src/lib.rs`, add a `LocaleSpec` row (tag, native name, `dir`, digit
   separator, plural rule, `offered: true`, `reviewed: false`,
   `translated: true`) and append it to `LOCALES`. A plural rule not yet
   there is a `PluralRule` variant with CLDR's samples in
   `tests/plural.rs` — ask a maintainer.
3. Run `emit -- hashes`, stamp each message's `# source-hash:` line, run
   `emit`.
4. Only then add the `Locale` variant, its `ALL` entry and `spec()` arm,
   and the metadata test in `tests/locale.rs`; build — the compiler names
   anything missed.
5. Run the checks and produce the sheet. `git add` the new file before any
   `nix build`: Nix sees only what git tracks.

## "Unreviewed"

A catalog is offered from its first complete draft, marked unreviewed in
the language control and with a one-line notice at the top of every page
in that language. A maintainer flips the row's `reviewed` to `true` after
a named reader of the language has signed off on the sheet — never the
contributor, never the machine round trip.

## Sending your change

Open a pull request against <https://github.com/thesoundingsite/sounding>,
or send a patch (`git format-patch`), one catalog per change, saying which
language, whether you read it natively, and what the sheet showed.
