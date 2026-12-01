# Design decisions and risks

The choices behind the paid service's server side, and the risks they were
made against. The components themselves are [architecture.md](architecture.md);
the free tier, which has no server of ours in the data path, is
[free-tier.md](free-tier.md).

## Key decisions

- **One server process for the Sounding (`relayd`), a second for accounts
  (`accountingd`).** Session API, relay and the settlement seam live in one
  process: a product with two people per session does not need
  microservices. The one split worth making is accounts, and not for
  scale: everything about *who a user is* belongs somewhere relayd cannot
  reach, so that boundary is a process, a database and a database role,
  not a module boundary anyone has to be trusted to respect.
- **Relay semantics.** One room per Sounding, exactly two authenticated
  slots, a FIFO queue per direction with sequence numbers, at-least-once
  delivery with de-duplication in the client. The envelope
  (`{seq, from, payload}`) is owned by `crates/protocol`. Strict FIFO per
  direction is a correctness requirement, not a nicety: the engine matches
  frames by position ([protocol.md](protocol.md) §2). Each direction
  buffers at most 4 MB (`MAX_BUFFERED_BYTES_PER_DIRECTION`); the heavier
  direction of a real run measures about 628 KB, with a largest single
  frame of about 143 KB, so a much smaller cap would kill every Sounding.
  Overflow ends the session as `ABANDONED`; nothing spills to disk.
- **Relay state lives in memory only.** Rooms are in RAM. No protocol byte
  touches the database or a log; that is a retention guarantee
  ([privacy.md](privacy.md)), not an optimisation. The room is a cache over
  the Sounding's database row, rebuilt on the first connection after a
  restart: a row still reading `RUNNING` with neither party connected is
  what a relay that died mid-attempt leaves behind, so that attempt is
  spent and the Sounding returns to `LOBBY`. Acknowledgements of the
  result live only in room memory, so a relay that dies between the first
  and second acknowledgement loses the first and both parties retry. That
  is the cost of not writing acknowledgement state down.
- **The database holds hashes and states, and no free text.** Soundings
  and outcomes, with token *hashes* only (creator key, join secret). There is no free-text column at all, which is stronger than
  encrypting one: what is never collected needs no key, no rotation and no
  "trust us, it's encrypted". The attempt counter lives in the database,
  not in relay memory, so a relay restart cannot hand a client a fourth
  attempt.
- **The relay is the only transport for paid Soundings.** Every frame of a
  paid attempt crosses relayd's relay channel whole, under the published
  `MAX_FRAME_BYTES` limit (256 KB). No client negotiates a transport, and
  relayd serves no signaling and no TURN credentials. Neither party ever
  learns the other's network address. [explored.md](explored.md) records
  the WebRTC transport this replaced; the free tier uses direct WebRTC
  ([free-tier.md](free-tier.md)).
- **Accounts live outside relayd.** The Initiator has an account (an email
  address validated by magic link, a bearer session and a balance of
  credits) and all of it lives in `accountingd`, built so that relayd
  cannot see it. The Respondent has no account and never will; joining
  needs nothing but the link.
- **Spending a credit has a fixed failure order.** In one transaction,
  accounting locks the user, checks the balance and records the spend (a
  uniqueness constraint on the Sounding makes a retry collide safely),
  then asks relayd to settle. A definite refusal records a reversal; an
  ambiguous answer (a timeout, a server error) leaves the spend standing
  and the client retries the same call, which finds its own spend and
  tries again. Ambiguity always resolves toward not charging twice. The
  one case this cannot resolve, a Sounding that expired between the spend
  and the retry, costs one credit and is reversed by hand.

## Risks and mitigations

| Risk | Mitigation |
|---|---|
| The engine (Polytune) is alpha software and its API moves | Pinned to one upstream commit by git `rev` (`crates/core/Cargo.toml`), behind our own `crates/core` API so churn stays in one crate. Every lock movement is a deliberate, named change, never a wholesale `cargo update`. |
| The protocol is too chatty through a relay on mobile | Measured before anything was built on it ([architecture.md](architecture.md)); the fallback would be a different engine behind the same `core` API, or batching in the relay. |
| The wasm bundle is too big for phones | Measured: 0.50 MB gzipped against a 3 MB budget ([architecture.md](architecture.md)). |
| The engine's upstream is a single maintainer | MIT licence; the pinned tag can be maintained indefinitely, and a two-party comparison protocol does not rot. |
| relayd as a denial-of-service target | A join needs a paid Sounding; a global cap on concurrent WebSocket connections (2000 by default); the service is cheap to run as many instances. Per-IP limits on connections, creates and requests answer `rate_limited` (the limits live in relayd, which is not in this tree). |
