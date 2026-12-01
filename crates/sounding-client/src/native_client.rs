//! A headless client that speaks the `relayd` wire protocol.
//!
//! Same engine as the browser, no browser: this is the integration-test driver
//! and the house's party (the house's floor is a party in the 2PC, so it
//! lives in a native client, never in web code). Both uses are also the
//! code-parity proof.
//!
//! Everything on the wire comes from `sounding_protocol`: JSON text frames for
//! control, [`Envelope`]-framed binary frames for opaque 2PC payloads.

use std::cell::{Cell, RefCell};
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use futures_util::{
    SinkExt, StreamExt,
    stream::{SplitSink, SplitStream},
};
use sounding_protocol::{
    ACK_GRACE_SECONDS, ClientMsg, Code, Envelope, MAX_ATTEMPTS, Opaque, Party, Role, ServerMsg,
    SessionKeys, SoundingState, TranscriptHash, TranscriptHasher, result_ack_mac,
};
use tokio::{net::TcpStream, sync::Mutex};
use tokio_tungstenite::{
    Connector, MaybeTlsStream, WebSocketStream, connect_async_tls_with_config, tungstenite::Message,
};

use sounding_core::{
    CoreError, ReleaseGuard, ReleaseObserver, SealedTransport, Transport, circuit_variant,
    run_handshake, run_sounding_guarded,
};

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;
type Sink = SplitSink<Socket, Message>;
type Source = SplitStream<Socket>;

/// Pause before the first reconnect, doubling up to [`MAX_RECONNECT_DELAY`].
/// Modest on purpose: the relay is normally back within a second, and a human
/// is watching a lobby screen.
const RECONNECT_DELAY: Duration = Duration::from_millis(100);
const MAX_RECONNECT_DELAY: Duration = Duration::from_millis(800);

/// Socket connections tried per attempt. A relay that was `kill -9`'d needs a
/// moment to come back, and that wait must not spend the Sounding's attempt
/// budget — the attempt counter is the server's, so the client only ever
/// bounds its *own* reconnects.
const CONNECT_TRIES: u32 = 8;

/// How long [`confirm`] sits in the lobby waiting for the relay to start the
/// attempt.
///
/// It exists because `PeerLeft` is not terminal: a client that
/// reconnects after its peer vanished lands in `LOBBY` and waits, and a
/// headless client with nobody watching must not wait forever. The browser
/// shell has a human and an expiry countdown instead of a timeout, which is
/// why this bound lives here and not in `crates/protocol`. Reusing
/// [`ACK_GRACE_SECONDS`] rather than inventing a second deadline: it is
/// already the product's answer to "how long do we wait for the other party".
///
/// It is the *default*, not the only choice: a client whose counterparty is a
/// human opening a link later passes its own wait to [`confirm_within`].
pub const LOBBY_WAIT: Duration = Duration::from_secs(ACK_GRACE_SECONDS);

/// How long a client that is leaving — after a failed handshake, or through
/// [`ConfirmedSession::leave`] — waits for the relay to close its socket.
///
/// relayd settles a disconnect — free retry or spent attempt — before it
/// closes the socket, so the close is the client's proof that the relay is
/// done with this connection, and a caller that retries at once cannot bind
/// while the peer's old socket still counts as present. A relay that never
/// closes costs no more than this; the failure is reported either way.
pub const LEAVE_WAIT: Duration = Duration::from_secs(2);

/// Connects to a Sounding, runs the 2PC, acks the result and waits for the
/// Sounding to reach `COMPLETED`, reconnecting and starting over if the relay
/// or the peer's connection dies on the way.
///
/// `bound` is not range-checked here: this entry point is not user-facing, and
/// the tests deliberately drive values outside the product domain. A caller that
/// *is* user-facing must call [`sounding_core::validate_bound`] first.
/// `code` is the phrase both parties share — the same one a human would type
/// into the browser's code box (`docs/protocol.md` §6). Both sides must
/// pass an equal code or the handshake fails before the 2PC. In a house
/// party this is the code shown on the screen, which doubles as the tutorial.
///
/// # Errors
///
/// - [`CoreError::CodeMismatch`] — the peer used a different code. Never
///   retried here: what is owed is a human, not a reconnect.
/// - [`CoreError::Partial`] — the 2PC ran but the peer never acked, or the
///   connection failed before `COMPLETED`. This party holds the bit; the
///   Sounding's Outcome is `PARTIAL`, which is final.
/// - [`CoreError::Transport`] — every attempt failed, or the Sounding was over
///   before the 2PC could start. The detail names which.
/// - [`CoreError::CounterpartyDeviation`] — never retried, by design.
pub async fn connect_and_run(
    ws_url: &str,
    sounding_id: &str,
    token: &str,
    party: Party,
    bound: u64,
    code: &Code,
) -> Result<bool, CoreError> {
    let mut delay = RECONNECT_DELAY;
    let mut last = CoreError::transport("the client made no attempt at all");
    let release = ReleaseGuard::new();
    // The first Welcome's role, held across every attempt (`hold_role`).
    let mut held_role = None;

    for attempt_number in 1..=MAX_ATTEMPTS {
        // After a release the other side may hold the result, and another
        // attempt would be a second comparison against this Bound.
        if release.released() {
            return Err(withheld());
        }
        if attempt_number > 1 {
            tokio::time::sleep(delay).await;
            delay = (delay * 2).min(MAX_RECONNECT_DELAY);
        }
        // Every attempt builds a fresh engine, transport, hasher and
        // handshake: nothing survives a failed attempt, which is exactly what
        // `ServerMsg::State { RUNNING, attempt }` asks for.
        match run_attempt(
            ws_url,
            sounding_id,
            token,
            party,
            bound,
            code,
            &release,
            &mut held_role,
        )
        .await
        {
            Ok(deal_possible) => return Ok(deal_possible),
            Err(Ended::Retry(e)) => last = e,
            Err(Ended::Over(e)) => return Err(e),
        }
    }
    Err(last)
}

/// Why an attempt stopped, from the retry loop's point of view.
///
/// Public because [`confirm`] and [`ConfirmedSession::run`] are: a caller that
/// drives the two calls itself needs the same classification
/// [`connect_and_run`] uses, and it is not recoverable from the [`CoreError`]
/// alone — a Sounding that ended before the 2PC could start reports a
/// *retryable* transport error that reconnecting nonetheless cannot fix.
#[derive(Debug)]
pub enum Ended {
    /// The relay or the peer's liveness failed; reconnecting may work.
    Retry(CoreError),
    /// Reconnecting cannot change this — a detected deviation, a `PARTIAL`
    /// Outcome, or a Sounding that is already over.
    Over(CoreError),
}

impl Ended {
    /// The failure itself, whichever bucket it landed in.
    pub fn into_error(self) -> CoreError {
        match self {
            Ended::Retry(e) | Ended::Over(e) => e,
        }
    }
}

impl From<CoreError> for Ended {
    fn from(e: CoreError) -> Ended {
        if e.is_retryable() {
            Ended::Retry(e)
        } else {
            Ended::Over(e)
        }
    }
}

/// One attempt, end to end, on its own connection: the two calls, composed,
/// with the role the relay named held to the one `held_role` holds.
#[allow(clippy::too_many_arguments)]
async fn run_attempt(
    ws_url: &str,
    sounding_id: &str,
    token: &str,
    party: Party,
    bound: u64,
    code: &Code,
    release: &ReleaseGuard<'_>,
    held_role: &mut Option<Role>,
) -> Result<bool, Ended> {
    let joined =
        join_within_with_roots(ws_url, sounding_id, token, party, LOBBY_WAIT, None).await?;
    hold_role(held_role, joined.role())?;
    joined
        .confirm(code)
        .await?
        .run_guarded(bound, release)
        .await
}

/// What a retry loop reports when it refuses an attempt after this side
/// released its share of the result ([`ReleaseGuard`]): a `PARTIAL` without
/// the bit, because the other side may hold it and this side does not.
pub fn withheld() -> CoreError {
    CoreError::Partial {
        deal_possible: None,
    }
}

/// Step 1: connects, waits for the attempt to start, and runs the PAKE
/// handshake over `code`.
///
/// The headless half of the browser's `confirm()` — the same seam, so the e2e
/// suites drive the shape the shell does. It spends the attempt's first two
/// frames in each direction and touches no Bound. What comes back is a
/// [`ConfirmedSession`]: one socket, one attempt, waiting for a number.
///
/// A [`CoreError::CodeMismatch`] here ends the attempt with no Bound anywhere
/// near the engine, and it arrives as [`Ended::Over`] so a retry loop does not
/// spend the Sounding's attempts on a code only a human can fix. The client
/// announces the failure to the relay on its way out
/// ([`ClientMsg::HandshakeFailed`]) exactly as the browser's shell does.
pub async fn confirm(
    ws_url: &str,
    sounding_id: &str,
    token: &str,
    party: Party,
    code: &Code,
) -> Result<ConfirmedSession, Ended> {
    confirm_within(ws_url, sounding_id, token, party, code, LOBBY_WAIT).await
}

/// [`confirm`], waiting `lobby_wait` for the relay to start the attempt
/// instead of the default [`LOBBY_WAIT`].
///
/// The wait is the *only* thing that moves: the same socket, the same
/// handshake, the same frames in the same order. It exists because
/// [`LOBBY_WAIT`] answers "how long do we wait for a peer that is already
/// starting", which is the suite's question and not the product's. The house
/// client's Respondent is a human opening a printed invite URL minutes or
/// hours later, so it waits out the Sounding's own expiry on one held
/// socket — the shape a browser tab left open has — rather than reconnecting
/// every half minute for hours.
///
/// Holding a lobby socket open costs the relay one bound slot and tells it
/// nothing it did not already know: the Sounding's expiry, which relayd
/// enforces and announces on that same socket, is the real bound on the wait.
pub async fn confirm_within(
    ws_url: &str,
    sounding_id: &str,
    token: &str,
    party: Party,
    code: &Code,
    lobby_wait: Duration,
) -> Result<ConfirmedSession, Ended> {
    confirm_within_with_roots(ws_url, sounding_id, token, party, code, lobby_wait, None).await
}

/// Everything before the first frame: a bound slot on an attempt the relay has
/// started, holding the relay socket, the attempt number and this client's
/// Role.
///
/// It exists because a client that means to negotiate a transport
/// (`docs/signaling.md` §5) has to know **which attempt** it is
/// negotiating for before it commits to anything, and the relay is the
/// authority on that: the attempt arrives in `State { RUNNING }` on this
/// socket. So the two-call boundary gets a step in front of it —
/// [`join_within_with_roots`] to learn the attempt, then
/// [`JoinedAttempt::confirm`] or [`JoinedAttempt::confirm_over`] once the pipe
/// for this attempt is decided. [`confirm_within_with_roots`] is still the two
/// composed, for every caller that never negotiates.
pub struct JoinedAttempt {
    relay: Arc<RelaySocket>,
    sounding_id: String,
    token: String,
    party: Party,
    role: Role,
    attempt: u32,
}

impl JoinedAttempt {
    /// The attempt this slot is bound to, as the relay numbered it — the
    /// number its confirmation and its result ack carry.
    pub fn attempt(&self) -> u32 {
        self.attempt
    }

    /// This client's Role, from `Welcome` and from nothing else.
    pub fn role(&self) -> Role {
        self.role
    }

    /// Runs the PAKE handshake over the relay socket itself: the pipe every
    /// client used before there was a second one.
    pub async fn confirm(self, code: &Code) -> Result<ConfirmedSession, Ended> {
        let frames = WsTransport::new(Arc::clone(&self.relay), self.party);
        self.confirm_over(code, frames).await
    }

    /// Runs the PAKE handshake over a frame transport the caller brings — a
    /// WebRTC data channel — keeping this socket for control messages only.
    ///
    /// The relay channel stays the session authority whichever pipe carries
    /// the frames: the `confirmed` announcement, the result ack and the
    /// state the Sounding settles in all still ride it.
    pub async fn confirm_over<T: Transport>(
        self,
        code: &Code,
        frames: T,
    ) -> Result<ConfirmedSession<T>, Ended> {
        let JoinedAttempt {
            relay,
            sounding_id,
            token,
            party,
            role,
            attempt,
            ..
        } = self;
        // Every frame in both directions goes into the transcript, handshake
        // included: this wrapper is the layer that sees them all, and both
        // parties' hashers agree because the hash is per direction, not per
        // interleaving.
        let frames = Recorded::new(frames, party);

        // Frames 0 and 1 of the attempt, before any 2PC traffic: the PAKE.
        let keys = match run_handshake(party, &sounding_id, attempt, code, &frames).await {
            Ok(keys) => keys,
            Err(e) => {
                if e == CoreError::CodeMismatch {
                    announce_handshake_failure(&relay, attempt).await;
                }
                return Err(Ended::from(e));
            }
        };

        // The mirror of the failure report, and volunteered on the same terms:
        // the relay cannot see a confirmation round for itself, so a client
        // that got through one says so. The attempt and nothing else — never
        // the code, never a digest of it, never a count. Best effort, like the
        // failure report: a relay that will not take it has an accounting
        // problem, not this client.
        let _ = relay.send_control(&ClientMsg::Confirmed { attempt }).await;

        Ok(ConfirmedSession {
            relay,
            frames,
            keys,
            sounding_id,
            token,
            party,
            role,
            attempt,
        })
    }
}

/// Connects, authenticates and waits for the relay to start an attempt —
/// [`confirm_within_with_roots`]'s first half, for a caller that has something
/// to do between binding the slot and confirming the check words.
pub async fn join_within_with_roots(
    ws_url: &str,
    sounding_id: &str,
    token: &str,
    party: Party,
    lobby_wait: Duration,
    roots: Option<Arc<rustls::ClientConfig>>,
) -> Result<JoinedAttempt, Ended> {
    let relay = Arc::new(RelaySocket::new(connect(ws_url, roots).await?));
    relay
        .send_control(&ClientMsg::Hello {
            token: token.into(),
        })
        .await?;
    let Started { attempt, role } =
        match tokio::time::timeout(lobby_wait, await_running(&relay, party)).await {
            Ok(started) => started?,
            Err(_elapsed) => {
                return Err(Ended::Retry(CoreError::transport(format!(
                    "the peer did not arrive within {}s",
                    lobby_wait.as_secs()
                ))));
            }
        };
    Ok(JoinedAttempt {
        relay,
        sounding_id: sounding_id.to_string(),
        token: token.to_string(),
        party,
        role,
        attempt,
    })
}

/// [`confirm_within`], trusting `roots` instead of the default webpki bundle
/// on a `wss://` URL.
///
/// The root store is the *only* thing that moves, and only for a URL whose
/// scheme asks for TLS: same socket, same handshake, same frames in the same
/// order, same limits, same close behaviour. It exists because a house may
/// run somewhere other than relayd's loopback and may have to reach it
/// through a private CA — the caller builds one root store and hands the
/// same one to its REST client, so `https` and `wss` cannot disagree about
/// what they trust.
///
/// `None` means the connector `tokio-tungstenite` builds for itself, whose
/// roots are the webpki bundle compiled in with the `rustls-tls-webpki-roots`
/// feature — never the system store.
pub async fn confirm_within_with_roots(
    ws_url: &str,
    sounding_id: &str,
    token: &str,
    party: Party,
    code: &Code,
    lobby_wait: Duration,
    roots: Option<Arc<rustls::ClientConfig>>,
) -> Result<ConfirmedSession, Ended> {
    join_within_with_roots(ws_url, sounding_id, token, party, lobby_wait, roots)
        .await?
        .confirm(code)
        .await
}

/// The engine's release observer for one native run: the guard records the
/// release, then the relay socket is flagged so [`WsTransport::send`] writes
/// `OutputReleased` ahead of the shares frame. Synchronous, so it sits in
/// front of that frame without a second lock.
///
/// When the frames ride another pipe (a WebRTC data channel through
/// [`JoinedAttempt::confirm_over`]) the relay never sees the frame, so there
/// is nothing to order against and the flag is never written out: the guard
/// is the whole protection there. Paid Soundings are relay-only.
struct Announced<'r, 'g> {
    guard: &'r ReleaseGuard<'g>,
    relay: &'r RelaySocket,
    party: Party,
    attempt: u32,
}

impl ReleaseObserver for Announced<'_, '_> {
    fn on_output_release(&self) {
        self.guard.on_output_release();
        // The relay decides `PARTIAL` on the Respondent's release alone
        // (`docs/protocol.md` §7); the Initiator's guards this client only.
        if self.party == Party::Respondent {
            self.relay
                .release_pending
                .store(self.attempt, Ordering::SeqCst);
        }
    }
}

/// A channel whose counterparty has proved it holds the same code — the
/// headless twin of the wasm boundary's `ConfirmedSession`.
///
/// It owns the relay socket and the transport that ran the handshake, which is
/// what keeps one attempt's transcript and AEAD numbering continuous across
/// the two calls: [`run`](ConfirmedSession::run) seals from the frame after
/// the handshake's last, and the transcript hash it acks covers the handshake
/// frames too.
///
/// `T` is the pipe the *frames* ride. It defaults to the relay socket's own
/// [`WsTransport`]; a client that negotiated a WebRTC data channel hands its
/// own in through [`JoinedAttempt::confirm_over`]. Either way the control
/// messages — the confirmation, the result ack, the state the Sounding
/// settles in — ride the relay socket, which stays the session authority.
pub struct ConfirmedSession<T: Transport = WsTransport> {
    relay: Arc<RelaySocket>,
    frames: Recorded<T>,
    keys: SessionKeys,
    sounding_id: String,
    token: String,
    party: Party,
    role: Role,
    attempt: u32,
}

impl<T: Transport> ConfirmedSession<T> {
    /// The attempt this channel belongs to, as the relay numbered it.
    pub fn attempt(&self) -> u32 {
        self.attempt
    }

    /// This client's Role, taken from `Welcome` and from nothing else — it
    /// decides which of the two pinned circuits runs
    /// (`docs/protocol.md` §5).
    pub fn role(&self) -> Role {
        self.role
    }

    /// Leaves the channel without running it, and returns once the relay has
    /// closed the socket (or [`LEAVE_WAIT`] has passed).
    ///
    /// Dropping the session also leaves, but the relay settles that drop on
    /// its own time; a caller that confirms afresh straight away can bind
    /// while this socket still counts as present, and the counterparty's new
    /// connection can pair with it. Leaving this way rules that out.
    pub async fn leave(self) {
        self.relay.leave().await;
    }

    /// Step 2: runs the 2PC over the confirmed channel, acks the result, and
    /// waits for the Sounding to reach `COMPLETED`.
    ///
    /// `bound` is not range-checked: this entry point is not user-facing, and
    /// the tests deliberately drive values outside the product domain. A
    /// caller that *is* user-facing must call [`sounding_core::validate_bound`] first.
    ///
    /// Consumes the session. A failed run is not retryable on this channel;
    /// what is owed is a fresh attempt, which means a fresh [`confirm`].
    pub async fn run(self, bound: u64) -> Result<bool, Ended> {
        self.run_guarded(bound, &ReleaseGuard::new()).await
    }

    /// [`run`](Self::run), with `release` told when this side (the Respondent
    /// only) releases its output-wire shares: a retry loop checks it before
    /// any later attempt.
    pub async fn run_guarded(self, bound: u64, release: &ReleaseGuard<'_>) -> Result<bool, Ended> {
        // Boxed: the engine-sized future one wrapper deeper overflows rustc's
        // query depth limit in the callers that nest it further.
        Box::pin(self.run_bounded(bound, release, None)).await
    }

    /// [`run_guarded`](Self::run_guarded), giving up on the other side's
    /// first engine frame at `deadline`: the end of the Sounding's life, for
    /// a caller with nobody watching.
    ///
    /// Only that first wait moves. It is the one the per-frame stall bound leaves
    /// open, because it is a person typing a number; a person who never
    /// types one would otherwise hold the caller for ever, since relayd's
    /// sweeper leaves a `RUNNING` room alone while a party is connected. Once
    /// the first frame is in, the comparison is not raced against the
    /// deadline: it takes seconds, the stall bound covers a quiet pipe, and
    /// a counterparty who entered a number a moment before the deadline
    /// deserves the result. Missing the deadline ends the attempt as a
    /// transport failure.
    pub async fn run_guarded_until(
        self,
        bound: u64,
        release: &ReleaseGuard<'_>,
        deadline: tokio::time::Instant,
    ) -> Result<bool, Ended> {
        // Boxed, as in `run_guarded`.
        Box::pin(self.run_bounded(bound, release, Some(deadline))).await
    }

    async fn run_bounded(
        self,
        bound: u64,
        release: &ReleaseGuard<'_>,
        first_by: Option<tokio::time::Instant>,
    ) -> Result<bool, Ended> {
        let ConfirmedSession {
            relay,
            frames,
            keys,
            sounding_id,
            token,
            party,
            role,
            attempt,
        } = self;

        // Every frame from here on is sealed to the counterparty the code
        // pinned. The engine is handed the wrapper and never learns the
        // difference — and the numbering picks up where the handshake left it.
        // Once the other side's first frame of the run is in, a quiet pipe
        // is a stall, not a person typing; before it, only `first_by` (if
        // any) bounds the wait.
        let stalled = StallBounded {
            inner: &frames,
            heard: Cell::new(false),
            first_by,
        };
        let sealed = SealedTransport::new(&stalled, keys);
        // The guard records the release first; the flag then has the socket
        // write `OutputReleased` ahead of the shares frame.
        let announced = Announced {
            guard: release,
            relay: &relay,
            party,
            attempt,
        };
        let deal_possible = run_sounding_guarded(
            party,
            circuit_variant(party, role),
            bound,
            &sealed,
            None,
            Some(&announced),
        )
        .await
        // A frame that would not open is the relay or the peer deviating,
        // not a flake, and `Ended::Over` is what keeps it from being
        // retried.
        .map_err(|e| sealed.attribute(e))?;

        // The transport saw every frame in both directions, handshake
        // included, so the transcript is complete the moment the engine
        // returns — the same one a fused call would hash.
        let transcript_hash = frames.transcript_hash(&sounding_id, attempt);
        let mac = result_ack_mac(&token, &sounding_id, attempt, &transcript_hash);

        // A side that computed the result keeps it (`docs/protocol.md` §7):
        // from here on nothing can take the bit back, so an ack that will not
        // send, a dead socket, `ABANDONED` or a relay error all end with the
        // bit in hand, never a retry into a second comparison.
        let settled = async {
            relay
                .send_control(&ClientMsg::ResultAck {
                    attempt,
                    transcript_hash,
                    mac,
                })
                .await?;
            await_completed(&relay, deal_possible).await
        };
        settled
            .await
            .map_err(|_| Ended::Over(CoreError::partial_with_result(deal_possible)))?;

        Ok(deal_possible)
    }
}

/// Tells the relay the handshake failed, then drops the connection.
///
/// The relay cannot tell a re-typed code apart from a mid-2PC death by
/// watching a socket close, and a typo must not spend one of the Sounding's
/// metered attempts — so the client says so in band before it goes
/// ([`ClientMsg::HandshakeFailed`], which carries the attempt and nothing
/// else: never the code, never a digest of it, never a failure count).
///
/// Best effort by construction. The attempt is already over, and a relay that
/// will not take this message is a relay whose accounting is its own problem.
async fn announce_handshake_failure(relay: &RelaySocket, attempt: u32) {
    let _ = relay
        .send_control(&ClientMsg::HandshakeFailed { attempt })
        .await;
    relay.leave().await;
}

/// Opens the WebSocket, retrying a relay that has not come back up yet.
///
/// `roots` decides what a `wss://` URL trusts; `None` is the compiled-in
/// webpki bundle that `tokio-tungstenite`'s own default connector builds. A
/// `ws://` URL never reaches either — TLS is chosen by the scheme, here as
/// everywhere.
async fn connect(
    ws_url: &str,
    roots: Option<Arc<rustls::ClientConfig>>,
) -> Result<Socket, CoreError> {
    let connector = roots.map(Connector::Rustls);
    let mut delay = RECONNECT_DELAY;
    let mut last = String::new();
    for tries_left in (0..CONNECT_TRIES).rev() {
        match connect_async_tls_with_config(ws_url, None, false, connector.clone()).await {
            Ok((socket, _response)) => return Ok(socket),
            Err(e) => {
                last = e.to_string();
                if tries_left == 0 {
                    break;
                }
                tokio::time::sleep(delay).await;
                delay = (delay * 2).min(MAX_RECONNECT_DELAY);
            }
        }
    }
    Err(CoreError::transport(format!(
        "could not connect to the relay in {CONNECT_TRIES} tries: {last}"
    )))
}

/// What the relay told us this attempt is.
struct Started {
    attempt: u32,
    role: Role,
}

/// Reads control messages until the relay reports `RUNNING`, and returns the
/// attempt it belongs to together with this client's Role.
///
/// Only the explicit `ServerMsg::State { state: RUNNING }` message ends the
/// wait. A `Welcome` whose own `state` field already says `RUNNING` (which
/// happens for whichever party binds *second* — see `relayd`'s
/// `handle_socket`) is not by itself sufficient: `relayd` always follows that
/// Welcome with a separate, unconditional `State { RUNNING }` on the same
/// connection, and that message must still be read here. Returning as soon as
/// the Welcome reports `RUNNING` would leave that follow-up message sitting
/// unread in the stream, where `WsTransport::recv` would later mistake it for
/// a 2PC interruption — deterministically breaking every real Sounding for
/// whichever party connected second. A state the Sounding cannot leave is still
/// final immediately: nothing further will ever arrive for a Sounding that's
/// already over.
///
/// A `Welcome` also carries the Role and the attempt, which is the whole point
/// of it being sent on every rejoin: one message rebuilds everything the client
/// needs to start the attempt the server names.
///
/// The wire contract says the `Welcome` is first (`sounding_protocol`,
/// "Binding, reconnect and retry"), and `relayd` keeps it so by construction:
/// `Room::bind` queues it under the room lock. A relay that queues it from the
/// party's own task after the bind instead lets the peer's bind, on another
/// task, put `PeerJoined` and `State { RUNNING }` in front of it with a few
/// milliseconds of scheduling between the two (an earlier relayd did, seen on
/// the CI runner: the party that took that for a relay that never welcomed
/// hung up and never came back, and its peer waited out the whole lobby). So a
/// start read
/// before any `Welcome` is kept, and the `Welcome` waited for: it is on its
/// way, and it carries the Role. Its `state` is a bind-time snapshot, older
/// than the start already read, and is not consulted then. A later `State`
/// that is not `RUNNING` supersedes a start held this way, as it would have
/// superseded the attempt itself.
async fn await_running(relay: &RelaySocket, expected: Party) -> Result<Started, Ended> {
    let mut role = None;
    let mut started_before_welcome = None;
    loop {
        match relay.next_control().await.map_err(Ended::from)? {
            ServerMsg::Welcome {
                party,
                state,
                role: welcomed,
                ..
            } => {
                if party != expected {
                    return Err(Ended::Over(CoreError::transport(format!(
                        "the relay bound this token to the {party:?} slot, not the {expected:?} slot"
                    ))));
                }
                hold_role(&mut role, welcomed)?;
                if let Some(attempt) = started_before_welcome {
                    return Ok(Started {
                        attempt,
                        role: welcomed,
                    });
                }
                if let Some(over) = over_before_the_2pc(state) {
                    return Err(over);
                }
            }
            ServerMsg::State {
                state: SoundingState::Running,
                attempt,
            } => match role {
                Some(role) => {
                    return Ok(Started { attempt, role });
                }
                None => started_before_welcome = Some(attempt),
            },
            ServerMsg::State { state, .. } => {
                started_before_welcome = None;
                if let Some(over) = over_before_the_2pc(state) {
                    return Err(over);
                }
            }
            // The peer may come back; the relay decides when the attempt starts
            // and says so with `State { RUNNING }`.
            ServerMsg::PeerJoined | ServerMsg::PeerLeft => {}
            ServerMsg::Error { code, message } => {
                return Err(Ended::Over(CoreError::transport(format!(
                    "relay rejected us: {code:?}: {message}"
                ))));
            }
        }
    }
}

/// Holds a client to one role for the whole Sounding.
///
/// `held` is the role this side chose (the house's Initiator knows its own),
/// or else the role the first `Welcome` named; a later `Welcome` naming
/// another — on the same socket or a later attempt's — ends the Sounding for
/// this client. The role picks which circuit runs, so a relay that changes it
/// is not one to follow (`docs/protocol.md` §5). A retry loop keeps `held`
/// across its attempts.
pub fn hold_role(held: &mut Option<Role>, welcomed: Role) -> Result<(), Ended> {
    match *held {
        Some(held) if held != welcomed => Err(Ended::Over(CoreError::transport(format!(
            "the relay named the {welcomed:?} role for this side, which holds the {held:?}"
        )))),
        _ => {
            *held = Some(welcomed);
            Ok(())
        }
    }
}

/// Classifies a state seen while waiting for the attempt to start. `None` means
/// "keep waiting"; anything else means reconnecting cannot help.
fn over_before_the_2pc(state: SoundingState) -> Option<Ended> {
    // We never ran the 2PC, so if the Sounding is `PARTIAL` we are the party
    // that does not hold the bit.
    if state == SoundingState::Partial {
        return Some(Ended::Over(CoreError::partial_without_result()));
    }
    state.is_terminal().then(|| {
        Ended::Over(CoreError::transport(format!(
            "the Sounding reached {state:?} before the 2PC could start"
        )))
    })
}

/// Waits out the ack grace period for the Sounding to reach `COMPLETED`.
///
/// `deal_possible` is this party's result bit, already obtained: if the peer
/// never acks, the Outcome is `PARTIAL` *with* the bit in our hands, and the
/// caller has to be told which of the two `PARTIAL` sides it is on.
async fn await_completed(relay: &RelaySocket, deal_possible: bool) -> Result<(), CoreError> {
    let grace = Duration::from_secs(ACK_GRACE_SECONDS);
    let completed = tokio::time::timeout(grace, async {
        loop {
            match relay.next_control().await? {
                ServerMsg::State {
                    state: SoundingState::Completed,
                    ..
                } => return Ok(()),
                // relayd arms the grace timer itself and announces the Outcome;
                // the timeout below is only the belt to this pair of braces.
                ServerMsg::State {
                    state: SoundingState::Partial,
                    ..
                } => return Err(CoreError::partial_with_result(deal_possible)),
                ServerMsg::State {
                    state: SoundingState::Abandoned,
                    ..
                } => {
                    return Err(CoreError::transport(
                        "the Sounding was abandoned before both parties acked",
                    ));
                }
                ServerMsg::Error { code, message } => {
                    return Err(CoreError::transport(format!(
                        "relay error: {code:?}: {message}"
                    )));
                }
                _ => {}
            }
        }
    })
    .await;

    match completed {
        Ok(result) => result,
        Err(_elapsed) => Err(CoreError::partial_with_result(deal_possible)),
    }
}

/// The Sounding's relay socket: the control channel, and — unless the client
/// negotiated something else — the frame path too.
///
/// It is shared rather than owned because those two jobs came apart when a
/// second transport arrived: [`ConfirmedSession`] holds it for the control
/// messages while [`WsTransport`] or a caller's own pipe carries the frames.
/// Sends and receives take separate locks because polytune overlaps them.
struct RelaySocket {
    sink: Mutex<Sink>,
    source: Mutex<Source>,
    /// The attempt this side is about to release its output-wire shares in,
    /// or 0. Set by the release observer just before the engine hands the
    /// shares frame to [`WsTransport::send`], which writes
    /// `OutputReleased` ahead of that frame under the same sink lock, so the
    /// relay reads the release first. Attempts start at 1.
    release_pending: AtomicU32,
}

impl RelaySocket {
    fn new(socket: Socket) -> RelaySocket {
        let (sink, source) = socket.split();
        RelaySocket {
            sink: Mutex::new(sink),
            source: Mutex::new(source),
            release_pending: AtomicU32::new(0),
        }
    }

    async fn send_control(&self, msg: &ClientMsg) -> Result<(), CoreError> {
        let json = serde_json::to_string(msg).map_err(|e| {
            CoreError::internal(format!("control message would not serialize: {e}"))
        })?;
        self.sink
            .lock()
            .await
            .send(Message::Text(json.into()))
            .await
            .map_err(|e| CoreError::transport(format!("could not send a control message: {e}")))
    }

    /// Says goodbye and waits, up to [`LEAVE_WAIT`], for the relay to close
    /// the socket — the moment it has settled this connection's disconnect.
    ///
    /// The wait ends on the stream's end, not on the relay's close reply:
    /// that reply can go out before the relay has read the goodbye through,
    /// while the socket itself closes only once it has. Whatever arrives in
    /// between is for a connection that is over, and is dropped. Best effort
    /// throughout, like the report it follows.
    async fn leave(&self) {
        let _ = self.sink.lock().await.send(Message::Close(None)).await;
        let mut source = self.source.lock().await;
        let _ = tokio::time::timeout(LEAVE_WAIT, async {
            while let Some(Ok(_)) = source.next().await {}
        })
        .await;
    }

    /// Reads the next control message, skipping anything that is not one. A
    /// binary frame outside the 2PC is a relay bug, and so is a text frame we
    /// cannot parse.
    async fn next_control(&self) -> Result<ServerMsg, CoreError> {
        let mut source = self.source.lock().await;
        loop {
            match next_message(&mut source).await? {
                Message::Text(json) => {
                    return serde_json::from_str(&json).map_err(|e| {
                        CoreError::transport(format!(
                            "relay sent an unparseable control message: {e}"
                        ))
                    });
                }
                Message::Binary(_) => {
                    return Err(CoreError::transport(
                        "relay sent a protocol frame outside the 2PC",
                    ));
                }
                _ => {}
            }
        }
    }
}

async fn next_message(source: &mut Source) -> Result<Message, CoreError> {
    match source.next().await {
        Some(Ok(message)) => Ok(message),
        Some(Err(e)) => Err(CoreError::transport(format!(
            "relay connection failed: {e}"
        ))),
        None => Err(CoreError::transport("the relay closed the connection")),
    }
}

/// A relay-side failure. Carries no payload bytes and no Bound.
///
/// Public for the same reason [`WsTransport`] is: it is that transport's
/// associated error type, so it appears in the default frame path's signature.
pub struct WireError(String);

impl fmt::Display for WireError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<CoreError> for WireError {
    fn from(e: CoreError) -> WireError {
        WireError(e.to_string())
    }
}

/// [`Transport`] over the Sounding's relay socket — the default pipe, and the
/// one this crate's own [`crate::play_side`] runs every attempt on.
///
/// Sends are written straight through — no batching, so the evaluator's final
/// frame leaves before `mpc()` returns (`docs/protocol.md` §7).
///
/// Public only because it is [`ConfirmedSession`]'s default frame path and so
/// appears in its type; nothing outside this module constructs one.
pub struct WsTransport {
    relay: Arc<RelaySocket>,
    party: Party,
    /// Next sequence number we will assign, per the single outgoing direction.
    send_seq: Cell<u64>,
    /// Sequence number we require on the next incoming frame.
    recv_seq: Cell<u64>,
}

impl WsTransport {
    fn new(relay: Arc<RelaySocket>, party: Party) -> WsTransport {
        WsTransport {
            relay,
            party,
            send_seq: Cell::new(0),
            recv_seq: Cell::new(0),
        }
    }
}

impl Transport for WsTransport {
    type Error = WireError;

    async fn send(&self, _to: Party, frame: Vec<u8>) -> Result<(), WireError> {
        let seq = self.send_seq.get();
        self.send_seq.set(seq + 1);
        let envelope = Envelope {
            seq,
            from: self.party,
            payload: Opaque(frame),
        };
        let mut sink = self.relay.sink.lock().await;
        let released = self.relay.release_pending.swap(0, Ordering::SeqCst);
        if released != 0 {
            // Best effort, like the other volunteered reports: the release
            // guard has already refused any later attempt whatever the relay
            // makes of this, and a socket that cannot take it cannot take the
            // frame either.
            if let Ok(json) =
                serde_json::to_string(&ClientMsg::OutputReleased { attempt: released })
            {
                let _ = sink.send(Message::Text(json.into())).await;
            }
        }
        sink.send(Message::Binary(envelope.encode().into()))
            .await
            .map_err(|e| WireError(format!("could not send frame {seq}: {e}")))
    }

    async fn recv(&self, from: Party) -> Result<Vec<u8>, WireError> {
        let mut source = self.relay.source.lock().await;
        loop {
            let message = next_message(&mut source).await?;
            let bytes = match message {
                Message::Binary(bytes) => bytes,
                Message::Text(json) => {
                    // The only control message that can legitimately interrupt
                    // the 2PC is bad news; anything else means the relay is
                    // confused. Either way the receive cannot be satisfied.
                    return Err(WireError(format!(
                        "the relay interrupted the 2PC: {}",
                        json.as_str()
                    )));
                }
                Message::Close(_) => {
                    return Err(WireError("the relay closed the connection".into()));
                }
                _ => continue,
            };

            let envelope = Envelope::decode(&bytes)
                .map_err(|e| WireError(format!("undecodable envelope: {e}")))?;
            let expected = self.recv_seq.get();
            if envelope.from != from {
                return Err(WireError(format!(
                    "expected a frame from {from:?}, got one from {:?}",
                    envelope.from
                )));
            }
            if envelope.seq != expected {
                // polytune matches frames positionally, so a gap or a reorder is
                // a correctness failure, not something to paper over.
                return Err(WireError(format!(
                    "expected frame {expected}, got frame {}",
                    envelope.seq
                )));
            }
            self.recv_seq.set(expected + 1);
            return Ok(envelope.payload.0);
        }
    }
}

/// Any frame transport, with the attempt's [`TranscriptHasher`] wrapped around
/// it.
///
/// One copy of this bookkeeping serves both pipes: it is the layer that sees
/// every frame in both directions — the handshake's two included, since the
/// same wrapper spans `confirm` and `run` — and both parties' hashers agree
/// because the hash is per direction, not per interleaving.
///
/// Its sequence numbers are its own count of the frames it has seen, which is
/// what the transcript is defined over. They track the envelope numbering
/// underneath exactly, because a transport that reordered or dropped a frame
/// fails the receive rather than delivering it.
/// How long a comparison under way may go without a frame from the other
/// side, as in the browser (`sounding_web_run::stall`): the wait for the
/// first frame of the run is a person typing and is not held to it (only to
/// the Sounding's life, through [`ConfirmedSession::run_guarded_until`]);
/// after it the exchange is machine speed.
const FRAME_STALL_BOUND: Duration = Duration::from_secs(60);

/// `inner`, with every receive after the first bounded by
/// [`FRAME_STALL_BOUND`]: a peer or relay gone quiet mid-comparison ends the
/// attempt as a transport failure instead of holding a headless client for
/// ever. The first receive is bounded by `first_by` when there is one.
struct StallBounded<'a, T: Transport> {
    inner: &'a T,
    heard: Cell<bool>,
    /// When to stop waiting for the first frame: the end of the Sounding's
    /// life, for a caller with nobody watching. `None` waits as long as it
    /// takes.
    first_by: Option<tokio::time::Instant>,
}

impl<T: Transport> Transport for StallBounded<'_, T>
where
    T::Error: fmt::Display,
{
    type Error = String;

    async fn send(&self, to: Party, frame: Vec<u8>) -> Result<(), String> {
        self.inner.send(to, frame).await.map_err(|e| e.to_string())
    }

    async fn recv(&self, from: Party) -> Result<Vec<u8>, String> {
        if !self.heard.get() {
            let first = self.inner.recv(from);
            let frame = match self.first_by {
                None => first.await,
                Some(deadline) => match tokio::time::timeout_at(deadline, first).await {
                    Ok(frame) => frame,
                    Err(_) => {
                        return Err(
                            "the other side sent nothing before the Sounding ran out of time"
                                .into(),
                        );
                    }
                },
            }
            .map_err(|e| e.to_string())?;
            self.heard.set(true);
            return Ok(frame);
        }
        match tokio::time::timeout(FRAME_STALL_BOUND, self.inner.recv(from)).await {
            Ok(frame) => frame.map_err(|e| e.to_string()),
            Err(_) => Err(format!(
                "the other side sent nothing for {}s during the comparison",
                FRAME_STALL_BOUND.as_secs()
            )),
        }
    }
}

struct Recorded<T: Transport> {
    inner: T,
    party: Party,
    send_seq: Cell<u64>,
    recv_seq: Cell<u64>,
    transcript: RefCell<TranscriptHasher>,
}

impl<T: Transport> Recorded<T> {
    fn new(inner: T, party: Party) -> Recorded<T> {
        Recorded {
            inner,
            party,
            send_seq: Cell::new(0),
            recv_seq: Cell::new(0),
            transcript: RefCell::new(TranscriptHasher::new()),
        }
    }

    fn transcript_hash(&self, sounding_id: &str, attempt: u32) -> TranscriptHash {
        self.transcript.borrow().finish(sounding_id, attempt)
    }
}

impl<T: Transport> Transport for Recorded<T> {
    type Error = T::Error;

    async fn send(&self, to: Party, frame: Vec<u8>) -> Result<(), T::Error> {
        let seq = self.send_seq.get();
        self.send_seq.set(seq + 1);
        self.transcript.borrow_mut().record(self.party, seq, &frame);
        self.inner.send(to, frame).await
    }

    async fn recv(&self, from: Party) -> Result<Vec<u8>, T::Error> {
        let frame = self.inner.recv(from).await?;
        let seq = self.recv_seq.get();
        self.recv_seq.set(seq + 1);
        self.transcript.borrow_mut().record(from, seq, &frame);
        Ok(frame)
    }
}

#[cfg(test)]
mod tests {
    use futures_util::FutureExt;
    use tokio::sync::{Mutex, mpsc};

    use super::*;

    /// An in-memory pipe: what `tx` sends, `recv` returns.
    struct Pipe(Mutex<mpsc::UnboundedReceiver<Vec<u8>>>);

    impl Transport for Pipe {
        type Error = String;

        async fn send(&self, _to: Party, _frame: Vec<u8>) -> Result<(), String> {
            Ok(())
        }

        async fn recv(&self, _from: Party) -> Result<Vec<u8>, String> {
            self.0.lock().await.recv().await.ok_or("gone".into())
        }
    }

    /// The first frame of a run is a person typing and may take any time;
    /// once it is in, a quiet pipe is a stall. Time is paused, and nothing
    /// here waits on real I/O, so the runtime's jumps are the bound's.
    #[tokio::test(start_paused = true)]
    async fn the_first_frame_may_take_any_time_and_a_later_one_may_not() {
        let (tx, rx) = mpsc::unbounded_channel();
        let pipe = Pipe(Mutex::new(rx));
        let stalled = StallBounded {
            inner: &pipe,
            heard: Cell::new(false),
            first_by: None,
        };

        let first = stalled.recv(Party::Respondent);
        tokio::pin!(first);
        tokio::time::advance(FRAME_STALL_BOUND * 10).await;
        assert!((&mut first).now_or_never().is_none(), "still waiting");
        tx.send(vec![1]).expect("open");
        assert_eq!(first.await, Ok(vec![1]));

        tx.send(vec![2]).expect("open");
        assert_eq!(stalled.recv(Party::Respondent).await, Ok(vec![2]));

        // Bounded past the stall bound, so a missing one fails here instead
        // of hanging.
        let quiet = tokio::time::timeout(FRAME_STALL_BOUND * 2, stalled.recv(Party::Respondent))
            .await
            .expect("the stall bound ended the read");
        assert!(
            quiet
                .as_ref()
                .is_err_and(|e| e.contains("sent nothing for 60s")),
            "{quiet:?}"
        );
        drop(tx);
    }

    /// With a deadline, the first frame may take any time *up to it*, and the
    /// frames after it are held to the stall bound, not to the deadline.
    #[tokio::test(start_paused = true)]
    async fn the_first_frame_waits_only_until_the_deadline() {
        let (tx, rx) = mpsc::unbounded_channel();
        let pipe = Pipe(Mutex::new(rx));
        let life = Duration::from_secs(3600);
        let deadline = tokio::time::Instant::now() + life;
        let stalled = StallBounded {
            inner: &pipe,
            heard: Cell::new(false),
            first_by: Some(deadline),
        };

        // Bounded past the deadline, so a missing one fails here instead of
        // hanging.
        let quiet = tokio::time::timeout(life * 2, stalled.recv(Party::Respondent))
            .await
            .expect("the deadline ended the read");
        assert!(
            quiet
                .as_ref()
                .is_err_and(|e| e.contains("before the Sounding ran out of time")),
            "{quiet:?}"
        );
        assert!(tokio::time::Instant::now() >= deadline, "gave up early");

        // A first frame inside the deadline is taken, and a later one is
        // held to the stall bound even past the deadline.
        let late = tokio::time::Instant::now() + life;
        let stalled = StallBounded {
            inner: &pipe,
            heard: Cell::new(false),
            first_by: Some(late),
        };
        tx.send(vec![1]).expect("open");
        assert_eq!(stalled.recv(Party::Respondent).await, Ok(vec![1]));
        tokio::time::advance(life * 2).await;
        let second = stalled.recv(Party::Respondent);
        tokio::pin!(second);
        assert!(
            (&mut second).now_or_never().is_none(),
            "a passed deadline does not end a read after the first"
        );
        tx.send(vec![2]).expect("open");
        assert_eq!(second.await, Ok(vec![2]));
        drop(tx);
    }
}
