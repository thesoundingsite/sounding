# The Sounding Signaling API — peer-to-peer transport specification

> **The record of a retired contract.** This is the WebRTC signaling
> contract the paid service used before it went relay-only in November
> 2026. Every paid Sounding now runs over relayd's WebSocket relay: relayd
> serves no signaling channel and no TURN credentials, and the contract
> carries neither `/signal`, `/turn-credentials` nor `signal-schema.json`.
> The document is kept below as the record of what was built; why the
> paid service left WebRTC is in [explored.md](explored.md). The free
> tier's signaling, over DERP, is a different design, described in
> [free-tier.md](free-tier.md).

Status: **retired** (written as a draft in August 2026). Everything below is
in the voice it was written in, describing a surface that no longer
exists: the WebRTC signaling of the Sounding service (the message
vocabulary, the negotiation protocol, the TURN credential endpoint, and
what the service could and could not observe on each transport). Where it
says "ships", "is pinned" or "the contract carries", read "did": its
machine-readable companion, `contract/signal-schema.json`, and the
signaling parts of `contract/openapi.json` were removed with it, and no test
pins its shapes today.

## 1. Purpose

A Sounding runs a two-party cryptographic comparison between two browsers.
The service's role in that comparison is deliberately small: it introduces
the two parties and moves bytes between them. Today those bytes cross a
WebSocket relay — opaque, end-to-end protected, unreadable by the service,
but still *carried* by it.

This specification is the next reduction: the two browsers negotiate a
direct peer-to-peer connection (a WebRTC data channel), and the service's
part shrinks to **signaling** — relaying the small, schema-validated
negotiation messages the browsers need to find each other. The endgame,
described in §8, is an API with **no data-bearing endpoint at all**: a
reader of the published schema can verify that no endpoint and no channel
message accepts the parties' protocol traffic, rather than taking the
service's word that it does not look.

Peer-to-peer connectivity fails for a minority of network pairs. For those,
the fallback is a TURN relay (§6) — a standard, dumb UDP relay that
forwards encrypted packets and is blind to their content by construction —
and, while the transition is under way, the existing WebSocket relay (§7).

## 2. The two transports

A Sounding's protocol frames travel over exactly one of:

- **`rtc`** — a single ordered, reliable WebRTC data channel between the
  two browsers, negotiated through the signaling channel. The frames, their
  framing, and their end-to-end protection are identical to the relay
  path's; only the pipe changes. Whether the channel runs direct or through
  a TURN relay is invisible at this layer.
- **`ws_relay`** — the service's WebSocket relay, exactly as it works
  today.

The transport is chosen **once per protocol attempt, before any frame
flows**, by explicit agreement between the two parties (§5). There is no
mid-attempt migration: a chosen transport that dies mid-run ends the
attempt the same way a dropped relay connection does today, and the
session's existing reconnect-and-retry rules take over.

A deployment with WebRTC disabled — the default while this surface is new —
serves neither the signaling channel nor the credential endpoint, and
behaves byte-for-byte as it did before this specification existed.

A Sounding its Initiator created **relay-only** (`relay_only` on the create
request, echoed in the relay channel's `welcome`) has no signaling channel:
the service refuses it for that Sounding exactly as a WebRTC-disabled
deployment refuses it for every Sounding, and a client takes the choice from
the `welcome` — like its role, and from nothing else — so neither party ever
solicits or sends a candidate. It is the Initiator's opt-out of the one
thing §7 says the direct channel necessarily reveals to the other party:
a network address. Every attempt of such a Sounding runs on `ws_relay`.

## 3. Authentication

The signaling surface authenticates exactly as the rest of the API does:

- Every capability is a bearer token — the Initiator's creator key or the
  Respondent's join secret. Tokens travel in the `Authorization: Bearer`
  header on REST endpoints and in the first WebSocket message on channels.
  **Never in a query string**, which would copy them into access logs; the
  published API declares no query parameters anywhere, and a test refuses
  the first endpoint that would introduce one.
- A token binds its party's slot while a connection holds it
  (single-bind-while-live): a second concurrent connection presenting the
  same token is refused, and a token whose connection died re-authenticates
  and resumes.
- The signaling channel grants nothing the relay channel does not: the same
  two tokens, the same two slots, the same refusals.

## 4. The signaling channel

`GET /api/soundings/{sounding_id}/signal` upgrades to a WebSocket. The
channel carries **JSON text frames only**; a binary frame is a protocol
violation and closes the connection. Every frame is an instance of the
closed vocabulary in `contract/signal-schema.json` — there is no message
variant that can carry a protocol frame, an attachment, or any other opaque
payload, and a frame over 64 KiB is refused. That closed vocabulary is the
checkable core of this document's claims.

The handshake mirrors the relay channel's. The first client message MUST
be:

```json
{"type":"hello","token":"…"}
```

The server answers with a welcome, or with an error and a close:

```json
{"type":"welcome","party":"initiator","state":"LOBBY","peer_present":false,"attempt":1}
```

`party` is which slot the token bound; `peer_present` is whether the other
party is currently connected **to the signaling channel**; `attempt` is the
session's current protocol attempt. The session's state machine is not
driven from here: connecting to signaling changes nothing about the
Sounding's lifecycle, which remains the relay channel's and the REST
surface's business.

Presence messages bracket the peer's signaling connection:

```json
{"type":"peer_joined"}
{"type":"peer_left"}
```

`peer_joined` always announces a **new** connection. Any negotiation in
flight with the peer's previous connection is dead on arrival of this
message: discard it and, if a negotiation is still wanted, start a fresh
one.

Everything else a client sends is a negotiation message for the peer:

```json
{"type":"signal","payload":{…}}
```

The server validates the frame against the schema, enforces the size cap,
and fans the payload out to the other party verbatim, stamped with the
sender's slot:

```json
{"type":"signal","from":"respondent","payload":{…}}
```

The server never parses a payload beyond that validation. In particular it
never interprets session descriptions or ICE candidates — which contain
network addresses, and are therefore treated with the relay path's payload
discipline: **relayed, never logged, never stored** (§7).

### The negotiation payloads

Six payload shapes exist; the schema admits no others.

```json
{"type":"offer","sdp":"…"}
{"type":"answer","sdp":"…"}
{"type":"candidate","candidate":"…","sdp_mid":"0","sdp_m_line_index":0}
{"type":"end_of_candidates"}
{"type":"transport_commit","attempt":1,"transport":"rtc"}
{"type":"transport_report","attempt":1,"path":"direct"}
```

- **`offer` / `answer`** carry session descriptions. The **Initiator is
  always the offerer** — the fixed role asymmetry the session already has,
  reused so the two sides can never collide in symmetric roles.
- **`candidate`** carries one trickled ICE candidate in the shape the
  browser API produces. The nullable fields are present-as-null rather than
  absent, so there is exactly one wire shape.
- **`end_of_candidates`** says candidate gathering finished (the browser's
  null-candidate event), stated explicitly so the peer need not infer it.
- **`transport_commit`** is the agreement protocol's verdict message, §5.
  `transport` is `"rtc"` or `"ws_relay"` and nothing else.
- **`transport_report`** is the volunteered observability message, sent
  after an attempt agreed on `rtc` (§5). `path` is `"direct"` or `"turn"`
  and nothing else: which way the sender's selected ICE candidate pair
  actually flows, as only the sender can see. It plays no part in the
  agreement, and a missing, late or wrong report changes nothing about the
  session — see §7 for what the service does with it.

## 5. Transport agreement

The failure this protocol exists to prevent is the one-sided downgrade: one
browser concluding "peer-to-peer failed, use the relay" while the other
waits on the data channel — a split brain that hangs the session. The rule
set below makes the transport decision a pure function of messages both
sides hold.

1. **Window.** When a party intends to run protocol attempt *N* over
   WebRTC, it connects to the signaling channel and opens a bounded
   negotiation window (recommended: 10 seconds from the moment both
   parties are present on the channel). Within the window it drives the
   offer/answer/candidate exchange and watches its end of the data channel.
2. **One commit each.** Each party sends **exactly one**
   `transport_commit` for attempt *N*, no later than the end of its
   window. The verdict is `rtc` only if the party's data channel is open
   and usable at commit time; a window that expires without an open
   channel, a construction failure, or any local policy that rules WebRTC
   out all commit `ws_relay`. A party unable to attempt WebRTC at all
   simply never negotiates — see rule 5.
3. **The agreement rule.** The transport for attempt *N* is `rtc` **if and
   only if both commits for attempt *N* say `rtc`**; any other pair means
   the relay. Both parties hold both commits before the first frame flows,
   compute the same function, and start the attempt on the same pipe. No
   frame is ever sent on either transport before the sender holds both
   commits — with one deliberate exception, rule 5.
4. **Voided negotiations.** If either signaling connection drops before a
   party holds both commits, that negotiation is void: the party that
   observed the drop (its own, or the peer's via `peer_left` /
   `peer_joined`) treats attempt *N* as relay-bound. Both sides observe the
   same drop, so the conclusion is shared.
5. **The absent peer.** A party whose peer never appears on the signaling
   channel, or never commits, within a generous outer deadline
   (recommended: 30 seconds) proceeds on the relay — the peer either never
   intended WebRTC (an older client, a disabled runtime), in which case it
   is already on the relay and the outcome is consistent; or it is stalling,
   in which case the attempt hangs and dies by the session's ordinary
   disconnect rules. A stalling peer gains nothing here it did not already
   have: any party can always stall any attempt by going silent, and the
   remedy — the attempt unwinds and retries — is unchanged.
6. **Stale messages.** A commit or negotiation message for an attempt other
   than the current one, a duplicate commit, or a commit arriving after the
   attempt's transport is already resolved is ignored.
7. **Per-attempt renegotiation.** Every attempt negotiates afresh, with a
   fresh peer connection. Nothing carries over from a previous attempt's
   negotiation, and a transport that failed once may be retried.

A WebRTC attempt that dies after agreement — the data channel closes, ICE
fails mid-run — unwinds exactly as a relay disconnect does today: the
attempt ends, the session returns to its lobby, and the retry budget rules
apply unchanged.

**The transport report.** After an attempt agrees on `rtc`, each party
SHOULD send one `transport_report` for that attempt, stating whether its
selected ICE candidate pair runs direct or through a TURN relay — the one
fact about the path only the endpoints can see. The report is volunteered
and unverifiable by design (the same standing the session's handshake
reports have): it is not part of the agreement function, it is never
required, and nothing waits for it. Duplicate reports and reports for
another attempt are ignored, as rule 6 already says of stale messages.

## 6. TURN credentials

Some network pairs cannot establish a direct path. For those, the data
channel runs through a TURN relay: a standard UDP relay that forwards the
parties' packets without terminating their encryption. WebRTC traffic is
encrypted end-to-end at the transport layer (DTLS) below the session's own
end-to-end protection, so a TURN relay — ours or anyone's — carries opaque
ciphertext and is blind to content **by construction**, not by policy.

`POST /api/soundings/{sounding_id}/turn-credentials`, authenticated with
either party's bearer token, mints short-lived credentials for the
deployment's TURN server:

```json
{"urls":["turn:relay.example.com:3478?transport=udp"],"username":"1755205200","credential":"dGVzdA==","ttl_seconds":3600,"stun_urls":["stun:stun.example.com:3478"]}
```

The semantics are the standard TURN REST credential mechanism:

- `username` is the credential's expiry, a Unix timestamp in decimal.
  Clients treat the pair as opaque and place it in an ICE server entry
  as given.
- `credential` is an HMAC over `username` under a secret shared between
  the service and the TURN server. Deriving it requires the secret; the
  service holds the secret in a file readable only by it, and the secret
  appears in no environment variable, no log line, and no URL.
- The pair expires `ttl_seconds` (3600) after minting. The TTL is the only
  thing bounding a credential's life; there is no revocation, which is why
  the TTL is short and the endpoint is capability-gated.
- Each request mints a fresh pair. Either party may request; requests for
  a Sounding the caller holds no token for are refused.
- `stun_urls` lists the deployment's STUN servers (`stun:` URIs), verbatim
  and credential-less — STUN needs no secret, which is why these ride
  beside the minted pair rather than inside it. The list may be empty. A
  reachable STUN server is what lets a browser learn its own public
  address and find a *direct* path; a deployment's TURN server doubles as
  one when a client lists it both ways, but naming STUN explicitly keeps
  the direct path independent of the credential mechanism.

The endpoint exists so that TURN capacity — which costs the operator real
bandwidth — is spendable only by authenticated parties of a live Sounding,
and so that the TURN secret itself never travels to a browser.

On a deployment with WebRTC disabled this endpoint answers 404, as does
the signaling channel.

## 7. What the service observes — stated plainly

Honesty section. Claims of the form "we do not store X" are operating
policy, published here and in the service's privacy page; claims of the
form "we cannot read X" are construction, checkable against the protocol.

**On either transport, the service cannot read:**

- either party's Bound (the number each side holds), which never leaves
  its browser in any form;
- the content of any protocol frame: frames are protected end-to-end by
  keys derived from a password-authenticated exchange between the two
  browsers. The service relays ciphertext when it relays anything at all.

**During coexistence, the service still carries data it cannot read.** The
WebSocket relay endpoint continues to exist and continues to carry opaque
protocol frames whenever a pair agrees on `ws_relay` — by choice, by
fallback, or because the deployment has WebRTC off. This specification
narrows what the service *must* carry; it does not yet claim the service
carries nothing. §8 is the state in which that claim becomes checkable.

**The signaling channel necessarily sees:**

- **who and when**: which of the two authenticated slots connected, and
  the timing and duration of their negotiation;
- **session descriptions and ICE candidates in transit** — these contain
  the parties' network addresses. They are relayed verbatim, and by policy
  are never logged and never stored; nothing in the signaling path writes
  payload content anywhere durable;
- **the transport outcome**: which transport a pair agreed on, and
  aggregate counters of direct / relayed / fallback outcomes. The
  direct-vs-relayed half of that is known only to the endpoints, so it is
  counted from the **volunteered** `transport_report` messages (§5) — a
  lower bound, not a census: a client that stays silent or misreports
  simply is not counted, and nothing verifies or compels the report. All
  of these counters are aggregate, carry no addresses and no session
  descriptions, and are never labelled by Sounding.

**A STUN server, when queried (§6), necessarily sees:** the querying
party's network address — that is the whole service it performs — and
nothing else; it relays no traffic and holds no credential.

**The TURN relay, when a pair uses it, necessarily sees:** the parties'
network addresses, packet timing, and traffic volume — and nothing else;
the packets it forwards are ciphertext. The default TURN relay is operated
by us: blind, but ours, which is an asterisk worth stating. The credential
mechanism is the standard one, and nothing in the protocol prevents a
future deployment option accepting parties' own TURN servers.

**Always, on any transport:** session lifecycle metadata — that a Sounding
was created, joined, run, and how it ended — with the retention rules the
privacy page states.

## 8. The endgame surface

The destination this specification points at, stated as the API it will
leave standing:

- the session lifecycle endpoints — create, info, cancel, decline,
  settle — none of which accepts protocol traffic;
- the signaling channel, whose closed message vocabulary cannot express a
  payload frame (§4);
- the TURN credential endpoint, which accepts nothing and returns a
  credential;
- **and no relay endpoint.** The WebSocket relay — the one surface that
  accepts opaque party bytes — is removed, not merely unused.

At that point the trust claim is structural: *there is no endpoint that
accepts your data.* A reader can verify it by enumerating the published
API description and the signaling schema — every accepted message is
schema-closed metadata — rather than by trusting operating policy. The
residual observables are exactly §7's: identities of the two slots, timing,
transport outcome, and (for TURN-relayed pairs) address and volume at the
blind relay.

## 9. Migration: from coexistence to signaling-only

The path between today's API and §8, in deliberate stages. Each stage is a
server-side switch; no stage strands a client.

1. **Flag off** (the state this document ships in): the signaling channel
   and credential endpoint answer 404. Behavior is identical to the
   pre-WebRTC service.
2. **Opt-in coexistence**: the flag comes on for a deployment; browsers
   that can negotiate a data channel do, the rest agree on the relay per
   §5. The relay endpoint remains fully functional and remains the
   default for any pair that does not complete an agreement. Transport
   outcome counters (§7) accumulate the evidence for the next stage.
3. **Peer-to-peer by default**: unchanged API surface; the flag is on
   everywhere, and the relay carries only the agreed-fallback minority.
   The observable difference between stages 2 and 3 is deployment
   configuration, not protocol.
4. **Relay retirement** (§8): the relay endpoint is removed from the API —
   a breaking, versioned change, taken only when the fallback rate and
   every supported client's transport maturity justify it. Native
   (non-browser) participants reach transport parity before this stage;
   the signaling protocol above deliberately assumes nothing
   browser-specific beyond the standard WebRTC APIs.

This document freezes stage 2's wire contract. Stages 3 and 4 change
defaults and remove surface; they add no new message shapes, so the
vocabulary specified here is the one a client written today negotiates
with at every stage.

## 10. Security notes and limitations

- **The transport does not carry the security argument.** The comparison's
  guarantees come from the password-authenticated key exchange and the
  end-to-end protected protocol run between the two browsers, which treat
  every transport — relay, direct, TURN — as an untrusted pipe. Moving
  from the relay to a data channel changes who carries ciphertext, not
  who can read it.
- **Channel binding is future work, and this document says so.** The
  session's key exchange is not yet bound to the WebRTC transport's DTLS
  fingerprints. Binding the two — so that the encrypted pipe and the
  authenticated session are provably the same two endpoints — is deferred
  to the protocol's planned external security review, and no claim in
  this document depends on it.
- **Signaling metadata is the honest cost.** §7 is the complete list of
  what this surface reveals to the operator; readers should weigh it, not
  wave it away. The design keeps that list short; it does not make it
  empty.
- **Rate limiting is deliberately out of this revision.** The credential
  TTL is the only limiter this surface adds; deployment-level throttling
  of signaling connections and TURN allocation quotas are operational
  hardening, tracked separately, and their absence changes no claim above.
