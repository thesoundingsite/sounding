//! The splicing relay — the PAKE's acceptance headline.
//!
//! `tests/native_client.rs` proves a client refuses a code it does not share
//! with its peer, and refuses a frame a relay altered. Neither of those is the
//! claim the PAKE actually makes. The claim is about a relay that does not
//! merely mangle bytes but **plays the counterparty**: it terminates each
//! honest client's connection, runs the PAKE against each side itself with a
//! code it guessed, and splices the two half-conversations together —
//! re-encrypting every engine frame from one channel into the other so that
//! neither human can tell. That is the attack the PAKE exists to stop, and the
//! deferred-splice analysis in `docs/protocol.md` §6 is its statement.
//!
//! This file builds that relay out of `crates/protocol` directly — the same
//! [`Handshake`], the same [`SessionKeys`], the same envelope codec an honest
//! client uses — and runs two real [`connect_and_run`] clients through it.
//! What it asserts:
//!
//! 1. **Both clients abort before any engine frame is sent.** The harness sees
//!    every frame either honest client put on the wire, and none of them
//!    reaches [`FIRST_SEALED_SEQ`]: zero polytune traffic, so neither Bound was
//!    ever near the engine.
//! 2. **Each client surfaces the mismatch**, [`CoreError::CodeMismatch`] —
//!    not a transport failure, which is the difference between the
//!    codes-didn't-match screen and a network-flake screen.
//! 3. **No retry and no ack.** A code is not a flake: retrying would spend the
//!    Sounding's metered attempts and hand the relay another free guess.
//! 4. **The splice never happens.** The relay's own key confirmation fails on
//!    both sides, so it never reaches the re-encrypting forwarder it is fully
//!    equipped to run.
//!
//! And the deferred variant — a relay that behaves itself through the
//! handshake and turns hostile afterwards: it cannot. Having forwarded the
//! PAKE honestly it holds no key, so a frame of its own making, however well
//! formed, does not open. The victim calls it a deviation rather than making
//! silent progress.
//!
//! The same attack is also run against step 1 on its own
//! ([`sounding_client::native_client::confirm`]), which is where the refusal
//! lives: `code_mismatch` is `confirm`'s alone, so the relay is turned away
//! before a `ConfirmedSession` exists for anything to run over, and before
//! either shell would have drawn a Bound screen.
//!
//! The relay here is the attacker and may of course *use* the code it guessed.
//! It never learns the honest one, and nothing it records is the honest one.
#![cfg(feature = "native")]

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use sounding_client::native_client::{Ended, connect_and_run};
use sounding_core::{Code, CoreError, Party};
use sounding_protocol::{
    ClientMsg, Envelope, FIRST_ATTEMPT, FIRST_SEALED_SEQ, Handshake, HandshakeError, Opaque,
    PAKE_CONFIRM_SEQ, PAKE_SEQ, Role, ServerMsg, SessionKeys, SoundingState,
};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::{WebSocketStream, accept_async, tungstenite::Message};

const CREATOR_KEY: &str = "creator-key";
const JOIN_SECRET: &str = "join-secret";
const SOUNDING_ID: &str = "spliced";

const CEILING: u64 = 250_000;
const FLOOR: u64 = 100_000;

/// The code the two humans agreed on out of band, and never told the relay.
const HONEST_CODE: &str = "anchor bagel cactus dagger";

/// The relay's guess: one word out. A 4-word code is 32 bits, so this is as
/// close as an online guesser realistically gets — and being close buys
/// nothing, which is the property under test.
const GUESSED_CODE: &str = "anchor bagel cactus donkey";

type Socket = WebSocketStream<TcpStream>;

fn code(text: &str) -> Code {
    Code::new(text).expect("a non-empty code")
}

/// Which attack the relay runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Attack {
    /// Terminate both connections and play PAKE counterparty to each side with
    /// a guessed code, splicing the two channels together if it works.
    Splice,
    /// Forward the handshake honestly, then substitute a frame of the relay's
    /// own making for the first engine frame — the deferred splice.
    PassThenInject,
}

/// Everything the relay saw the honest clients do. The harness's whole
/// evidence base, and deliberately made of metadata: sequence numbers, party
/// labels and attempt numbers, never a payload and never a code.
#[derive(Default)]
struct Observed {
    /// `(sender, envelope seq)` for every binary frame an honest client sent.
    frames: Vec<(Party, u64)>,
    /// Every `handshake_failed` report, with the attempt it named.
    reports: Vec<(Party, u32)>,
    /// Every `confirmed` report, with the attempt it named. A relay that has to
    /// guess must never see one: it is what a client sends when its
    /// counterparty proved it holds the same code.
    confirmations: Vec<(Party, u32)>,
    /// Every `result_ack`. A failed handshake must produce none.
    acks: Vec<Party>,
    /// Set if the relay's own key confirmation ever succeeded against an
    /// honest client — i.e. if it guessed the code and the splice was on.
    spliced: bool,
}

impl Observed {
    /// Frames at or past [`FIRST_SEALED_SEQ`]: the polytune traffic. A failed
    /// handshake must produce none of it.
    fn engine_frames(&self) -> usize {
        self.frames
            .iter()
            .filter(|(_, seq)| *seq >= FIRST_SEALED_SEQ)
            .count()
    }
}

struct Relay {
    url: String,
    observed: Arc<Mutex<Observed>>,
    /// Authenticated connections served, across all attempts. Two per attempt,
    /// so this is how a retry becomes visible.
    connections: Arc<AtomicU32>,
}

impl Relay {
    fn observed(&self) -> std::sync::MutexGuard<'_, Observed> {
        self.observed.lock().expect("observations")
    }
}

async fn start_relay(attack: Attack) -> Relay {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("local addr");
    let observed: Arc<Mutex<Observed>> = Arc::new(Mutex::new(Observed::default()));
    let connections = Arc::new(AtomicU32::new(0));
    let relay = Relay {
        url: format!("ws://{addr}/api/soundings/{SOUNDING_ID}/ws"),
        observed: observed.clone(),
        connections: connections.clone(),
    };
    tokio::spawn(async move {
        // Rounds, not one shot: a client that treats the attack as a network
        // failure would reconnect, and this test would rather observe that
        // than deadlock on an unaccepted socket.
        let mut attempt = FIRST_ATTEMPT;
        loop {
            attempt_round(&listener, attack, attempt, &observed, &connections).await;
            attempt += 1;
        }
    });
    relay
}

/// Serves one attempt: accept both parties, welcome them into `RUNNING`, then
/// run the attack.
async fn attempt_round(
    listener: &TcpListener,
    attack: Attack,
    attempt: u32,
    observed: &Arc<Mutex<Observed>>,
    connections: &AtomicU32,
) {
    let (a, b) = tokio::join!(
        accept_party(listener, connections),
        accept_party(listener, connections)
    );
    let (mut a, party_a) = a;
    let (mut b, _) = b;
    let party_b = party_a.peer();

    for (socket, party) in [(&mut a, party_a), (&mut b, party_b)] {
        control(
            socket,
            &ServerMsg::Welcome {
                party,
                state: SoundingState::Lobby,
                peer_present: true,
                role: Role::of(party, Role::Ceiling),
                attempt,
                expires_in_seconds: 3600,
            },
        )
        .await;
        control(
            socket,
            &ServerMsg::State {
                state: SoundingState::Running,
                attempt,
            },
        )
        .await;
    }

    match attack {
        Attack::Splice => splice_round(&mut a, party_a, &mut b, party_b, attempt, observed).await,
        Attack::PassThenInject => pass_then_inject_round(&mut a, party_a, &mut b, observed).await,
    }
}

/// The splice: play counterparty to each side with the guessed code, and — if
/// both confirmations somehow succeed — forward engine frames between the two
/// channels, re-encrypting each one.
async fn splice_round(
    a: &mut Socket,
    party_a: Party,
    b: &mut Socket,
    party_b: Party,
    attempt: u32,
    observed: &Arc<Mutex<Observed>>,
) {
    let guessed = code(GUESSED_CODE);
    // Both halves at once: each honest client is waiting on the relay's own
    // PAKE message before it will send its confirmation, so running them in
    // sequence would deadlock the second one behind the first.
    let (keys_a, keys_b) = tokio::join!(
        terminate(a, party_a, attempt, &guessed, observed),
        terminate(b, party_b, attempt, &guessed, observed),
    );

    match (keys_a, keys_b) {
        (Ok(keys_a), Ok(keys_b)) => {
            observed.lock().expect("observations").spliced = true;
            forward_reencrypted(a, party_a, keys_a, b, party_b, keys_b, observed).await;
        }
        _ => {
            // The guess was wrong, so there are no channels to splice. Keep
            // reading both sockets so the clients' parting `handshake_failed`
            // messages are observed rather than raced.
            tokio::join!(drain(a, party_a, observed), drain(b, party_b, observed));
        }
    }
}

/// Plays the honest client's counterparty for one attempt: consumes its
/// [`PAKE_SEQ`] and [`PAKE_CONFIRM_SEQ`] frames and answers each with the
/// relay's own, built from the code it guessed.
///
/// Fails with [`HandshakeError::CodeMismatch`] when the guess was wrong, which
/// is the same answer the honest client on the other end of this exchange is
/// getting — one online guess per handshake, and no way to tell how close it
/// was.
async fn terminate(
    socket: &mut Socket,
    client: Party,
    attempt: u32,
    guessed: &Code,
    observed: &Mutex<Observed>,
) -> Result<SessionKeys, HandshakeError> {
    // The relay impersonates the client's peer, which is also the SPAKE2 side
    // the client expects to hear from.
    let (handshake, message) = Handshake::start(client.peer(), SOUNDING_ID, attempt, guessed)?;

    let peer_message = expect_frame(socket, client, PAKE_SEQ, observed).await?;
    send_frame(socket, client.peer(), PAKE_SEQ, message).await;
    let (confirming, tag) = handshake.confirm(&peer_message)?;

    let peer_tag = expect_frame(socket, client, PAKE_CONFIRM_SEQ, observed).await?;
    send_frame(socket, client.peer(), PAKE_CONFIRM_SEQ, tag).await;
    confirming.finish(&peer_tag)
}

/// The splice proper: every engine frame is opened on the channel it arrived
/// on and re-sealed on the other, so two clients holding *different* codes
/// would run a whole Sounding through the relay without noticing.
///
/// Never reached while the relay has to guess: `splice_round` only calls it
/// when both key confirmations succeeded. It exists so the harness is the
/// attack rather than a description of it — the test's assertion that this
/// code never ran is only worth something because it could have.
async fn forward_reencrypted(
    a: &mut Socket,
    party_a: Party,
    keys_a: SessionKeys,
    b: &mut Socket,
    party_b: Party,
    keys_b: SessionKeys,
    observed: &Mutex<Observed>,
) {
    let (mut seq_a, mut seq_b) = (FIRST_SEALED_SEQ, FIRST_SEALED_SEQ);
    loop {
        let (frame, from_a) = tokio::select! {
            frame = next_frame(a, party_a, observed) => (frame, true),
            frame = next_frame(b, party_b, observed) => (frame, false),
        };
        let Some(envelope) = frame else { return };
        let (source, target, seq) = if from_a {
            (&keys_a, &keys_b, &mut seq_a)
        } else {
            (&keys_b, &keys_a, &mut seq_b)
        };
        let Ok(plaintext) = source.open(*seq, &envelope.payload.0) else {
            return;
        };
        let resealed = target.seal(*seq, &plaintext);
        *seq += 1;
        let (target_socket, from) = if from_a {
            (&mut *b, party_a)
        } else {
            (&mut *a, party_b)
        };
        send_frame(target_socket, from, envelope.seq, resealed).await;
    }
}

/// The deferred splice: forward the handshake byte for byte, then substitute a
/// frame of the relay's own making for the first engine frame.
///
/// The relay is well behaved right up until it is not — which is precisely the
/// attack a lobby SAS cannot stop, because its words are compared after the
/// numbers are already in. Here the frame it injects is not garbage: it is a
/// valid ChaCha20-Poly1305 ciphertext, sealed at the right sequence number,
/// under a channel the relay derived from a code it guessed. Nothing about it
/// is malformed. It simply is not the channel the honest pair confirmed,
/// which is the whole difference.
async fn pass_then_inject_round(
    a: &mut Socket,
    party_a: Party,
    b: &mut Socket,
    observed: &Mutex<Observed>,
) {
    let party_b = party_a.peer();
    let mut injected = false;
    loop {
        let (frame, from_a) = tokio::select! {
            frame = next_frame(a, party_a, observed) => (frame, true),
            frame = next_frame(b, party_b, observed) => (frame, false),
        };
        let Some(envelope) = frame else { return };
        let payload = if !injected && envelope.seq >= FIRST_SEALED_SEQ {
            injected = true;
            forged(envelope.from, envelope.seq)
        } else {
            envelope.payload.0
        };
        let target = if from_a { &mut *b } else { &mut *a };
        send_frame(target, envelope.from, envelope.seq, payload).await;
    }
}

/// A well-formed sealed frame under a channel the relay built for itself out
/// of the code it guessed, addressed as `from`'s frame `seq`.
fn forged(from: Party, seq: u64) -> Vec<u8> {
    let guessed = code(GUESSED_CODE);
    let (initiator, msg_i) =
        Handshake::start(Party::Initiator, SOUNDING_ID, FIRST_ATTEMPT, &guessed)
            .expect("the relay's own handshake starts");
    let (respondent, msg_r) =
        Handshake::start(Party::Respondent, SOUNDING_ID, FIRST_ATTEMPT, &guessed)
            .expect("the relay's own handshake starts");
    let (initiator, tag_i) = initiator.confirm(&msg_r).expect("well-formed");
    let (respondent, tag_r) = respondent.confirm(&msg_i).expect("well-formed");
    let keys = match from {
        Party::Initiator => initiator.finish(&tag_r),
        Party::Respondent => respondent.finish(&tag_i),
    }
    .expect("the relay agrees with itself about its own code");
    keys.seal(seq, b"a frame of the relay's own making")
}

/// Reads binary frames until the socket goes, recording control messages on
/// the way. Returns the envelope, or `None` once the client has gone.
async fn next_frame(
    socket: &mut Socket,
    from: Party,
    observed: &Mutex<Observed>,
) -> Option<Envelope> {
    loop {
        match socket.next().await {
            Some(Ok(Message::Binary(bytes))) => {
                let envelope = Envelope::decode(&bytes).expect("an honest client's envelope");
                observed
                    .lock()
                    .expect("observations")
                    .frames
                    .push((from, envelope.seq));
                return Some(envelope);
            }
            Some(Ok(Message::Text(json))) => record_control(&json, from, observed),
            Some(Ok(Message::Close(_))) | Some(Err(_)) | None => return None,
            Some(Ok(_)) => {}
        }
    }
}

/// [`next_frame`], but a client that leaves mid-handshake is a handshake
/// failure rather than an end of stream.
async fn expect_frame(
    socket: &mut Socket,
    from: Party,
    seq: u64,
    observed: &Mutex<Observed>,
) -> Result<Vec<u8>, HandshakeError> {
    let envelope = next_frame(socket, from, observed)
        .await
        .ok_or(HandshakeError::MalformedHandshake)?;
    assert_eq!(
        envelope.seq, seq,
        "{from:?} numbered its handshake frames differently from the frozen contract"
    );
    assert_eq!(envelope.from, from, "the envelope claims the wrong sender");
    Ok(envelope.payload.0)
}

async fn drain(socket: &mut Socket, from: Party, observed: &Mutex<Observed>) {
    while next_frame(socket, from, observed).await.is_some() {}
}

/// Records what an honest client said on the control channel.
/// `handshake_failed` and `confirmed` each carry the attempt and nothing else,
/// which is all there is to record.
fn record_control(json: &str, from: Party, observed: &Mutex<Observed>) {
    let mut observed = observed.lock().expect("observations");
    match serde_json::from_str(json) {
        Ok(ClientMsg::HandshakeFailed { attempt }) => observed.reports.push((from, attempt)),
        Ok(ClientMsg::Confirmed { attempt }) => observed.confirmations.push((from, attempt)),
        Ok(ClientMsg::ResultAck { .. }) => observed.acks.push(from),
        _ => {}
    }
}

async fn send_frame(socket: &mut Socket, from: Party, seq: u64, payload: Vec<u8>) {
    let envelope = Envelope {
        seq,
        from,
        payload: Opaque(payload),
    };
    let _ = socket.send(Message::Binary(envelope.encode().into())).await;
}

async fn accept_party(listener: &TcpListener, connections: &AtomicU32) -> (Socket, Party) {
    let (stream, _) = listener.accept().await.expect("accept");
    let mut socket = accept_async(stream).await.expect("handshake");
    let hello = loop {
        match socket.next().await {
            Some(Ok(Message::Text(json))) => {
                break serde_json::from_str::<ClientMsg>(&json).expect("hello");
            }
            Some(Ok(_)) => {}
            _ => panic!("connection closed before Hello"),
        }
    };
    let ClientMsg::Hello { token } = hello else {
        panic!("first message must be Hello");
    };
    let party = match token.as_str() {
        CREATOR_KEY => Party::Initiator,
        JOIN_SECRET => Party::Respondent,
        other => panic!("unknown token: {other}"),
    };
    connections.fetch_add(1, Ordering::SeqCst);
    (socket, party)
}

async fn control(socket: &mut Socket, msg: &ServerMsg) {
    let json = serde_json::to_string(msg).expect("serialize");
    socket.send(Message::Text(json.into())).await.expect("send");
}

/// Both honest clients, holding the same code — the one the relay is guessing
/// at.
async fn honest_pair(url: &str) -> (Result<bool, CoreError>, Result<bool, CoreError>) {
    let shared = code(HONEST_CODE);
    tokio::join!(
        connect_and_run(
            url,
            SOUNDING_ID,
            CREATOR_KEY,
            Party::Initiator,
            CEILING,
            &shared,
        ),
        connect_and_run(
            url,
            SOUNDING_ID,
            JOIN_SECRET,
            Party::Respondent,
            FLOOR,
            &shared,
        ),
    )
}

/// Waits out the short race between a client returning and the relay reading
/// the message it sent on its way out.
async fn wait_for_reports(relay: &Relay, wanted: usize) {
    for _ in 0..200 {
        if relay.observed().reports.len() >= wanted {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the relay never saw {wanted} handshake failures");
}

#[tokio::test]
async fn a_splicing_relay_is_refused_before_a_single_engine_frame() {
    let relay = start_relay(Attack::Splice).await;
    let (initiator, respondent) =
        tokio::time::timeout(Duration::from_secs(60), honest_pair(&relay.url))
            .await
            .expect("a spliced handshake must fail the attempt, not stall it");

    // 2 — each client surfaces the mismatch, which is the codes-didn't-match
    // screen rather than a network-error screen.
    for (who, result) in [("Initiator", initiator), ("Respondent", respondent)] {
        let error = result.expect_err(&format!("{who} must not obtain a result bit"));
        assert_eq!(
            error,
            CoreError::CodeMismatch,
            "{who} met a splicing relay and did not call it a code mismatch"
        );
        assert_eq!(error.kind(), "code_mismatch", "{who}");
        // 3 — a code is not a flake.
        assert!(!error.is_retryable(), "{who}");
    }

    wait_for_reports(&relay, 2).await;
    let observed = relay.observed();

    // 1 — the headline. Zero polytune traffic on a failed handshake: no Bound
    // was ever handed to an engine, and the relay learned nothing but that its
    // guess was wrong.
    assert_eq!(
        observed.engine_frames(),
        0,
        "an engine frame reached a splicing relay: {:?}",
        observed.frames
    );
    assert_eq!(
        observed.frames.len(),
        4,
        "each side should have sent exactly the two handshake frames: {:?}",
        observed.frames
    );

    // 4 — the splice never happened: the relay's own confirmations failed, so
    // it never reached its re-encrypting forwarder.
    assert!(
        !observed.spliced,
        "the relay confirmed a channel it should not have"
    );

    // 3, again, from the relay's side: no retry, and nothing to ack.
    assert_eq!(
        relay.connections.load(Ordering::SeqCst),
        2,
        "a spliced handshake must not be retried as if it were a network failure"
    );
    assert!(
        observed.acks.is_empty(),
        "nothing ran, so nothing may have been acked"
    );

    // Both sides told the relay the handshake failed, naming the attempt and
    // nothing else — what keeps a typo from spending a metered attempt.
    assert_eq!(observed.reports.len(), 2);
    for (party, attempt) in &observed.reports {
        assert_eq!(*attempt, FIRST_ATTEMPT, "{party:?} named the wrong attempt");
    }
    assert_ne!(
        observed.reports[0].0, observed.reports[1].0,
        "one report per party"
    );
}

/// Step 1 alone, against the relay in the middle: the shell's `confirm()`,
/// with no Bound anywhere in the call and no `run` to reach.
async fn confirm_only(url: &str, token: &str, party: Party) -> Result<(), Ended> {
    sounding_client::native_client::confirm(url, SOUNDING_ID, token, party, &code(HONEST_CODE))
        .await
        .map(|session| {
            // Unreachable while the relay has to guess, and written as a value
            // rather than a comment: a session here would be a channel the
            // attacker is sitting inside, and every assertion below would be
            // about nothing. Dropping it is what the shell's `free()` does.
            drop(session);
        })
}

#[tokio::test]
async fn the_splice_is_refused_by_confirm_itself_and_run_is_never_reached() {
    // The PAKE headline, run against the two-step transaction. The refusal
    // happens in step 1: the mismatch is `confirm`'s alone, so the attacker
    // meets it before the shell has drawn a Bound screen, before a
    // `ConfirmedSession` exists to call `run` on, and before a single engine
    // frame.
    //
    // The claim the split adds is that last one made sharper: a failed step 1
    // constructs nothing at all, so the Bound is not merely unsent — it was
    // never asked for.
    let relay = start_relay(Attack::Splice).await;
    let (initiator, respondent) = tokio::time::timeout(Duration::from_secs(60), async {
        tokio::join!(
            confirm_only(&relay.url, CREATOR_KEY, Party::Initiator),
            confirm_only(&relay.url, JOIN_SECRET, Party::Respondent),
        )
    })
    .await
    .expect("a spliced confirmation must fail the attempt, not stall it");

    for (who, result) in [("Initiator", initiator), ("Respondent", respondent)] {
        let ended = result.expect_err(&format!("{who} must not obtain a confirmed channel"));
        // `Ended::Over`, not `Retry`: a code is not a flake, and a retry loop
        // that reconnected would be spending the Sounding's metered attempts
        // to hand the relay another free guess.
        assert!(
            matches!(ended, Ended::Over(_)),
            "{who} would have reconnected into another guess"
        );
        let error = ended.into_error();
        assert_eq!(
            error,
            CoreError::CodeMismatch,
            "{who} met a splicing relay and did not call it a code mismatch"
        );
        // The shell renders this bucket as step 1's mismatch screen; a
        // transport error would render as a network-flake screen, which is the
        // distinction the acceptance criterion is actually about.
        assert_eq!(error.kind(), "code_mismatch", "{who}");
        assert!(!error.is_retryable(), "{who}");
    }

    wait_for_reports(&relay, 2).await;
    let observed = relay.observed();

    assert_eq!(
        observed.engine_frames(),
        0,
        "an engine frame reached a splicing relay: {:?}",
        observed.frames
    );
    assert_eq!(
        observed.frames.len(),
        4,
        "step 1 is two frames per side and nothing else: {:?}",
        observed.frames
    );
    assert!(
        !observed.spliced,
        "the relay confirmed a channel it should not have"
    );
    // The confirmation report is the failure report's mirror, and it is not
    // owed here: an attacker that could collect one would be an attacker that
    // had guessed.
    assert!(
        observed.confirmations.is_empty(),
        "a client told a splicing relay its key confirmation succeeded"
    );
    assert_eq!(
        relay.connections.load(Ordering::SeqCst),
        2,
        "one connection per party, and no second guess"
    );
    assert!(
        observed.acks.is_empty(),
        "nothing ran, so nothing may have been acked"
    );
    assert_eq!(observed.reports.len(), 2);
    for (party, attempt) in &observed.reports {
        assert_eq!(*attempt, FIRST_ATTEMPT, "{party:?} named the wrong attempt");
    }
}

#[tokio::test]
async fn a_relay_that_forwarded_the_handshake_honestly_cannot_splice_afterwards() {
    // The deferred splice. `crates/core`'s tests prove a tampered frame is
    // refused at the unit level; this proves it from the relay's own position,
    // with a frame that is not tampered with at all — one the relay built
    // itself, correctly sealed under a channel it derived from a guessed code.
    // Passing the handshake through honestly bought the relay nothing: it holds
    // no key, and there is no later moment at which it can acquire one.
    let relay = start_relay(Attack::PassThenInject).await;
    let shared = code(HONEST_CODE);
    let initiator = connect_and_run(
        &relay.url,
        SOUNDING_ID,
        CREATOR_KEY,
        Party::Initiator,
        CEILING,
        &shared,
    );
    let respondent = connect_and_run(
        &relay.url,
        SOUNDING_ID,
        JOIN_SECRET,
        Party::Respondent,
        FLOOR,
        &shared,
    );
    tokio::pin!(initiator, respondent);

    // Only the party the forged frame reaches learns anything; its peer sees a
    // socket die and goes on reconnecting, so the first result back is the one
    // this test is about.
    let refused = tokio::time::timeout(Duration::from_secs(120), async {
        tokio::select! {
            result = &mut initiator => result,
            result = &mut respondent => result,
        }
    })
    .await
    .expect("a forged frame must fail the attempt, not stall it");

    let error = refused.expect_err("a forged frame must not yield a result bit");
    assert!(
        matches!(error, CoreError::CounterpartyDeviation { .. }),
        "expected a deviation, got {error}"
    );
    assert_eq!(error.kind(), "counterparty_deviation");
    assert!(
        !error.is_retryable(),
        "retrying would hand the relay another frame to forge"
    );

    let observed = relay.observed();
    // The handshake really did pass honestly this time — the engine traffic
    // that follows it is what makes this the *deferred* splice rather than the
    // one above.
    assert!(
        observed.engine_frames() > 0,
        "the honest handshake did not complete, so nothing was deferred"
    );
    assert!(
        observed.reports.is_empty(),
        "a deviation after key confirmation is not a code failure and must not \
         be reported as one — it would spend the pair's guessing budget"
    );
    assert!(
        observed.acks.is_empty(),
        "a forged frame must not produce a result anybody acks"
    );
}
