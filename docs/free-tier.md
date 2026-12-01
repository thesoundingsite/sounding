# The free tier

The free tier is a static page on which two browsers run a Sounding
directly, with no server of ours in the path. It is a small Leptos/wasm
app (`web-rs/free-page/`) over a driver crate (`web-rs/free/`), and it
reuses the confirm-and-run steps the paid web client uses
(`web-rs/run/`). This document describes it as built; where it names a
constant or a behaviour, the code it cites is the authority.

## What it is, and what it is for

- **Static and serverless.** The page is a directory of files
  (`index.html`; the about pages `about/privacy/`, `about/security/` and
  `about/how/`; one wasm bundle under `wasm/`), every path relative, so any static host can serve it from any prefix. Build it
  with `nix build .#free-dist` (`nix/free-dist.nix`). It talks to no
  server we operate.
- **Direct.** The two browsers connect over a WebRTC data channel. Public
  STUN servers help each browser learn its public address; there is no
  TURN and no relay. If the browsers cannot reach each other, the Sounding
  does not run, and the page says so.
- **Plain about what it shares.** A direct connection means each person's
  IP address reaches the other. The page says this before anything is
  sent, and nothing leaves a browser until its user presses a button that
  says so.
- **The same cryptography as paid.** The code (the check words), the PAKE,
  the sealed engine frames and the circuit check are those described in
  [protocol](protocol.md) §6. Only the pipe differs.

The paid service at thesounding.site runs every Sounding through a relay
instead, so neither side sees the other's address. The free page points
there from the create form, the joiner's disclosure, the two failure
screens a relay would have avoided, and its privacy page.

## The pairing flow

Two people: the **initiator**, who makes the link, and the **joiner**,
who opens it.

1. **The initiator fills in the create form**: their role (ceiling or
   floor), the check words, and under "More options" who introduces the
   browsers and which STUN server to ask. The form states what pressing
   will share. Nothing has left the browser yet.
2. **The initiator presses "Share my address and make the link."** The
   page draws a random token (16 bytes, base36), then chooses a DERP
   server (below) and logs in to it under a key derived from the token.
3. **The page shows the link**: `#<host>/<token>.<check words>`, where
   `<host>` is the DERP server chosen. The check words ride along unless
   the initiator chose to speak them instead, or they cannot ride a link
   (`compose_fragment`, `web-rs/free-page/src/lib.rs`). The initiator
   sends the link however they like and keeps the tab open.
4. **The joiner opens the link.** Their page parses the fragment and shows
   the disclosure: what pressing will share, and the host of the DERP
   server the link names. Under "More options" the joiner picks their own
   STUN server. Nothing has left the joiner's browser at this point:
   `join` (`web-rs/free/src/pairing.rs`) awaits the press before it opens
   a single socket.
5. **The joiner presses "Share my address and connect."** Their page opens
   the DERP server the link names and sends a sealed `hello`, repeated
   every 3 s until an offer arrives.
6. **The initiator hears the first hello** ("They're here.
   Connecting…"), only now builds its peer connection (which is when its
   STUN server is first contacted), gathers its candidates, and sends one
   sealed `offer`: its SDP, its candidates, its role and the free
   protocol version.
7. **The joiner builds its peer connection** on receiving the offer,
   gathers its own candidates, and sends one sealed `answer`. A repeated
   offer gets the answer again.
8. **The data channel opens.** Both sides close their DERP socket, and
   the run proceeds over the channel: code confirmation, then the
   comparison, on the same screens as paid.

Each side carries a random session id in its messages, and an offer is
addressed to one joiner's session. A second person opening a forwarded
link is ignored rather than paired: the first joiner wins.

A joiner refuses an offer carrying another free protocol version
(`FREE_PROTOCOL_VERSION`) and shows "This page is out of date."

### Over the data channel

One data channel carries two lanes, each message prefixed by a lane tag
(`web-rs/free/src/mux.rs`):

- **lane 0**, the engine's: the attempt number, then one sealed envelope
  exactly as the paid transport writes it;
- **lane 1**, control: `start { attempt }` (initiator to joiner, before
  each attempt) and `abort` (either way).

There is no server to order attempts or hold a lockout, so the initiator
orders them and the joiner's own client guards the joiner
(`web-rs/free/src/run.rs`): it takes an attempt only if it is the next
number, within the cap of 10 attempts per Sounding
(`PAKE_MAX_FAILURES_PER_SOUNDING`), and its own lockout has not fallen.
Anything else is answered with `abort` and shown as the other side
deviating. The lockout lives in memory as long as the page does:
reloading abandons the Sounding. There is no reconnect and no rerun; a
new link is a new Sounding.

Each side computes its own result. The session fingerprint words both
screens show are the cross-check that both saw the same exchange.

## Signaling: DERP

The browsers are introduced over one DERP server: the relay protocol
Tailscale's servers speak, used here for three small messages and nothing
else (`web-rs/free/src/derp.rs`). The client speaks DERP's framing and
its login (one NaCl box, via `crypto_box`), over a WebSocket with the
`derp` subprotocol; nothing of WireGuard. It names itself to the server
with the app name `sounding-free`, so an operator can see and refuse it.

**Addresses are keys.** DERP routes packets by curve25519 public key and
stores nothing: a packet for a key that is not connected is dropped. So:

- The initiator's DERP key is derived from the token (HKDF-SHA-256, label
  `sounding-free/derp-initiator/v1`). The joiner derives its public half
  from the link and sends there.
- The joiner's DERP key is random and thrown away. The initiator learns it
  as the source of the first packet, replies there, and ignores every
  other source afterwards.

**The messages are sealed.** From the token both sides also derive a
sealing key (label `sounding-free/seal/v1`) and the Sounding id the PAKE
and transcript bind. `hello`, `offer` and `answer` are JSON, sealed with
ChaCha20-Poly1305 under that key with a random nonce. DERP's own box
covers only the login. A DERP server sees two addresses, two keys, the
sizes and timing of the packets and the app name, and none of the
content. Anyone holding the link holds the key; that is why the page
asks people to send the link the way they would send anything private.

**Who introduces the browsers.** The initiator chooses, on the create
form:

- **Tailscale's public servers, listed at tailcat.dev** (the default):
  the page fetches the DERP map at `https://tailcat.dev/derpmap.json`
  (the deployment config in `web-rs/free-page/index.html`);
- **the servers in a DERP map at an address** the initiator types;
- **one DERP server at a host name** the initiator types.

With a map, the page takes each region's first DERP node (skipping
regions marked `Avoid`, `web-rs/free/src/derpmap.rs`), opens a WebSocket
to every one of them at once, keeps the first that opens, and closes the
rest (`choose_server`). The bound is 10 s, and fetching the map counts
against it: a map that has not arrived by then ends the Sounding as no
server reachable. **Every server opened sees the initiator's address**,
not only the one kept, so the page opens at most 16 of them
(`MAX_PROBED_SERVERS`): a map listing more is cut to its first 16 in
region order. tailcat's map listed four regions on 2026-11-30.

**What the link names.** The link carries the chosen server's host, so
the joiner fetches no map and contacts exactly one DERP server: the one
shown on the disclosure before the press. Both sides must use the same
server, since a DERP region relays only for its own clients.

The page connects with `wss://` when served over HTTPS and `ws://` when
served over plain HTTP (`server_url`).

**A limit of keying by the token.** The seal key is derived from the token
too, so anyone holding the link holds everything the initiator does: they
can log in under the initiator's derived key, open the joiner's sealed
messages (its connection candidates, so its address) and seal their own.
With a link that carries the check words they can also pass the handshake
and run the comparison in the initiator's place. The link is the secret;
only check words spoken out of band, not carried in the link, stop a link
holder from taking part, and by then both addresses have been disclosed.

## STUN

Each person chooses, separately, which STUN server their own browser asks
for its public address: Cloudflare's (the default), Nextcloud's, or the
one at stunprotocol.org. Each choice is exactly one entry of the
deployment's `stun` list, by position (`stun_for`), and a test pins the
page's list to the order of the labels. A STUN server only sees the
address of the browser that asks, which is why each person picks their
own. The browser contacts it only once the peer connection is built:
after the first hello for the initiator, after the offer for the joiner.

## What each party learns

The page's own privacy screen (`about/privacy/`, built from the `free-*`
entries in `web-rs/copy/i18n/en.ftl`) is the user-facing version of this
list.

| Who | What they get | When |
|---|---|---|
| The other person | Your IP address, and your local network address if your browser exposes it, as ICE candidates in the offer or answer | After your press: the initiator's at the create press (sent on the first hello), the joiner's at the disclosure press |
| The DERP server(s) | Your IP address; that two anonymous keys exchanged three sealed messages; sizes and timing | Initiator: every server in the map, at the create press. Joiner: the one the link names, at the press |
| The DERP map's host | The initiator's IP address and the fetch | At the create press, when a map is chosen |
| The STUN server you chose | Your IP address | When your peer connection is built |
| The page's host | Your IP address and the page fetch | At load; browsers do not send the part of the link after `#`, and the page sets `no-referrer` |
| Anyone the link reaches | The token (hence the sealing key) and the check words, if the link carries them | Whenever it is forwarded |
| Us | Nothing | We run no server for a free Sounding and keep no record |

**The press is the consent.** The two buttons say what they do ("Share
my address and make the link", "Share my address and connect"), and the
text above each says what will be shared and with whom. The joiner's
page starts its driver only once the button is pressed, and the driver's
own `join` again waits for that press before opening anything. Your
number stays secret exactly as on paid; your address does not. That is
the trade the free tier makes.

The paid service's data handling is in [privacy](privacy.md); it does not
describe the free tier.

## Failure handling and timeouts

| Bound | Value | Where |
|---|---|---|
| Probe for a DERP server, the map's fetch included | 10 s, at most 16 servers | `PROBE_BOUND_MS`, `MAX_PROBED_SERVERS`, `pairing.rs` |
| Joiner's hello repeat | 3 s | `HELLO_REPEAT_MS` |
| Joiner's "still waiting" notice | 60 s without an offer | `STILL_WAITING_MS` |
| Candidate gathering | 8 s, then send what there is | `GATHER_BOUND_MS` |
| Connection after the offer or answer is sent | 45 s | `CONNECT_BOUND_MS` |
| A comparison under way going silent | 60 s per frame, once the other side has submitted | `FRAME_STALL_BOUND_MS`, `mux.rs` |
| Keeping the connection once this side's run has ended | until the other side closes, at most 5 s | `LINGER_MS`, `session.rs` |

The joiner keeps repeating its hello for as long as the page is open; at
60 s it adds "Still waiting…", since the initiator's tab may be closed or
someone else may have opened the link first. The initiator waits for a
joiner with no bound.

The page treats a connection as failed when the browser reports either
`iceConnectionState` or `connectionState` as `failed`
(`web-rs/driver/src/peer.rs`); `disconnected` is not a failure, since it
can recover. After pairing the channel keeps listening for that signal,
because a data channel whose peer has died does not close by itself
(`ListeningChannel`, `web-rs/free/src/session.rs`). The stall bound
starts only after the other side's first sealed frame, because before
that the other person may still be typing; a peer that freezes before
that frame is waited for without bound.

However a Sounding ends, the page closes its peer connection, so ICE
stops and the other side stops seeing this side's address as live.
Pairing that fails closes it at once (`Closing`, `pairing.rs`). After a
run, a result included, the page first waits until the other side's
channel closes or 5 s pass, because closing the connection does not wait
for what this side wrote last (an `abort`, its last engine frame) to
leave the browser (`finish`, `session.rs`).

What each failure shows (`Failure`, `session.rs`):

| Cause | Screen |
|---|---|
| No DERP server reachable, or the socket closed during pairing | "Couldn't reach the servers that introduce your browsers." (points to paid) |
| ICE failed, or the 45 s connection bound passed | "Your browsers couldn't reach each other." (points to paid) |
| The other side sent `abort` before the comparison | "They ended the Sounding." |
| The channel dropped before the comparison | "The connection dropped." |
| The channel ended, the other side left, or a frame stalled, after this side submitted | "The connection ended during the comparison." |
| An unreadable control message, a `start` from the joiner, or a message on an unknown lane | The deviation screen, and `abort` is sent |
| The other side advertises a data-channel message limit too small for a frame | "Something went wrong.", before any press; the connection is closed so the other side finds out |
| Another free protocol version, or another circuit | "This page is out of date." |

## The traffic view

The page carries a drawer that shows what went over the wire. It has two
parts.

**How your browsers met** (`web-rs/free/src/report.rs`,
`web-rs/free-page/src/traffic.rs`): each DERP server opened and its
state; each introduction message (hello, offer, answer), its direction,
its sealed size and how many times; the addresses this browser shared
and what kind each is (a `.local` name is shown as a private name rather
than an address); the kinds and address families the other side offered;
the STUN server asked, and which answered as the browser reports it; and
the candidate types, address family and protocol of the connection in
use.

The report holds this browser's own addresses, because the disclosure
said they would be shared. **It never stores the other side's
addresses**, only each of their candidates' type and family. Its "Copy
this report (no addresses)" text leaves out this side's addresses too.

**The run's frames**: the same per-frame log as the paid client's
drawer, worded for a direct connection: control messages, the lane
numbering, and the engine frames as ciphertext.

## Known open failures

- **Same-LAN pairs.** A phone and a desktop on one home network have
  failed to connect, in two phone browsers, with ICE connectivity checks
  unanswered in both directions, while the same network carried ordinary
  UDP between the two machines and cross-network pairs connected. The
  cause is not known. This was observed on prototypes of the free page
  and has not been re-run on the current one. Two people in one room is the most natural first try,
  so this matters.
- **Coverage.** The failure detection above was measured in Chromium.
  Firefox, Safari and phone browsers have not been walked against the
  current page, and a cross-network IPv4-behind-NAT pairing has not been
  shown.
- **The 60 s stall bound is an estimate.** A native comparison takes well
  under a second; a slow phone's wasm has not been measured.

## Building and testing

From the repository root:

```
nix build .#free-dist
cargo test --locked --manifest-path web-rs/Cargo.toml -p sounding-web-free
cargo test --locked --manifest-path web-rs/Cargo.toml -p sounding-web-free-page --no-default-features --features ssr
```

The first builds the static directory. The second runs the driver's
tests: the DERP framing and login against scripted sockets, pairing over
an in-memory room, the mux, the run's guards and the failure paths on
fake clocks and peers. The third renders the page's screens server-side
(the crate's `ssr` and `csr` features are exclusive).
