# System Architecture

Audience: contributors and reviewers. Terminology per [overview.md](overview.md); crypto decisions per [protocol.md](protocol.md) (Polytune primary). **One Rust implementation** of the protocol and session logic (§3); no blockchain; ephemeral by design.

## 1. Components

```
┌────────────────────────┐        ┌────────────────────────┐
│  Browser A (Initiator) │        │ Browser B (Respondent) │
│  ┌──────────────────┐  │        │  ┌──────────────────┐  │
│  │ crypto core WASM │  │        │  │ crypto core WASM │  │
│  │ (Rust: polytune+ │  │        │  │  (same bundle)   │  │
│  │  garble circuit) │  │        │  └──────────────────┘  │
│  └──────────────────┘  │        │   Leptos UI (Rust)     │
│   Leptos UI (Rust)     │        └───────────┬────────────┘
└───────────┬────────────┘                    │
            │  WSS (opaque 2PC frames)        │ WSS
            ▼                                 ▼
┌─────────────────────────────────────────────────────────┐
│             relayd (Rust, dropshot + tokio)             │
│  - WebSocket rooms keyed by sounding_id                 │
│  - store-and-forward, per-party ordered queues          │
│  - auth: creator_key / join_secret (single-bind)        │
│  - zero knowledge of message contents                   │
├─────────────────────────────────────────────────────────┤
│                sessiond (same binary, v1)               │
│  - Sounding CRUD + state machine (crates/protocol)      │
│  - settlement boundary: creator key, operator token, or │
│    the accounting token (broker mode) — §1 below        │
│  - outcome records, TTL sweeper (deletion)              │
├─────────────────────────────────────────────────────────┤
│  Postgres database "sounding", role "sounding":         │
│  soundings, outcomes                                    │
│  (no bounds, no protocol payloads — see privacy.md)     │
└─────────────────────────────────────────────────────────┘
            ▲                    ▲
            │ HTTPS              │ POST …/settle, bearing the accounting
   Static hosting/CDN:           │ token. The ONLY thing that crosses:
   HTML shells + WASM app        │ a sounding_id and a settlement event.
   (no SRI yet)                  │ No account concept exists in relayd.
                                 │
┌────────────────────────────────┴────────────────────────┐
│           accountingd (Rust, dropshot + tokio)          │
│  - accounts, magic-link email validation, sessions      │
│  - append-only credit ledger: reasons, never a delete   │
│  - broker: spend one credit, then settle the Sounding   │
│    on the user's behalf (the frozen failure ordering)   │
│  - signup codes, the feedback queue                     │
│  - admin: accounting-cli, and a console (tailnet only)  │
├─────────────────────────────────────────────────────────┤
│  Postgres database "sounding-accounting",               │
│  role "sounding-accounting": users, billing_accounts,   │
│  memberships, personal_accounts, magic_links,           │
│  sessions, signup_codes, credit_ledger, feedback,       │
│  api_keys, console_requests                             │
└─────────────────────────────────────────────────────────┘
   ▲  /account/… , same origin as the shell (front proxy
   │  routes the prefix); the creator's browser only
   └─ Browser A. The Respondent never touches accounting.
```

**Two services, two databases, two roles.** accounting is a separate
process with its own Postgres database under its own role, not a second
schema in relayd's — because the claim being made is that neither can read
the other, and a claim like that has to be refusable by Postgres rather
than by our own code. A VM test in the operator's repository (not in this
tree) asserts it in both directions:
each role is permission-denied selecting from the other's database, and
relayd's schema contains no accounting table and vice versa. What crosses
between them is a `sounding_id`: accounting names one when it settles, and
relayd has no word for a user, an address or a credit anywhere in its tree.

**One API definition, every client generated.** The REST surface and
the relay channel are declared once, as a dropshot API trait in
`api/relay`, and the OpenAPI document that trait generates is committed at
`contract/openapi.json`. Nothing hand-writes a client against it, and all of
it is in this tree, so regenerating is something a reader can do and check
(`api/`, below):

```
api/relay (the dropshot API trait)
        │  generates, committed
        ▼
contract/openapi.json ──► clients/relay-client (progenitor)
                          → crates/sounding-client (native), web-rs/app (wasm)

crates/protocol (ClientMsg/ServerMsg, SAS_WORDS, the constants)
        │  generates, committed
        ▼
contract/ws-schema.json,
contract/sas-words.json, contract/protocol-constants.json
        ──► the published contract for any non-Rust client

api/accounting (a second dropshot API trait)
        │  generates, committed
        ▼
contract/accounting-openapi.json ──► clients/accounting-client (progenitor)
                                     → native tooling and web-rs/app (wasm)
contract/accounting-error-codes.json ──► the closed error vocabulary
                                         clients branch on
```

The accounting pipeline is the relay's, mirrored wholesale rather than
generalised: a second service gets a second emitter binary, a second set of
files in the same flat `contract/` directory, and the same currency tests.
Its error vocabulary rides a committed JSON artifact of its own because
dropshot types `error_code` as a plain string, so a closed set cannot travel
in the OpenAPI document — the problem `ws-schema.json` already solves for the
relay's WebSocket.

The WebSocket messages need their own pipeline because an OpenAPI document
cannot carry them: a channel endpoint describes the upgrade, not the
messages. Every artifact above has a currency test — regenerating it is a
no-op, or the build fails naming the drift.

**As built:** relayd *is* the trait implemented — one
dropshot server for the five REST endpoints, the relay channel, and the static
shell. The web shell's routes are `unpublished` endpoints, so they never reach
`openapi.json` or any generated client: explicit routes for the two HTML
entrypoints, a wildcard under each directory (`wasm/`, the bundles, and
`about/`, the about pages: `/about/privacy`, the what-we-store page,
`/about/security`, its security-model companion, and `/about/how`, the
animated walk, each a directory answered with its `index.html`), and the
bespoke one for the invite path `/s/{id}` (→ `join.html`). Dropshot's router has no catch-all available at the root — `/api`
and `/s` are literal edges there — which is why the shell's root-level entries
are enumerated rather than swept, and why path resolution, the content-type map
and the traversal refusals are relayd's own code now instead of `ServeDir`'s.
There is still no separate static tier; a CDN in front is a deployment choice,
and SRI is not done yet.

relayd logs through two stacks, by decision and for now: dropshot's
per-request record on `slog`, relayd's own modules on `tracing`. That record prints the request URI
verbatim, query string included — which is what gives teeth to the rule that
no capability ever rides a query string, and the contract test that refuses
the first endpoint to declare one.

Two components the diagram's sessiond box only sketches:

- **The settlement boundary** (relayd's, not in this tree): an order
  is settled by an event naming it, authorized by a capability — the
  webhook shape. The order *is* the `soundings` row (`DRAFT` = unsettled);
  settlement drives the `Pay`/`PaymentFailed` arrows of the state machine. **Three capabilities exist**: the creator key (the stub
  checkout's two buttons), the operator token (config carries its SHA-256
  only, `RELAYD_FOUNDER_TOKEN_HASH`; relayd refuses `payments_enabled`
  without it), and the accounting token
  (`RELAYD_ACCOUNTING_TOKEN_HASH`, hash-only on the same terms, and refused
  unless payments are on). The third is **broker mode**: accountingd spends
  a credit and then settles on the user's behalf, so the settlement seam
  carries the whole account story without relayd learning that accounts
  exist. In broker mode the creator key settles nothing, because create is
  unauthenticated. A payment provider's signed webhook would be a fourth
  authorization behind the same seam; none exists. Refunds are recorded (log + metric), processed by
  nobody.
- **The house client** (`crates/sounding-client`, binary `house-demo`): a headless native binary —
  software holding one side of a real Sounding. An ordinary Initiator over
  the public API plus its own `native_client`; it settles with
  the operator token, or pays one credit per Sounding with an account API key
  through the accounting API as any customer would, and prints its invite URL to stdout for out-of-product
  distribution. Completely separate from relayd: its own process, holding
  its Bound and code the way any party does — the relay never sees either,
  and no house-specific endpoint exists. It carries a full TLS
  client stack — webpki roots plus an additive `--extra-ca` /
  `HOUSE_EXTRA_CA` for a private CA, one root store shared by its REST and
  WebSocket halves — so it runs against a remote relay, not just relayd's
  loopback. Every attempt it plays runs over the relay channel, like a
  browser's. It still links a WebRTC stack (webrtc-rs, `rtc.rs`), kept with
  its in-process tests as a building block for a future free native client;
  no run path drives it.

**One transport: the relay.** Every paid Sounding's frames cross relayd's
WebSocket relay channel, sealed end to end, for both browser and native
parties. No client negotiates a transport, and relayd serves no signaling
channel and no TURN credentials: the contract has neither, and the API
contract test pins the exact set of paths. `signaling.md` specifies a
WebRTC signaling surface the relay does not serve. What stays, off the
paid wire, are the peer building blocks: `crates/peer` (`sounding-peer`:
the data channel's label, the usability gate, the peer half of the WebRTC
vocabulary) and the browser driver's `peer.rs` and `transport.rs`, which
the free tier (`web-rs/free`) runs on, and the native `rtc.rs`. No paid client
calls any of them.
The trace drawer says the same on every run: the frames crossed our
server as ciphertext, and its tally counts what the server saw.

## 2. Repo layout (three cargo workspaces)

**What is not here.** The paid service's servers, relayd and accountingd,
are not in this repository. This repository is everything that runs in
your browser, the native client, and the contract those servers speak
(`contract/`, generated from the API traits in `api/`), so every byte the
browser executes can be rebuilt and checked from here alone.

**No JavaScript toolchain.** Every page that takes a Bound, and the
privacy and security pages, is Leptos; the copy catalogs are Fluent under a
Rust emitter — one per language, English the reference, the locale chosen
in the browser at load — and no JavaScript toolchain is in the build. The
hand-written JavaScript is: `web-rs/prefs/theme.js`, which every shell
loads to apply a stored appearance choice before the first paint (pinned to
the Rust constants it mirrors; on the free page the same lines sit inline);
the small module that starts each wasm bundle; and the How it works page
(`/about/how`, `web/how/`), plain scripts that animate the walk-through and
never see a Bound. None of it is bundled or minified.

**Three cargo workspaces**, each with its own lockfile. The **engine**
workspace is the root `Cargo.toml`; the **frontend** workspace is
`web-rs/`, a fresh-lock workspace consuming the engine's crates by path;
the **api** workspace, `api/`, holds the two API traits and the generator,
so the contract and the clients regenerate from this repository, in a lock
of their own that keeps dropshot and progenitor out of the engine's. The
servers implement the api workspace's traits in a workspace of their own.
`flake.nix` builds the served bundle, and only that, from this repository
(`nix/packages.nix`).

```
sounding/
  Cargo.toml       # the ENGINE workspace (its Cargo.lock beside it)
  crates/
    core/          # wrapper around polytune fork; circuit build; trace observer.
                   # No I/O: the browser links it into the
                   # web-rs app's wasm module, the native clients link it directly
    protocol-core/ # the cryptographic layer of the wire protocol: PAKE, sealed
                   # frames, transcript, check words, link fragment, Party/Role
    protocol/      # the relay's vocabulary above it: session states, REST/WS
                   # DTOs, metric names (schemars); re-exports protocol-core
    peer/          # sounding-peer: the peer half of a WebRTC data channel, no
                   # I/O; shared by the native client and the browser driver,
                   # driven by no paid path (the free tier uses it)
    sounding-client/ # the reusable non-browser client (binary: house-demo):
                   # a party over the public API + its native_client, its own
                   # WebRTC stack (webrtc-rs, unused by any run path);
                   # the demo settles with the operator token
  clients/         # the two committed progenitor clients, engine-workspace
    relay-client/  # members: the Rust client crates/sounding-client and the
                   # web-rs app call the API through
    accounting-client/  # mirroring relay-client's; consumed by web-rs/app
  contract/        # the committed generated artifacts every client reads:
                   # openapi.json, ws-schema.json, sas-words.json,
                   # protocol-constants.json, accounting-openapi.json,
                   # accounting-error-codes.json — each with a currency test
  circuits/        # every comparison circuit compiled into the client
                   # (garble_lang source, compiled at build); each has a
                   # *_floor_first twin, args swapped (protocol.md §5)
    compare.garble.rs        # the spec: ceiling >= floor over u64
    compare_u32.garble.rs    # the same over u32
    carry_chain.garble.rs    # u64 carry chain, proved equal to the spec
    carry_chain_u32.garble.rs  # u32 carry chain: what Soundings run
  web/             # the shared stylesheet; the served pages are Leptos,
                   # nix-built into the web/dist symlink; THIRD-PARTY.md
  web-rs/          # the FRONTEND cargo workspace (Leptos app + pages, driver,
                   # run: the relay-free attempt (confirm, run) over a
                   # RunLink, the lockout, the transcript recorder, the
                   # trace bus,
                   # run-ui: the run's screens as components,
                   # session, the copy crate with its i18n/*.ftl
                   # catalogs, the locale runtime); built entry points
                   # index.html, join.html, about/privacy/, about/security/
                   # plus free and free-page: the free tier's own static
                   # page (index.html, about/; nix free-dist)
  api/             # the API workspace (api/Cargo.toml, own Cargo.lock): what
                   # contract/ and clients/ are generated from
    relay/         # sounding-api: the relay's API declared once, a dropshot
                   # API trait (five REST endpoints + the relay channel), and
                   # emit-contract, which writes the documents it generates.
                   # No implementation, no server: the contract
    accounting/    # accounting-api: the SECOND service's contract, same
                   # shape (eleven operations under /account/), its DTOs, its
                   # closed error vocabulary, its ledger reason codes
    client-gen/    # the one generator that produces both committed clients
                   # from their contract documents
  nix/             # the wasm builders (join-dist, pages-dist, free-dist, the
                   # pinned wasm-bindgen CLI), packages.nix, the catalog
                   # round trip (backtranslate-catalog), check-doc-refs.sh
  flake.nix        # the dists, their checks, a dev shell
  docs/            # this documentation (README.md is the reading order);
                   # beside it: README, CONTRIBUTING, LICENSE
```

**The run layer.** What a party does between "the pipe to the other party
is open" and "the result bit is known" does not depend on who carries the
pipe, so it lives in its own crate, `web-rs/run` (`sounding-web-run`): the
attempt's two steps (`JoinedAttempt::confirm`, then
`ConfirmedAttempt::run(bound, clock)`), the client-side handshake lockout
and its storage seam, the transcript recorder, the run's half of the screen
decision, and the trace bus. It depends on `sounding-core`,
`sounding-protocol-core` and the driver's `Clock`, and deliberately not on
`sounding-protocol`, the relay's vocabulary. Whatever carries the pipe
implements `RunLink` (`web-rs/run/src/attempt.rs`): `disrupted` (resolves
only when the attempt must stop; it is raced against each step), `confirmed`
and `mismatched` (the handshake outcome, best effort), and `settle` (record
and acknowledge the result). Three implementations exist: `RelayLink` in
`web-rs/session` (the relay channel: the pump over `ServerMsg`, the
`ResultAck` MAC'd with the party's token, the wait for `COMPLETED`),
`FreeLink` in `web-rs/free` (the free tier's data channel), and a
`FakeLink` that tests the attempt's own decisions. `web-rs/run-ui` renders
the run's screens for either carrier. The native client
(`crates/sounding-client`) runs its own attempt loop over the same engine
and protocol crates; it does not use the run crate.

**The api workspace.** `api/` is a cargo workspace of three crates, with a
lock of its own: `api/relay` (`sounding-api`, binary `emit-contract`),
`api/accounting` (`accounting-api`, binary `emit-accounting-contract`) and
`api/client-gen`, which depends on both and writes the two committed
progenitor clients. The traits declare the API and implement nothing. Each
crate's tests regenerate what it emits (`tests/contract.rs` in the two API
crates, `tests/no_op.rs` in client-gen) and fail naming the drift, so the
committed `contract/` and `clients/` are checkable from this tree alone. The
separate lock keeps dropshot, progenitor and their code-generation closure
out of the engine lock and its pins; the clients
themselves need only `progenitor-client`, `reqwest`, `serde` and
`sounding-protocol`.

**Why the servers build in a workspace of their own.** The engine
workspace's `Cargo.lock` holds what polytune asks for, some of it exactly
(`aes =0.9.1` at the pinned commit), and it only moves as a deliberate
change. Separate locks let the servers track their own dependencies while
the engine's stay where the pinned polytune put them.

The split also follows the **trust boundary** the rest of this document
draws: relayd is store-and-forward and never runs a comparison, and its
dependency closure contains no 2PC engine (no polytune, no `garble_lang`,
no `sounding-core`). That is checked against the servers' own lockfile,
alongside the server code. `sounding-protocol` is shared by path, so the
wire vocabulary has one source and resolves independently in each lock.

## 3. Key design decisions

**One Rust implementation.** The protocol and session logic exist once, in
Rust. When a reviewer finds a bug, the fix lands in one place; logic
replicated across two languages is two chances to fix it wrong. The
browser side is a thin shell around that Rust (UI, copy, bindings) with no
protocol decision in it. Confidence comes from symmetry as well as from
browser walks: the browser crates' tests run natively over the driver's
fake seams (its `fakes` feature), and the native client drives the same
engine and protocol crates headlessly, so the browser-only remainder stays
small enough to walk by hand.

**The transport is pulled, not pushed.** The engine awaits each frame:
`sounding_core::Transport` (`crates/core/src/transport.rs`) is
`send(to, frame)` and `recv(from)`, adapted to polytune's `Channel` trait,
with no push callback anywhere (`protocol.md` §2). Polytune matches frames
by position, so the carrier must be strict FIFO per direction. Each relayed
frame travels in an `Envelope { seq, from, payload }`
(`crates/protocol-core`, a 9-byte header), and `MAX_FRAME_BYTES`
(`crates/protocol`, 256 KiB) leaves headroom over the largest measured
polytune frame, 142 892 bytes.

**The relay's room is a cache over the row.** Rooms live in relayd's RAM
only, and no protocol byte touches Postgres or a log. The session *state*
a room reflects is the `soundings` row; a room is rehydrated from it on the
first connection after a restart. A row still reading `RUNNING` with
neither slot connected is what a relay that died mid-attempt leaves behind.
If the Respondent had not yet announced its release, that attempt is spent,
the Sounding returns to `LOBBY`, and the clients retry. If it had, the row
says so (`output_released_attempt`), and the Sounding ends `PARTIAL`, never
a retry, on the first reconnection or at the TTL (`protocol.md` §7).
Per-party result acks live only in room RAM and are lost with it; an ack can
only follow a release, so losing one never turns into a retry either.

**The wasm module.** The app's wasm module links `crates/core` in as an
rlib; there is no separate engine bundle. The budget is 3 MB gzipped. An
engine-only build is 0.50 MB gzipped (1.40 MiB
raw wasm plus 19 KB of JS), garble compiler included; `wasm-opt -Oz` saves
about 3 KB more. The app's module, engine plus the Leptos UI, is about 1.2 MB
gzipped (wasm plus JS). Every wasm build needs
`RUSTFLAGS='--cfg getrandom_backend="wasm_js"'`, because
`sounding-protocol-core` draws PAKE entropy on both targets; the nix
builders set it, and a hand-run wasm build must too. The shell boundary is
two calls: confirm the channel, then run with the Bound, so the confirmed
channel exists as a value before any number is asked for.
