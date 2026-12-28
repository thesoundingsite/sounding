# Protocol Spec — Cryptographic Design

Audience: anyone checking the cryptographic claims, and contributors working on the crypto core or the transport. Product terms per [overview.md](overview.md). Research facts below were verified 2026-08-09 by inspecting the repos/registries cited.

## 1. The functionality

Two parties, each with a private unsigned integer Bound (a whole number in whatever unit the two of them agreed out of band — we collect no currency: currency and unit are the two parties' business, not ours, and we ask for neither and display neither; domain `1 .. 10^9` (`MIN_BOUND = 1`), fits u32; implement as u64 for headroom):

```
f(ceiling, floor) -> deal_possible : bool = (ceiling >= floor)
```

Both parties learn `deal_possible` and nothing else. This is Yao's Millionaires Problem, greater-than-or-equal variant. **Note:** the Socialist Millionaires Protocol (OTR) computes *equality only* — it cannot express `>=`. Any library advertising SMP is the wrong primitive. Greater-than requires a comparison circuit (garbled circuits / GMW) or bespoke additively-homomorphic protocols (DGK/Veugen — ruled out: no maintained Rust crates; the `paillier` crate is dead since 2018, and constraint #3 forbids bespoke protocol work).

## 2. Decision: what we build on

### Primary: Polytune + garble-lang (SINE Foundation) — pure Rust → WASM

- `polytune` (github.com/sine-fdn/polytune): Rust implementation of **WRK17b authenticated garbling — designed for malicious security** 2PC/MPC, with fully *distributed* preprocessing (no trusted dealer — verified: `mpc()` hardcodes `Preprocessor::Untrusted`). MIT. crates.io `0.2.0-alpha.6`. **We pin the `v0.2.0-alpha.6` release (2026-12-21) by the git `rev` its tag names, `6f0213d` (`crates/core/Cargo.toml`); the crates.io package is built from the same commit. It includes sine-fdn/polytune#614 and sine-fdn/polytune#615, which make a deviating party's corrupt garbled row, stray input mask or malformed message an error instead of a crash, and the fixes for GHSA-49vp-5r6p-c323 and GHSA-mvg7-qwxc-vjfp.** `mpc()` and the `Channel` trait are the same at `v0.2.0-alpha.5` and at the pinned release. Depends on `garble_lang 0.7.0-alpha.1`.
- `garble_lang` (github.com/sine-fdn/garble-lang): Rust-syntax circuit language; its canonical documented example is literally the millionaires problem. MIT. The whole comparison program, as the spec:

```rust
pub fn main(ceiling: u64, floor: u64) -> bool {
    ceiling >= floor
}
```

  Every client compiles in four circuits for this one function, each in two argument orders (§5), so eight files under `circuits/` (`ComparisonCircuit` in `crates/core`): the one-liner above (`circuits/compare.garble.rs`, 441 AND gates), the same over u32 (`compare_u32.garble.rs`), and a carry chain over each width (`carry_chain.garble.rs`, `carry_chain_u32.garble.rs`, one AND gate per bit). **Soundings run the 32-bit carry chain** (32 AND gates; ~182 KB per Sounding against ~1.1 MB for the one-liner). The choice is a constant of the build, not a setting and not on the wire, so both clients of one build agree. Each chain is proved equal to its one-liner for every input, and the 32-bit one-liner equal to the 64-bit one on every Bound below 2^32, by Berkeley ABC's equivalence checker (`crates/core/examples/prove_carry_chain.sh`). So the one-liners stay what an auditor reads, and moving back to one is a one-line change.

- **Ships a browser example close to our architecture:** `polytune/examples/wasm-http-channels/` compiles Polytune + Garble to wasm32 (wasm-bindgen) and relays messages through a bundled axum store-and-forward broker (`/session/{session}/send/{from}/{to}`, `/session/{session}/recv/{to}/{from}`). Fork this; replace HTTP polling with WebSockets. **A correction our first spike made — read this before touching it:** it runs *three* parties in a *single* browser tab on a salary-bucket benchmark circuit, so it is not the two-browser millionaires demo it may appear to be; and it **panics on load** on wasm32 (`std::time::Instant::now()` is unimplemented there — broken upstream since 2025-12-10 and still broken on `main`). Our one-line fix is `vendor/patches/0001-wasm32-instant-shim.patch`. The spike built the actual two-tab, two-party demo and verified it end to end; it was deleted from the tree once `crates/core` replaced it.
- **Transport is pull-based, not callback-based.** Polytune exposes a `Channel` trait with `async fn send_bytes_to(&self, party, data, phase)` and `async fn recv_bytes_from(&self, party, phase)`. The engine *awaits* a receive; we do not register a push callback. Frames are matched positionally (the `phase` argument is advisory and ignored by every upstream implementation), so the relay must be strict FIFO per direction. At most one receive is outstanding per peer at a time.
- Why primary: matches our Rust-maximal preference; single-language pure-Rust core = best audit story; malicious security; most actively maintained GC option; MIT. Our first spike confirmed correctness, size (0.65 MB gzipped) and latency (~1.9 s in-browser over HTTP polling on localhost).
- Known gaps we own: **party authentication** (README punts to mTLS/your-own-auth — we bind to session tokens, §6); alpha API churn; no external audit yet (budget one before general availability; §8); **pre-release dependency fragility** — upstream pins `aes =0.9.0-rc.2` whose rc dependencies are not semver-protected, so a fresh dependency resolution does not compile and our workspace `Cargo.lock` must be seeded from `vendor/polytune/Cargo.lock`.

### Reference / fallback: PSE `mpc-framework` + `emp-wasm-engine` + Ballpark

- github.com/privacy-ethereum/mpc-framework (TS, MIT) with `emp-wasm-engine` (maliciously secure authenticated garbling; a C++→WASM port of emp-toolkit's ag2pc; port unaudited, author flags OpenSSL→mbedtls/AES rewrites as needing review) and `summon-ts` for circuits.
- **Ballpark** (github.com/privacy-scaling-explorations/ballpark, mpc.pse.dev/apps/ballpark, MIT) is a working browser-to-browser compensation-comparison demo on this stack — near our product.
- Use for: UX reference (their "about the same" threshold band is a good v2 feature), a fast de-risking demo, and a fallback engine if Polytune's alpha churn bites. Its transport abstraction (`send(to,msg)` callback) confirms a WebSocket relay drops in cleanly.
- Not primary because: crypto core is a C++ port in a TS shell (weaker audit/Rust-preference fit), effectively one maintainer.

### Ruled out (with reasons)

- **DanielRamosAcosta/yao-millionare** (our original starting point): Yao's 1982 RSA protocol, domain hardcoded 0–20, exponential in value domain, textbook RSA, inactive since 2021-11.
- **mpz** (PSE/TLSNotary): active, pure Rust, proven in-browser via tlsn-wasm — but README: "not intended for general public use… should not be used in production"; not on crates.io; ergonomic layer semi-honest and stale.
- **swanky/fancy-garbling**: self-declared research-only, README carries a known-vulnerability warning for fancy-garbling; no WASM story.
- **emp-toolkit native**: C++, AES-NI/SSE intrinsics, no official WASM.
- **tfhe-rs** (Zama): WASM API cannot *compute* in-browser (keygen/enc/dec only), so `>=` would run server-side ⇒ buyer+server collusion decrypts the seller's value — strictly weaker model; plus BSD-3-Clause-Clear with **commercial patent license required**. Wrong on trust, wrong on license.
- **Anything blockchain-adjacent**: hard product constraint — no chains, no tokens, ephemeral sessions. (PSE is an Ethereum-ecosystem org but these libraries are chain-free; we use the code, not an ecosystem.)

## 3. Threat model

| Actor | Capability | Guarantee |
|---|---|---|
| Counterparty (malicious) | Deviates arbitrarily from protocol | WRK17b is designed to keep your Bound private and the bit correct against active deviation, but we claim neither yet: the engine is not yet hardened against a counterparty running modified code, so one may be able to make your answer wrong or learn about your Bound. Short of that, the worst case is an abort: a retry before the Respondent releases its output, `PARTIAL` after (§7), so an abort never buys a second comparison |
| Our relay/server (honest-but-curious) | Reads every relayed byte, all metadata | Learns nothing about either Bound or the result bit (protocol messages are opaque; result never transits the relay in the clear — it is computed inside each client) |
| Our relay (malicious) | Drops/reorders/injects; attempts MITM by playing both sides | Cannot learn Bounds. Can deny service. MITM = it substitutes itself as the counterparty — this requires **guessing the parties' code online**, once per handshake, each failure visible and capped client-side (§6). Frames are AEAD-sealed under the code-derived key, so it cannot reorder or replay them either. Residual: it still sees all metadata, and in the default flow it would win if it could also read the channel the invite link travelled on |
| Network attacker | Standard | TLS 1.3 to relay; protocol messages additionally have their own integrity from the 2PC |
| Repeat-query attacker | Runs many Soundings vs. same victim | Out of crypto scope; product mitigation: the per-Sounding fee (see [product.md](product.md)); no per-pair limit, since the Respondent has no identity to pair on |

Non-goals: input sincerity (garbage in, garbage out); fair simultaneous output release (§7); resistance to the parties colluding (there's nothing to protect if they share numbers voluntarily).

## 4. Protocol flow (Polytune path)

```
1. Session setup   Both clients fetch WASM bundle (no SRI yet, §6) + circuit
                   (garble_lang source compiled at build time; circuit hash
                   pinned in the client, not fetched dynamically).
2. Join & bind     Each client authenticates to relay via session token
                   (Initiator key / Respondent join-secret). Relay assigns
                   party indices {0,1} deterministically (Initiator=0).
2b. Handshake      SPAKE2 over the shared code + key confirmation (§6), in
                   the attempt's first two frames. Every frame from here on
                   is AEAD-sealed. A failure here ends the attempt before
                   step 3 — no Bound has been near the engine.
3. Preprocessing   WRK17b distributed preprocessing (correlated randomness,
                   authenticated triples) — the chatty *and* bulky phase;
                   ~35 sequential round-trips per party carrying ~1.1 MB
                   in total (measured on our first spike).
4. Input & eval    Each party feeds its Bound into the garbled evaluation.
5. Output          Both parties obtain deal_possible locally.
6. Ack             Each client sends result-ack (an HMAC over session id +
                   attempt + transcript hash, keyed by its session token) →
                   outcome COMPLETED when both acks recorded.
```

The relay verifies that HMAC with the raw token the slot authenticated with, which it keeps in room RAM for the life of the connection and never writes down (Postgres stores token *hashes* only, [privacy.md](privacy.md) §1). It does not recompute the transcript itself — it never hashes frames — but it does compare the two parties' acked transcript hashes against each other, and says so in its log if they differ. The parties' own SAS is the check that carries weight; the relay is the actor that check exists to catch.

Performance expectation: wall-clock is dominated by relay round-trips. Budget: complete protocol < 3 s on residential broadband, < 10 s on mobile.

**Measured on our first spike**, correcting the earlier guess that the messages are small. These figures are for the original 441-AND circuit (`compare.garble.rs`); the 32-bit carry chain Soundings now run (§1) has 32 AND gates, ~182 KB per Sounding and no frame over ~14 KB, with the same frame count:

| Quantity | Measured |
|---|---|
| Circuit size | 441 AND ops, 1 076 instructions, `input_regs [64, 64]` (not "tens of AND gates") |
| Compile time (garble_lang) | 0.5 ms |
| Protocol time, in-process channel | 53–64 ms — the cryptography is effectively free |
| Round trips per party | 34 sends / 35 receives |
| Bytes per Sounding | ~1.1 MB total; 628 KB in the heavier direction |
| Largest single frame | 142 892 B (`preprocessed gates`) |
| Real browser, two tabs, HTTP polling, localhost | **~1.9 s** |
| Real browser, two tabs, **our WebSocket relay**, localhost | **p50 0.50 s / p95 0.55 s** over 20 runs |

Projection from those figures: ~1.5–2 s on broadband, ~4–5 s on mobile — inside both budgets, but with no headroom to waste on a chatty relay protocol. If a future circuit or engine change breaks the budget, consider batching messages relay-side.

## 5. Encoding the bound

- UI accepts a whole number, validates `1 ..= 1_000_000_000`. No currency or unit is chosen or shown — currency and unit are the two parties' business, not ours: we ask for neither and display neither, so both sides enter whole numbers in whatever they already agreed out of band.
- Client maps to u64 verbatim (no scaling in v1; fractional units are out of scope — whole numbers in whatever unit the parties share). The circuit Soundings run takes u32 inputs; every compiled-in circuit holds the whole `1 ..= 10^9` domain, which a test enforces, and the engine refuses a wider Bound before sending anything.
- Both circuit inputs are the same width (u32 for the default circuit); the circuit is symmetric and public, compiled into the bundle at build time. Publishing the circuit is required for auditability: both parties must know *what function* is being computed.

### Role → party → circuit input

The Initiator picks their own role at creation (`I have a ceiling` / `I have a floor`, [product.md](product.md) §2), but **party indices never move**: Initiator = party 0 = evaluator, Respondent = party 1 (§4 above, and §7 below depends on it). polytune ties circuit input slot *i* to party *i*, so a floor-holding Initiator cannot simply be handed the "floor" slot of `main(ceiling, floor)`.

Decision: **two pinned circuit variants**, selected by the Initiator's role.

| Initiator's role | Circuit | Party 0 (Initiator) supplies | Party 1 (Respondent) supplies |
|---|---|---|---|
| `ceiling` | `circuits/carry_chain_u32.garble.rs` — `main(ceiling, floor)` | Ceiling | Floor |
| `floor` | `circuits/carry_chain_u32_floor_first.garble.rs` — `main(floor, ceiling)` | Floor | Ceiling |

Both compute `deal_possible = ceiling >= floor`; they differ only in argument order. (These are the circuits Soundings run; every other comparison circuit, the one-liners included, comes in the same two orders.) Both are compiled into the bundle and published, so either way a party can read the exact function being computed — which the rejected alternative (one circuit plus an input transform applied inside `crates/core`) would have obscured behind arithmetic a reviewer has to verify. `sounding_protocol::CircuitVariant` is the one place the mapping lives.

Consequence worth stating plainly: the relay tells each client its role in `Welcome`, so a malicious relay could lie about it. A client must never infer its role from anything else, and the clients hold the relay to it:

- **The role is pinned.** A client holds the role the first `Welcome` of the Sounding names, across reconnects and retried attempts, and a later `Welcome` naming the other role ends its session (the browser's error screen; a native client stops retrying). Without the pin, a relay could start both sides on swapped roles, which agree with each other and so pass the circuit check (§6), then send the true roles while a step's screen is up: both screens would show the right role while the engine computed the inverted comparison.
- **The Initiator knows its own.** The browser keeps the role chosen on the create form through checkout (in the pending-setup record across sign-in, [privacy.md](privacy.md) §1) into the session, and the house client has its configured role; the first `Welcome` must name that role, or the session ends before any frame. A pending record written before the role was kept carries none, and that session falls back to the pin alone.
- **A lie told only to the Respondent** leaves the two sides on different circuit variants, and the circuit check (§6) ends the attempt. The Respondent also sees its role on the consent screen before entering anything.

## 6. Session binding & anti-MITM

- **Capability tokens:** Initiator gets `creator_key`; the invite URL carries `join_secret` in the **fragment** (`#…`, never hits server logs). Both are 128-bit random and bind **one slot while that slot is live**: a second *concurrent* WebSocket auth with the same token is rejected (`slot_taken`), but once a connection is gone the same token re-authenticates and resumes. This is deliberate, not a loosening for convenience — it is the resumable client token of [product.md](product.md) §4, and it is what lets both parties recover after a dropped connection or a relay restart ([product.md](product.md) §3's three-attempt retry, which must survive a relay killed with `kill -9`). A token that bound permanently would turn every network blip into a dead Sounding. What it costs: someone who steals a link can take the Respondent slot whenever the real Respondent is offline. The link is the capability either way, so this widens an existing exposure rather than creating one; the consent screen and the outcome record are what make a hijack visible.
- **The code and the PAKE.** Before a Sounding runs, the two parties share a short **code** — a phrase, four words by default. It is the password of a SPAKE2 exchange run in the first two frames of every attempt, and its output keys an AEAD that wraps every engine frame end to end. Matching codes therefore pin the whole attempt to that counterparty; mismatched codes fail key confirmation **before any Bound reaches the engine**. Implementation and frozen vectors: `sounding_protocol::pake`.

  ```text
  seq 0   SPAKE2 message      Initiator = side A, Respondent = side B
  seq 1   key confirmation    HMAC over an HKDF-derived per-direction key
  seq 2   circuit check       sealed: SHA-256 of the compiled circuit
  seq 3+  engine frames       ChaCha20-Poly1305, key per direction, seq as
                              nonce and in the associated data (seq 2 too)
  ```

  **The circuit check (seq 2).** Each client compiles its own circuit, and two sides on different circuits do not fail: polytune on each waits for frames the other never sends, and the Sounding hangs. So the first sealed frame each way is `SHA-256("sounding/circuit-check/v1" ‖ compiled gate list)` (`sounding_protocol::circuit_check`); a client that reads a different one ends the attempt with its own error, "this page is out of date". It is neither a deviation nor a wrong code, so the code lockout never counts it. Sealed, so the relay can neither read nor forge it. A client from before the check reads the new client's check frame as polytune's first frame and fails; the new client reads the old one's polytune frame as a check and reports the mismatch.

  The key schedule is HKDF-SHA-256 over SPAKE2's output, domain-separated per
  direction and per purpose, with the Sounding id and the **attempt number** in
  every `info` — so a frame cannot be replayed into another attempt or another
  Sounding, and a retry is a completely fresh channel. The password is the code
  box's contents normalized: trimmed, inner whitespace collapsed, lowercased,
  NFC. The relay sees ciphertext where it used to see polytune frames, and its
  transcript-hash comparison hashes ciphertexts, so nothing on the relay side
  changes.

  **What this does to the threat model.** A malicious relay's MITM (row 3 of
  §3) no longer merely becomes *detectable after the fact*; it becomes a live
  online guessing game it has to win before either party has entered anything.
  Each attempted splice costs one guess at the code, and the client — not
  the relay — caps the number of them, counting every handshake that ended
  without a confirmed channel after its own confirmation tag went out (a
  relay could test a guess against that tag offline and then simply not
  answer, so a wrong tag is not the only way a guess is spent): **one budget, `PAKE_MAX_FAILURES_PER_SOUNDING = 10`,
  counted across the whole Sounding**, then the client hard-locks it and says
  plainly that someone may be guessing. The cap must be client-side, because
  the relay is precisely the party it exists to defend against; relayd's own
  tolerance is a courtesy to honest users who mistype, never the security
  argument. A 4-word code is 32 bits, so ten guesses is ~1 in 429 million.

  There used to be a second, per-attempt cap of 3 beside it. It is **deleted**,
  not retired. It was keyed to the engine attempt number, which a
  browser's same-socket retry never advances, so three mutual mistypes on one
  socket could strand both tabs with no retry control and no way out.
  One budget cannot compose with itself wrongly.
  Until it is spent, a retry is always offered; when it is spent, the lock is
  the only screen. The number is what a human sees, so it is enforced where a
  human is: in the client's memory and `sessionStorage`, which the code itself
  never touches ([privacy.md](privacy.md) §1).

  **What a client tells the relay, and why.** Confirmation has two outcomes and
  the client volunteers both: `handshake_failed` when key confirmation fails
  (below) and `confirmed` when it succeeds — `{"type":"confirmed","attempt":N}`,
  the attempt and nothing else, counted into
  `sounding_handshake_confirms_total`. The relay cannot work either out for
  itself: envelope `seq` is the *socket's* numbering and does not restart on a
  same-socket retry, so retried handshake frames are indistinguishable from
  engine frames on the wire. Both messages are unverifiable by construction —
  they carry no evidence, and never the code, a digest of it, or how close a
  human is to their lockout — so both are operational signal and a lower bound
  on the truth, never a security mechanism. No peer ever sees a `confirmed`: a
  party's own confirmation resolving already proves the counterparty
  participated with matching words. The relay acts on a `confirmed` in one way
  only: confirmation is mutual, so once one party has confirmed an attempt, the
  *other* party's `handshake_failed` for it is not believed and buys no free
  return to the `LOBBY`.

  **What the relay does about a failed handshake, exactly.** A client whose key
  confirmation failed sends `handshake_failed` (carrying the attempt and
  nothing else) immediately before it closes. relayd then returns the pair to
  the `LOBBY` *without* spending one of the three metered attempts — the
  `handshake_retry` arrow added to the lifecycle state machine ([product.md](product.md)
  §3) — so a retyped code resumes the **same** attempt, with fresh ephemerals
  and therefore a completely fresh channel. It absorbs
  `PAKE_MAX_FAILURES_PER_SOUNDING` of these **per room and per room only** —
  the per-attempt dimension is gone with the client cap it mirrored; past it,
  the same disconnect spends an attempt like any other, and a disconnect that
  says nothing is handled exactly as any disconnect always was. A report naming any attempt
  but the running one buys nothing.

  **Two client shapes, and only one of them reaches that machinery.** The
  headless client reports and closes, which is the sequence above. The browser
  shell reports and *stays*, re-running the handshake over the same connection
  with fresh ephemerals: the socket's envelope numbering keeps running across
  the retry while the attempt's own numbering, its transcript and its AEAD all
  restart at zero, and the relay — which has never inspected a sequence number
  — carries the second handshake exactly as it carried the first. No attempt is
  spent, for a different reason and by a different route than the
  `handshake_retry` arrow: the room never left `RUNNING`, so there was nothing
  to spend. The consequence worth holding on to is that relayd's tolerance, its
  `handshake_retry` transitions and its lockout counter are all driven by the
  *disconnecting* shape, so **a browser that guesses its way to the client's
  hard lock moves none of them**: ten mutual mismatches on one pair of live
  sockets leave the room in `RUNNING` on attempt 1, spend none of the room's
  tolerance, and emit no lockout at all (measured).
  What an operator does see is `sounding_handshake_failures_total`, and it
  counts *per typo per party*, not per socket: the report is forgotten the
  moment binary frames flow again, and a same-socket retry's own handshake
  frames are exactly that, so each retype is counted afresh. Neither number was
  ever the security argument; the client-side cap is.

  **A one-sided reconnect restarts the envelope numbering.** Envelope `seq`
  belongs to the connection, so when one party's socket dies and the other's
  survives, both directions of that pair restart at 0 — the survivor learns of
  it from `peer_joined`, which the relay sends before it can forward anything
  from the new connection. This is the seam a socket drop between the two steps
  runs through, and getting it wrong hangs both sides silently rather than
  loudly.

  Three things the relay deliberately does *not* do. It does not **verify** the
  claim — it cannot, it has never seen the code, and the message carries no
  evidence by construction. It does not **persist** the count: it is RAM only,
  per room liveness, like the raw capability token, so a relay restart or an
  idle room's GC starts the tolerance over. And it does not **refuse** a
  Sounding at the per-Sounding threshold; it stops being generous, emits
  `sounding_handshake_lockouts_total`, and leaves the hard lock to the client,
  which is the only party that can enforce one against a hostile relay. None of
  this is a security mechanism, and the numbers relayd holds are a lower bound
  on the truth, by design.

  **The honest limitation, which belongs in the product copy verbatim.** In the
  default flow the code rides the invite link's URL fragment, which no browser
  sends to any server. That defeats *us*. It does not defeat anyone who can
  read the channel the link travelled on — a mail provider, a workspace admin,
  a forwarded message. Only a code conveyed out of band (spoken, or agreed on a
  call) restores that separation, which is why the product offers a spoken mode
  and why a self-invented code is deliberately *refused* a place in the link
  rather than escaped into it. No "nobody can intercept this" and no
  "even we can't sit in the middle" copy ships before the external review (§8)
  has looked at the PAKE-around-polytune composition.

- **Transcript SAS:** after protocol completion both clients derive a short auth string — 4 words from a fixed 256-word list (`sounding_protocol::SAS_WORDS`, hash-pinned so it can never change quietly), over a hash of the full message transcript — and display it beside the result. The transcript is hashed per direction in sequence order and then combined, so both parties get the same 32 bytes without agreeing on an interleaving. **It is a consistency check and an audit artefact, not the load-bearing anti-MITM defence** — that job belongs to the code and the PAKE above, which does it before the Bounds rather than after. Copy: "Result fingerprint: these words should match the ones on the other person's screen. If they don't, you didn't both see the same comparison, so don't rely on this answer." The ordering problem this resolves was exactly that an earlier design's lobby nonce could only produce words *after* both Bounds had been submitted, so a mismatch gave a human nothing they could still act on. The code gives them the check before they type anything; the words at the end confirm what they took part in. The lobby SAS, `Sas::for_lobby` and `lobby_binding` are retired.
- **Code integrity (goal, not yet met):** WASM + JS served with Subresource Integrity, built by this repository's public CI and published beside the commit they came from, so a third party can verify the served bundle matches it; a "Verify this build" page with the hashes. **Today:** the bundle builds with Nix from this repository (README.md), but the served files carry no SRI and the site does not publish which commit it runs, so the comparison cannot yet be completed from outside.

## 7. Output fairness (the `PARTIAL` outcome)

In any 2PC one party can learn the output and abort before the other learns it. WRK17-family protocols do not provide fair release. We handle this at the product layer, honestly:

- **The Initiator is always the evaluator, and therefore always the party who could learn the bit and vanish.** That asymmetry is a fixed property of the product, not a per-Sounding accident: it does not follow the `ceiling`/`floor` role (§5), because party indices are pinned and the circuit variant moves instead. The party exposed to `PARTIAL` is the Respondent — the one who paid nothing and was invited by a stranger. This is the right way round (the Initiator paid, and griefing your own Sounding costs you money), but it must be said out loud rather than discovered.
- The evaluator-role client is instructed to transmit the output-opening message *before* rendering the result locally (narrows, doesn't close, the window). **Confirmed on our first spike:** in Polytune's `output()` phase the evaluator (`p_eval`, our Initiator) sends the `lambda` message the contributor needs *inside* `mpc()`, before it returns — so this ordering comes for free and we must not add transport buffering that defeats it.
- **The Respondent says when it releases.** Just before it sends its
  output-wire shares (polytune's `"output wire shares"` frame, the one that
  lets the evaluator open the bit), the Respondent's client sends
  `{"type":"output_released","attempt":N}` on the same socket, the attempt and
  nothing else. relayd reads a socket's text and binary messages in one
  ordered loop and writes the release to the `soundings` row
  (`output_released_attempt`) before it reads, and so forwards, the frame.
  If that write fails, the room keeps the release in memory anyway; only a
  relay restart before the drop would then lose it.
  From then on the Initiator may hold the result, so a run that dies without
  an ack ends `PARTIAL` (`dropped_after_release`), never `retry` or
  `handshake_retry`, and the same after a relay restart and at the TTL. The
  other side hears `peer_left` and `PARTIAL` as soon as the relay sees the
  drop. The relay cannot verify the claim and does not need to: a Respondent
  that sends it early only ends its own Sounding sooner. Independently, each
  client refuses any further attempt in that Sounding once it has released
  (`sounding_core::release`): the Respondent at its output-wire shares, the
  Initiator at its `lambda`, the frame that lets the Respondent open the
  result. Only the Respondent's release is announced to the relay. The
  refusal needs no trust in the relay within one browser tab; the browser
  keeps it in that tab's `sessionStorage`, so a new tab starts without it,
  and across tabs the relay's `PARTIAL` is what stops a second comparison.
- A side that computed the result keeps it: a connection that fails while
  it waits for the relay's `COMPLETED` ends with the answer shown, never a
  retry.
- After a side has released, whatever ends its attempt without its result
  (`PARTIAL`, a deviation, a fatal error) is shown as what it is for that
  side: the other side may have the answer. No screen after a release says
  that nobody has it.
- Missing ack after grace period (30 s) ⇒ outcome `PARTIAL`; the unacked side is told plainly that the other side may have seen the result. `PARTIAL` is final: no rerun is offered, because the Initiator could change its own number and run again, and each run would show it one more yes/no about the Respondent's number.
- Never claim "simultaneous reveal" in marketing. Claim: "if the other side bails at the last instant, we tell you exactly what they may have learned."

## 8. Auditability requirements (binding on the code)

- All crypto-touching code in a public repo under MIT/Apache-2.0, pinning Polytune by git commit, with a `SECURITY.md` mapping our claims to library guarantees. `SECURITY.md` exists and says where to report a vulnerability (security@thesounding.site); the mapping of claims to library guarantees in it is not written yet.
- The client must be buildable by a third party into a byte-identical bundle (pin toolchain; document `wasm-bindgen`/rustc versions).
- No analytics, no third-party JS, on any page where a Bound can be entered.
- External security review before charging money is a launch gate (it has not happened yet, and no money is charged), scoped to: our session/binding layer, our fork diff vs. upstream Polytune, and the serving/integrity path — not a re-audit of WRK17b itself.
