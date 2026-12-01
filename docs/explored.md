# Avenues explored and dropped

This is the record of designs we built or seriously evaluated and then set
aside. It exists so a reader can see why the system looks the way it does,
so nobody re-runs an experiment whose answer is already known, and so the
reasons can be challenged: each entry says what was tried, why it was
dropped (with the measurement or failure behind it where there is one), and
what would make it worth reopening. For the cryptographic alternatives
that were ruled out, see [protocol](protocol.md) §2.

## Transport and signaling

### WebRTC and TURN as the paid service's transport

**What we tried.** In August 2026 the paid service moved its default
transport from our WebSocket relay to WebRTC: a signaling channel on the
relay server, a TURN server (coturn) for pairs that could not connect
directly, short-lived TURN credentials, and an `RTCPeerConnection` data
channel in the browser (webrtc-rs in the native client). The aim was a
structural trust claim, "there is no endpoint that accepts your data"
([signaling](signaling.md) §8, kept as the record of what was built).

**Why we dropped it.** The claim never materialized. Tor Browser and other
browsers that suppress WebRTC have no other browser-to-browser primitive
(WebTransport is QUIC over UDP, which does not survive Tor, and TURN is only
reachable from inside the WebRTC stack), so the WebSocket relay had to stay
as the supported path for them. That left the service running two relays,
TURN and the WebSocket relay, for the same job, with the same trust shape:
both are blind relays of ciphertext that see sizes and timing, and the
security argument is the end-to-end sealed frames either way. Against that:

- The WebSocket relay reaches more networks: it is a WebSocket on port 443
  and works through Tor; our TURN configuration relayed over a UDP port
  range.
- Direct connections reveal each party's address to the other. Relay-only
  for everyone hides both parties' addresses, which gives paid a simpler
  and stronger promise: the only server that sees your address is ours. An
  initiator-side opt-out had been built and a joiner-side one was being
  designed; relay-only made both unnecessary.
- coturn added operating surface of its own, including relaying to private
  and loopback addresses unless configured not to (CVE-2020-26262).
- WebRTC was costly to keep correct natively: webrtc-rs's SCTP layer could
  deadlock on send, which needed a bounded write stall to recover.
- Relaying is cheap: about 182 KB per Sounding on today's circuit
  ([protocol](protocol.md)), and in a load test about 7–9 ms of relay CPU
  and 0.12 MB of memory per in-flight Sounding.

A middle option, direct WebRTC with relay fallback and no TURN, was
rejected because it makes revealing your address paid's default. Since
November 2026 every paid Sounding runs over the WebSocket relay; the
service serves no signaling channel and no TURN credentials.

**What would reopen it.** Relaying becoming the cost that limits the
service, or a way to connect directly without disclosing addresses. Either
would still have to keep a relay path for browsers without WebRTC.

**Where it lives now.** The browser WebRTC pieces moved to the free tier,
which is direct by design ([free tier](free-tier.md)):
`web-rs/driver/src/peer.rs` and `web-rs/driver/src/transport.rs`.

### Tailscale DERP as the browser's data plane

**What we tried.** An evaluation, prompted by Tailscale's tailcat, of
whether DERP servers should carry Sounding traffic instead of a relay of
our own. No code was written.

**Why we dropped it.** Browsers have no UDP, so a browser DERP client is
DERP over WebSocket with no upgrade to a direct path, which is the same
shape as our WebSocket relay, plus a large wasm binary (tailcat's is about
6.4 MB gzipped). DERP is best-effort datagram delivery that drops under
pressure, while the garbled-circuit channel needs reliable, ordered
delivery; tailcat gets that from a TCP stack inside WireGuard, which we
would have had to ship in wasm. The parts of our relay that cost effort
(slot authentication and resume, result acknowledgment, the cap on wrong
guesses, the lifecycle) are things DERP does not replace; it only replaces
the forwarding. Public DERP fleets are rate-limited third-party
infrastructure, and running our own derper is still running a relay,
without those hooks. At the time, WebRTC with TURN was already the
browser-native version of Tailscale's design (ICE for path discovery, TURN
as the relay of last resort).

**What would reopen it.** Native clients with real UDP, where a
Tailscale-style client can upgrade to direct paths. That case was left
open, not rejected.

### WireGuard inside the data channel

**What we tried.** An assessment, after the free tier moved to DERP
signaling, of running WireGuard inside the WebRTC data channel as extra
hardening.

**Why we dropped it.** WireGuard cannot take a short code: a key derived
from a few words falls to offline brute force, whereas the PAKE allows one
guess per run ([protocol](protocol.md) §6). Static keys could only come
from the link token the free tier already uses, so it would add a third
layer of encryption without adding a secret. In practice, tailcat's wasm
build carries no license, and tailscale-rs's tunnel calls a clock API that
does not exist in the browser, so either would need patching.

**What would reopen it.** Wanting interoperation with Tailscale or tailcat
clients, or a relay-blind DERP data path (whose real gap is reliable,
ordered delivery, not cryptography).

### A tailnet identity for the relay server (tailscale-rs)

**What we tried.** In August 2026 the relay server was given its own
tailnet identity using the pure-Rust `tailscale` crate (tailscale-rs,
0.4.0), behind a cargo feature. Dropshot has no seam for a foreign
listener, so connections accepted on the tailnet were spliced onto the
server's loopback listener.

**Why we dropped it.** The control plane worked and the data path did not.
The node registered with Tailscale's coordination server and appeared in
the tailnet, but `tailscale ping` and direct connections from machines
running the Go client never reached it. The root cause was not chased. The
known trade-offs were already steep: relay-only through DERP (no direct
paths in the crate yet), no TLS on the tailnet origin, and an upstream that
calls itself unaudited and unstable.

**What would reopen it.** A newer release of the crate. The first test to
run is a node-to-node exchange with both ends on tailscale-rs, which would
separate "the crate's data path is broken" from "it does not interoperate
with the Go client yet".

### Copy-and-paste pairing for the free tier

**What we tried.** The first free-tier design had no signaling service at
all: the initiator sent a link, and the joiner sent back a reply code. A
single link cannot work alone, because the joiner's DTLS fingerprint and
ICE credentials cannot be predicted. A compact codec got the link to 131
characters and the reply to 44–76.

**Why we dropped it.** The reply step is a second manual hand-off, and the
testing showed the timing was fragile: the joiner's connectivity checks
reach the initiator's firewall before the reply is pasted and are dropped,
and Chrome prunes the candidate pair after about 15 seconds, so the page
had to re-add candidates periodically. Firefox on Android never connected
through it, though it later connected through the one-link page (the
network conditions of that run were not recorded). A URL shortener to
shrink the codes was rejected because it would hand the addresses to a
third party. The flow was retired in favor of a one-link page with a
signaling channel.

**What would reopen it.** A requirement that the free tier use no
signaling server at all, not even a third party's.

### Nostr as the free tier's signaling channel (and Trystero)

**What we tried.** The free tier's first one-link page carried its sealed
offer and answer as ephemeral Nostr events (with a NIP-40 expiry), sent to
four public relays and signed by a BIP-340 signer we built on the `k256`
crate (the `nostr` crate needed C libsecp256k1 in the wasm build). The
Trystero library was read as a reference: its Nostr strategy, ephemeral
event kinds and room-key derivation. We did not adopt it, because it owns
the `RTCPeerConnection`, as our driver's `PeerLink` also does, and because
its room key is a single SHA-256 with an empty default password, which is
sound only with a high-entropy password.

**Why we dropped it.** It worked, but DERP did the same job better. In a
benchmark of native peers (joiner start to paired, five spaced rounds),
public Nostr had a median of 1030 ms, about 75–85 KB of WebSocket payload,
8 sockets and about 45 messages; one DERP server had a median of 232 ms,
about 18 KB, 2 sockets and about 13 messages. Nostr's steady one-second
floor was never explained. Public relays were also unreliable in practice:
one of the four answered every benchmark attempt with an HTTP error, a
fifth candidate was already dead when the four were chosen, and running several test peers at once got the
test machine rate-limited by a major relay. DERP also means one named
server operator per Sounding instead of four relay operators, no public
topic tag, and no Schnorr signer in the bundle.

**What would reopen it.** Losing access to public DERP servers, or wanting
failover across several independent operators, which Nostr's fan-out gives
and one DERP server does not.

**Where it lives now.** The free tier signals over one DERP server named in
the link ([free tier](free-tier.md)):
`web-rs/free/src/derp.rs`, `web-rs/free/src/signal.rs`,
`web-rs/free/src/pairing.rs`.

### A server of our own for free-tier signaling

**What we tried.** Two options were scoped: a signaling-only mode of the
paid relay server, and our own derper in production.

**Why we dropped it.** The free tier's goal is a static page with no server
of ours behind it. The relay server's lifecycle runs over its relay
WebSocket, so a signaling-only mode could not simply refuse the rest. Our
own derper is a much smaller thing (stateless, no database), and it is what
the tests run against, but it is still a server to operate.

**What would reopen it.** Public DERP servers becoming unavailable to us.
The free page already lets the initiator name their own DERP host.

### STUN from the DERP servers

**What we tried.** Using the DERP servers' built-in STUN service so the
free page would need no separate STUN provider.

**Why we dropped it.** It cannot work from a browser. derper's STUN server
ignores any binding request that lacks Tailscale's `SOFTWARE` attribute and
a trailing `FINGERPRINT`, and browsers send neither, so it never answers
them.

**What would reopen it.** A change in derper's request parsing.

**Where it lives now.** Each person picks one public STUN server on the
free page, Cloudflare's by default ([free tier](free-tier.md)).

## Engineering stack

### axum for the HTTP services

**What we tried.** The relay server was first written on axum, with the
web front end mirroring the REST types by hand.

**Why we dropped it.** Hand-mirrored types drift, and once outside parties
were expected to program against the API, the contract needed to be a
document that generates the clients rather than a convention. Dropshot
declares the API once as a Rust trait, emits an OpenAPI document from it,
and generated clients are built from that document. The cost was real:
Dropshot's dependency tree conflicted with the pinned pre-release
cryptography crates, so the services live in a cargo workspace of their
own, and Dropshot does not build for wasm, so the trait lives in its own
crate.

**What would reopen it.** Nothing foreseeable.

**Where it lives now.** `api/relay` and `api/accounting` (the traits),
`contract/openapi.json`, and the generated `clients/relay-client`
([architecture](architecture.md) §1).

### A TypeScript front end

**What we tried.** The served pages were a TypeScript and React front end,
which carried its own copy of the transport and session logic beside the
Rust engine.

**Why we dropped it.** Security and audit: when a reviewer finds a bug in
protocol or session logic, the fix should land in exactly one place, and
logic replicated across two languages is two chances to fix it wrong. The
front end was replaced piece by piece with Rust compiled to wasm under
Leptos (client-side rendered; Dioxus was the other candidate), first the
joiner's page and then the initiator's, with the copy kept identical. The
last step removed roughly 22,900 lines.

**What would reopen it.** Nothing foreseeable.

**Where it lives now.** Every served page is Leptos: `web-rs/`
([architecture](architecture.md) §2).
