# The Sounding — Overview

**Name:** The Sounding (nautical: "taking a sounding" — probing depth without revealing anything; also idiomatic for discreetly testing someone's position).

**One-line pitch:** Two parties each enter a private number and learn exactly one bit — *is a deal possible?* — with the comparison computed cryptographically in their browsers, so not even the service can see either number.

Start here: this document gives the vision, the constraints we hold ourselves to, and the terms the other documents use. The full set of documents, with a suggested reading order, is listed in [README.md](README.md).

## Vision

Yao's Millionaires Problem (1982) has a practical consumer application that nobody has productized: *deal feasibility checks without anchoring*. A job candidate wants to know an employer can meet their minimum without stating it; an employer wants to know they can afford a candidate without revealing their ceiling. Freelancers vs. clients, buyers vs. sellers of anything with a reservation price — same shape. In negotiation theory this is asking "does a ZOPA (zone of possible agreement) exist?" without either side revealing their reservation price.

Trusted-server versions of this mechanic exist (Cybersettle, Smartsettle — enterprise blind bidding since the late 1990s) and human mediators do it by hand. **No live product does it cryptographically, client-side, self-serve, per-session.** The differentiator and the marketing message are the same sentence: *we cannot see your number.*

The underlying tech now exists as MIT-licensed open source (PSE's Ballpark demo is nearly this exact product as an unpolished demo; SINE's Polytune ships a browser-via-relay example). Our product is the layer that turns a crypto demo into a service people can trust and pay for: paid session creation with shareable links, a reliable relay, identity binding and replay protection, clear result semantics (including who saw what if a session aborts), an enforceable retention policy, and support.

## Hard constraints

1. **No blockchain. Ever.** No ledger, no tokens, no on-chain anything. Sessions are ephemeral by design.
2. **Ephemeral transactions.** Secrets never leave the browser in any decryptable form; server-side session artifacts are deleted on a short TTL (see [privacy.md](privacy.md)).
3. **No bespoke cryptographic primitives.** We reuse a maintained, MIT-licensed implementation of garbled circuits designed for malicious security (WRK17b; what we claim of it today is in [protocol.md](protocol.md) §3) for the comparison itself. The one protocol layer of our own is the channel around it: a SPAKE2 handshake on the check words, HKDF-derived keys, HMAC key confirmation and ChaCha20-Poly1305 framing (`crates/protocol-core/src/pake.rs`), composed from maintained crates. It is our own composition, and it is the first thing the external review is scoped to ([protocol.md](protocol.md) §8).
4. **Client-side, auditable crypto.** The comparison runs in the two browsers. The crypto core is Rust compiled to WASM (we prefer Rust for as much of the codebase as possible), open-sourced for audit, and built with Nix so anyone can rebuild what is served. Tying a served file to a commit (published builds, Subresource Integrity) is not in place yet; [README.md](../README.md) says what can and cannot be checked today.
5. **Paid, eventually.** The intended model is a fee to create a hosted Sounding. No money is charged yet: hosted Soundings spend credits we grant. Either way we never touch, escrow, or route the money being negotiated.

## Glossary — use these terms consistently

- **Sounding** — one paid comparison session between two parties. The unit of the product ("create a Sounding", "your Sounding expired"). Replaces vague words like round/transaction/negotiation.
- **Initiator** — the party who creates and pays for a Sounding, configures its semantics, and sends the invite link.
- **Respondent** — the party who joins via the invite link. Pays nothing.
- **Bound** — the private number a party enters. Exactly one of:
  - **Ceiling** — the most the buyer-side will pay.
  - **Floor** — the least the seller-side will accept.
- **Result bit** — the single bit output: `deal_possible = (ceiling >= floor)`. Nothing else is revealed — not the gap, not the direction beyond the bit itself, not either bound.
- **Check words** (in code: **the code**) — the short phrase, four generated words by default, that both parties confirm before anyone is asked for a number. It is the password of the PAKE handshake that authenticates the channel ([protocol.md](protocol.md) §6): carried in the invite link by default, spoken out of band when the creator chooses, and never sent to any server in any form. User-facing copy says "check words"; it never says "lobby" or any jargon name.
- **Relay** — our dumb store-and-forward WebSocket server that ferries opaque protocol messages between the two browsers. Untrusted for privacy; trusted only for liveness.
- **Outcome** — the terminal state of a Sounding: `COMPLETED` (both saw the result bit), `PARTIAL` (one side saw it, the other aborted/disconnected before acking), `ABANDONED` (Respondent never joined or a party quit before any output), `EXPIRED` (TTL hit).
- **ZOPA** — zone of possible agreement; the negotiation-theory term for what the result bit detects the existence of.

## Inherent limitations to be honest about (in-product, not buried)

- **The result bit itself is information.** Repeated Soundings against the same party enable binary search on their bound. Mitigation: surface this in UX copy, and make each Sounding cost money. There is no per-pair rate limit: the Respondent has no identity a pair could be keyed on, by design.
- **Nothing forces honest inputs.** A party can enter a fake bound. The protocol guarantees privacy of inputs and correctness of the computation on *whatever was entered* — it cannot make the entry sincere. Product copy must frame results as "based on what each side entered."
- **Unfair release is possible.** In any 2PC, one party necessarily can learn the output first and abort. We define `PARTIAL` as a first-class outcome and tell both parties exactly what happened (see [protocol.md](protocol.md) §7).

## Where this came from

Our starting point was github.com/DanielRamosAcosta/yao-millionare (Rust). Research verdict: it implements Yao's original 1982 RSA-based protocol, hardcoded to values 0–20, exponential in the value domain, inactive since 2021 — a teaching implementation, not a foundation to build on. The maintained ecosystem (Polytune, mpc-framework/Ballpark) is where we build. Full analysis in [protocol.md](protocol.md) §2.
