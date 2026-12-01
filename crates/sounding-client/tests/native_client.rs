//! Drives two headless clients through a Sounding against a stand-in relay.
//!
//! The stand-in implements only what `crates/protocol` freezes — Hello/Welcome,
//! the RUNNING transition, verbatim binary forwarding, and COMPLETED on two
//! acks — plus the one behaviour the reconnect loop exists for: dying
//! mid-attempt and coming back on the same port. The same clients also run
//! against the real `relayd`; this test exists so the wire half of
//! `connect_and_run` is not shipped unexercised.
#![cfg(feature = "native")]

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use sounding_client::native_client::{
    Ended, LEAVE_WAIT, confirm_within, connect_and_run, join_within_with_roots,
};
use sounding_core::{Code, CoreError, Party, Sas};
use sounding_protocol::{
    ClientMsg, Envelope, FIRST_ATTEMPT, FIRST_SEALED_SEQ, MAX_ATTEMPTS, Opaque, Role, ServerMsg,
    SoundingState, TranscriptHash, TranscriptHasher, verify_result_ack_mac,
};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::{WebSocketStream, accept_async, tungstenite::Message};

const CREATOR_KEY: &str = "creator-key";
const JOIN_SECRET: &str = "join-secret";
const SOUNDING_ID: &str = "test";

type Socket = WebSocketStream<TcpStream>;

/// The acks the stand-in relay collected, in arrival order, so a test can
/// check what the clients actually sent.
type Acks = Arc<Mutex<Vec<(Party, u32, TranscriptHash)>>>;

/// The `ClientMsg::HandshakeFailed` messages the stand-in relay collected —
/// the signal relayd needs to keep a typo from spending a metered attempt.
type HandshakeFailures = Arc<Mutex<Vec<(Party, u32)>>>;

/// The `ClientMsg::Confirmed` messages the stand-in relay collected, each with
/// the number of binary frames it had forwarded when the message arrived. A
/// confirmation must land while that count is still the handshake's own, which
/// is how the test proves nothing engine-shaped preceded it.
type Confirmations = Arc<Mutex<Vec<(Party, u32, usize)>>>;

/// The `ClientMsg::Confirmed` text frames exactly as they arrived, unparsed.
/// The typed record above says what the client meant; this says what it wrote,
/// which is the only way to check that the message carries the attempt and
/// *nothing else*.
type ConfirmedJson = Arc<Mutex<Vec<String>>>;

/// What the stand-in forwarded, one entry per attempt it served.
type Wire = Arc<Mutex<Vec<AttemptWire>>>;

/// Binary frames one attempt's handshake spends: two per direction
/// (`sounding_protocol::pake`).
const HANDSHAKE_FRAMES: usize = 4;

/// The binary frames of one attempt, as the relay in the middle saw them.
///
/// Deliberately made of metadata plus the handshake's own two frames: sequence
/// numbers, party labels, and a transcript hash. No engine payload is kept —
/// a Sounding is megabytes of ciphertext and no test needs the bytes.
#[derive(Default)]
struct AttemptWire {
    /// `(sender, envelope seq)` for every frame, in arrival order.
    frames: Vec<(Party, u64)>,
    /// The same frames, hashed the way `crates/protocol` says a transcript is
    /// hashed: from frame zero, the handshake's included. This is the relay's
    /// own answer to "what should these two be acking", derived from the wire
    /// rather than from either client's bookkeeping.
    transcript: TranscriptHasher,
    /// The handshake frames themselves, so a test can prove a retry re-drew
    /// them rather than replaying a failed attempt's.
    handshake_frames: Vec<(Party, u64, Vec<u8>)>,
}

impl AttemptWire {
    /// The sequence numbers one party's frames carried, in order.
    fn seqs_from(&self, party: Party) -> Vec<u64> {
        self.frames
            .iter()
            .filter(|(from, _)| *from == party)
            .map(|(_, seq)| *seq)
            .collect()
    }
}

/// Everything the stand-in relay recorded, shared with the test that started
/// it.
#[derive(Clone, Default)]
struct Log {
    acks: Acks,
    handshake_failures: HandshakeFailures,
    confirmations: Confirmations,
    confirmed_json: ConfirmedJson,
    wire: Wire,
    /// When a [`Behaviour::Linger`] round dropped its two sockets.
    closed_at: Arc<Mutex<Option<Instant>>>,
}

impl Log {
    /// Files one relayed frame against the attempt it belongs to. The sender is
    /// the envelope's own — the label both clients hash the frame under.
    fn record_frame(&self, attempt: u32, bytes: &[u8]) {
        let envelope = Envelope::decode(bytes).expect("the clients send real envelopes");
        let mut wire = self.wire.lock().expect("wire log");
        let attempt = &mut wire[(attempt - FIRST_ATTEMPT) as usize];
        attempt.frames.push((envelope.from, envelope.seq));
        attempt
            .transcript
            .record(envelope.from, envelope.seq, &envelope.payload.0);
        if envelope.seq < FIRST_SEALED_SEQ {
            attempt
                .handshake_frames
                .push((envelope.from, envelope.seq, envelope.payload.0));
        }
    }
}

/// How the stand-in behaves on one attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Behaviour {
    /// Forward everything and announce `COMPLETED` once both parties ack.
    Complete,
    /// Drop both sockets after forwarding `after_frames` binary frames, the way
    /// a `kill -9`'d relay would. The listener stays bound, so the clients'
    /// reconnect finds a relay again.
    Die { after_frames: usize },
    /// Welcome both parties into `LOBBY` and never start the attempt, the way a
    /// relay would when one side has gone for good.
    StayInTheLobby,
    /// Forward everything, but flip a byte inside the payload of the binary
    /// frame after the first `after_frames` — a relay that meddles with a
    /// sealed engine frame. The handshake is the first four binary frames of
    /// an attempt (two per direction), so anything above that is engine
    /// traffic, and the client it reaches must refuse to open it.
    Tamper { after_frames: usize },
    /// Forward everything like [`Behaviour::Complete`], but once both clients
    /// have left, hold both sockets open for `millis` before dropping them —
    /// the time relayd spends on its own bookkeeping between reading a
    /// client's goodbye and closing that client's socket.
    Linger { millis: u64 },
    /// Forward everything like [`Behaviour::Complete`], but Welcome each
    /// party with the role the Initiator did *not* choose: a relay lying about
    /// roles, to both sides at once so the two circuits still agree.
    SwapRoles,
    /// Forward everything and take both acks, then drop both sockets without
    /// announcing `COMPLETED`: a relay that dies after the comparison, with
    /// the bit already in both clients' hands. Waiting for both acks first
    /// means neither client can still have an engine frame in flight.
    DropAfterAcks,
}

/// Everything a test needs to inspect about a stand-in run.
struct Relay {
    url: String,
    /// The origin, for a client configured by base URL (`Endpoint`).
    base: String,
    log: Log,
    /// Authenticated connections served, across all attempts. Two per attempt.
    connections: Arc<AtomicU32>,
}

/// Binds the stand-in relay and serves `script`, one entry per attempt. Once the
/// script runs out the last entry repeats, so `[Die]` is a relay that never
/// recovers and `[Die, Complete]` is one that comes back.
async fn start_relay(script: &'static [Behaviour]) -> Relay {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("local addr");
    let log = Log::default();
    let connections = Arc::new(AtomicU32::new(0));
    let relay = Relay {
        url: format!("ws://{addr}/api/soundings/{SOUNDING_ID}/ws"),
        base: format!("http://{addr}"),
        log: log.clone(),
        connections: connections.clone(),
    };
    tokio::spawn(async move { serve(listener, script, log, connections).await });
    relay
}

async fn serve(
    listener: TcpListener,
    script: &'static [Behaviour],
    log: Log,
    connections: Arc<AtomicU32>,
) {
    for index in 0.. {
        let behaviour = script[index.min(script.len() - 1)];
        // Attempt accounting is the server's: each round the stand-in serves is
        // the next attempt, and the clients take that number from us.
        let attempt = FIRST_ATTEMPT + index as u32;
        log.wire
            .lock()
            .expect("wire log")
            .push(AttemptWire::default());
        if !attempt_round(&listener, behaviour, attempt, &log, &connections).await {
            return;
        }
    }
}

/// Serves one attempt. Returns false when the stand-in is done for good.
async fn attempt_round(
    listener: &TcpListener,
    behaviour: Behaviour,
    attempt: u32,
    log: &Log,
    connections: &AtomicU32,
) -> bool {
    let (a, b) = tokio::join!(
        accept_party(listener, connections),
        accept_party(listener, connections)
    );
    let (mut a, party_a) = a;
    let (mut b, _party_b) = b;
    let party_b = party_a.peer();
    // The Initiator chose the Ceiling; a lying relay says otherwise.
    let initiator_role = if behaviour == Behaviour::SwapRoles {
        Role::Floor
    } else {
        Role::Ceiling
    };

    for (socket, party) in [(&mut a, party_a), (&mut b, party_b)] {
        control(
            socket,
            &ServerMsg::Welcome {
                party,
                state: SoundingState::Lobby,
                peer_present: true,
                role: Role::of(party, initiator_role),
                attempt,
                expires_in_seconds: 3600,
            },
        )
        .await;
        if behaviour == Behaviour::StayInTheLobby {
            continue;
        }
        control(
            socket,
            &ServerMsg::State {
                state: SoundingState::Running,
                attempt,
            },
        )
        .await;
    }

    let mut frames = 0usize;
    let mut ack_count = 0;
    // Read both sockets until *both* are gone. A client that announces a
    // failed handshake and then closes must not be able to silence its peer's
    // announcement merely by closing first — which is a race a real relay does
    // not have either, since it serves each connection on its own task.
    let (mut a_open, mut b_open) = (true, true);
    loop {
        if !a_open && !b_open {
            if let Behaviour::Linger { millis } = behaviour {
                tokio::time::sleep(Duration::from_millis(millis)).await;
                // Recorded just before the return drops both sockets, so a
                // client that waited for the close cannot resolve earlier.
                *log.closed_at.lock().expect("close time") = Some(Instant::now());
            }
            return true;
        }
        let (message, from_a) = tokio::select! {
            message = a.next(), if a_open => (message, true),
            message = b.next(), if b_open => (message, false),
        };
        let Some(Ok(message)) = message else {
            if from_a {
                a_open = false;
            } else {
                b_open = false;
            }
            continue;
        };
        match message {
            Message::Binary(bytes) => {
                frames += 1;
                if let Behaviour::Die { after_frames } = behaviour
                    && frames > after_frames
                {
                    // Drop both sockets so every pending receive fails instead
                    // of hanging, and let the next round accept the reconnects.
                    return true;
                }
                // What the sender put on the wire, filed under this attempt
                // before any meddling: the relay's own record of the exchange.
                log.record_frame(attempt, &bytes);
                // Verbatim, per-direction FIFO. The relay never re-frames — and
                // that includes the PAKE frames at seq 0 and 1, which it must
                // forward like any other frame.
                let bytes = match behaviour {
                    Behaviour::Tamper { after_frames } if frames == after_frames + 1 => {
                        meddle_with(&bytes).into()
                    }
                    _ => bytes,
                };
                let target = if from_a { &mut b } else { &mut a };
                if target.send(Message::Binary(bytes)).await.is_err() {
                    return true;
                }
            }
            Message::Text(json) => {
                let sender = if from_a { party_a } else { party_b };
                if let Ok(ClientMsg::HandshakeFailed { attempt }) = serde_json::from_str(&json) {
                    log.handshake_failures
                        .lock()
                        .expect("handshake failure list")
                        .push((sender, attempt));
                }
                if let Ok(ClientMsg::Confirmed { attempt }) = serde_json::from_str(&json) {
                    log.confirmations
                        .lock()
                        .expect("confirmation list")
                        .push((sender, attempt, frames));
                    log.confirmed_json
                        .lock()
                        .expect("confirmation json")
                        .push(json.to_string());
                }
                if let Ok(ClientMsg::ResultAck {
                    attempt,
                    transcript_hash,
                    mac,
                }) = serde_json::from_str(&json)
                {
                    let (party, token) = if from_a {
                        (party_a, token_of(party_a))
                    } else {
                        (party_b, token_of(party_b))
                    };
                    // The relay is the party that has to be convinced: an ack
                    // that does not verify is not an ack.
                    assert!(
                        verify_result_ack_mac(token, SOUNDING_ID, attempt, &transcript_hash, &mac),
                        "{party:?} sent a result_ack whose MAC does not verify"
                    );
                    log.acks
                        .lock()
                        .expect("ack list")
                        .push((party, attempt, transcript_hash));
                    ack_count += 1;
                    if ack_count == 2 && behaviour == Behaviour::DropAfterAcks {
                        return true;
                    }
                    if ack_count == 2 {
                        let completed = ServerMsg::State {
                            state: SoundingState::Completed,
                            attempt,
                        };
                        control(&mut a, &completed).await;
                        control(&mut b, &completed).await;
                        return false;
                    }
                }
            }
            Message::Close(_) => {
                if from_a {
                    a_open = false;
                } else {
                    b_open = false;
                }
                // relayd's writer task can flush the close reply before the
                // disconnect is settled; a lingering stand-in sends it at
                // once, so only a client that waits for the socket itself to
                // close waits long enough.
                if let Behaviour::Linger { .. } = behaviour {
                    let leaving = if from_a { &mut a } else { &mut b };
                    leaving.flush().await.ok();
                }
            }
            _ => {}
        }
    }
}

/// Flips one bit inside a relayed frame's payload, leaving the envelope
/// header — the sequence number and the sender — exactly as it was, so what
/// the receiving client meets is a frame that arrived where it should have and
/// simply does not authenticate.
fn meddle_with(bytes: &[u8]) -> Vec<u8> {
    let envelope = Envelope::decode(bytes).expect("the stand-in relayed a real envelope");
    let mut payload = envelope.payload.0;
    *payload.last_mut().expect("a frame with bytes in it") ^= 0x01;
    Envelope {
        seq: envelope.seq,
        from: envelope.from,
        payload: Opaque(payload),
    }
    .encode()
}

fn token_of(party: Party) -> &'static str {
    match party {
        Party::Initiator => CREATOR_KEY,
        Party::Respondent => JOIN_SECRET,
    }
}

/// Accepts one connection and reads its `Hello`, returning the slot its token
/// binds to. The same token re-auths on every attempt: single-bind holds only
/// while the slot is live (`docs/protocol.md` §6).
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

/// The code the two parties agreed on out of band. Any non-empty phrase does;
/// this one is wordlist-shaped because that is what the product generates.
const CODE: &str = "anchor bagel cactus dagger";

fn code(text: &str) -> Code {
    Code::new(text).expect("a non-empty code")
}

/// Runs both clients with the same code, i.e. two humans who got it right.
async fn both_clients(url: &str) -> (Result<bool, CoreError>, Result<bool, CoreError>) {
    both_clients_with_codes(url, CODE, CODE).await
}

async fn both_clients_with_codes(
    url: &str,
    initiator_code: &str,
    respondent_code: &str,
) -> (Result<bool, CoreError>, Result<bool, CoreError>) {
    let ((initiator, _), (respondent, _)) =
        both_clients_timed(url, initiator_code, respondent_code).await;
    (initiator, respondent)
}

#[tokio::test]
async fn two_headless_clients_complete_a_sounding() {
    let relay = start_relay(&[Behaviour::Complete]).await;
    let (initiator, respondent) = both_clients(&relay.url).await;
    assert!(initiator.expect("Initiator"));
    assert!(respondent.expect("Respondent"));

    // Both parties hashed the same transcript from opposite ends of the wire:
    // the property the SAS and the outcome record both rest on.
    let acks = relay.log.acks.lock().expect("ack list");
    assert_eq!(acks.len(), 2);
    assert_eq!(acks[0].1, FIRST_ATTEMPT);
    assert_eq!(acks[1].1, FIRST_ATTEMPT);
    assert_ne!(acks[0].0, acks[1].0, "one ack per party");
    assert_eq!(
        acks[0].2, acks[1].2,
        "the two parties disagree about the transcript"
    );
    assert_eq!(
        Sas::for_result(&acks[0].2),
        Sas::for_result(&acks[1].2),
        "the two parties would show different result words"
    );
    assert_eq!(relay.connections.load(Ordering::SeqCst), 2);
}

/// The library's own entry point opens the relay channel and nothing else:
/// the stand-in serves exactly the two relay connections, and both parties
/// complete on the relay.
#[tokio::test]
async fn play_side_opens_only_the_relay_channel() {
    use sounding_client::{Endpoint, Side, play_side};

    let relay = start_relay(&[Behaviour::Complete]).await;
    let endpoint = Endpoint::new(&relay.base);
    let code = code("745 219");
    let sides = [
        Side {
            sounding_id: SOUNDING_ID,
            token: CREATOR_KEY,
            party: Party::Initiator,
            code: &code,
            bound: 60,
            expected_role: Some(Role::Ceiling),
        },
        Side {
            sounding_id: SOUNDING_ID,
            token: JOIN_SECRET,
            party: Party::Respondent,
            code: &code,
            bound: 40,
            expected_role: None,
        },
    ];
    let joinable = Duration::from_secs(20);
    let (a, b) = tokio::time::timeout(
        Duration::from_secs(60),
        futures_util::future::join(
            play_side(&endpoint, &sides[0], joinable),
            play_side(&endpoint, &sides[1], joinable),
        ),
    )
    .await
    .expect("the pair completes with nothing but the relay channel to wait on");
    assert_eq!(a, Ok(true), "the Initiator completed on the relay");
    assert_eq!(b, Ok(true), "the Respondent completed on the relay");

    assert_eq!(
        relay.connections.load(Ordering::SeqCst),
        2,
        "play_side opened a connection beyond the two relay sockets"
    );
}

/// The house's Initiator chose the Ceiling (`Config::role`). A relay that
/// Welcomes it as the Floor — and the Respondent as the Ceiling, so the two
/// circuits would still agree and the circuit check would pass — is refused at
/// that Welcome: the Initiator ends without sending a frame.
#[tokio::test]
async fn play_side_refuses_a_welcome_naming_a_role_the_initiator_did_not_choose() {
    use sounding_client::{Endpoint, Side, play_side};

    let relay = start_relay(&[Behaviour::SwapRoles]).await;
    let endpoint = Endpoint::new(&relay.base);
    let code = code("745 219");
    let initiator = Side {
        sounding_id: SOUNDING_ID,
        token: CREATOR_KEY,
        party: Party::Initiator,
        code: &code,
        bound: 60,
        expected_role: Some(Role::Ceiling),
    };
    let respondent = Side {
        sounding_id: SOUNDING_ID,
        token: JOIN_SECRET,
        party: Party::Respondent,
        code: &code,
        bound: 40,
        expected_role: None,
    };
    // The Respondent has no choice of its own to compare against and is left
    // waiting for a peer that is gone; the short joinable window ends it.
    let joinable = Duration::from_secs(5);
    let (a, _b) = tokio::time::timeout(
        Duration::from_secs(60),
        futures_util::future::join(
            play_side(&endpoint, &initiator, joinable),
            play_side(&endpoint, &respondent, joinable),
        ),
    )
    .await
    .expect("both sides end instead of hanging");
    let error = a
        .expect_err("the Initiator refused the relay's role")
        .expect("the refusal names its cause");
    assert!(error.to_string().contains("role"), "{error}");
    let wire = relay.log.wire.lock().expect("wire log");
    assert!(
        wire[0].seqs_from(Party::Initiator).is_empty(),
        "the Initiator sent no frame: {:?}",
        wire[0].frames
    );
}

/// The pin across a retry loop's attempts: attempt 1's Welcome names the true
/// roles and dies on the first frame; attempt 2's swaps them, to both sides at
/// once. Neither client has a choice of its own to compare against here, but
/// both pinned attempt 1's, so both refuse attempt 2 before any frame.
#[tokio::test]
async fn a_retry_loop_refuses_an_attempt_whose_welcome_changes_the_role() {
    let relay = start_relay(&[Behaviour::Die { after_frames: 0 }, Behaviour::SwapRoles]).await;
    let (initiator, respondent) =
        tokio::time::timeout(Duration::from_secs(60), both_clients(&relay.url))
            .await
            .expect("both sides end instead of hanging");
    for (party, result) in [
        (Party::Initiator, initiator),
        (Party::Respondent, respondent),
    ] {
        let error = result.expect_err("the changed role was refused");
        assert!(error.to_string().contains("role"), "{party:?}: {error}");
    }
    let wire = relay.log.wire.lock().expect("wire log");
    assert!(
        wire.len() >= 2 && wire[1].frames.is_empty(),
        "no frame in the attempt whose Welcome changed the role"
    );
}

#[tokio::test]
async fn one_attempt_is_two_calls_over_one_socket() {
    // The shape the browser drives, driven headlessly: step 1 confirms the
    // check words and hands back a channel; step 2 gives that channel a
    // number. One socket, one attempt, one transcript across both calls.
    let relay = start_relay(&[Behaviour::Complete]).await;
    let (initiator, respondent) = tokio::join!(
        two_calls(
            &relay.url,
            CREATOR_KEY,
            Party::Initiator,
            250_000,
            FIRST_ATTEMPT
        ),
        two_calls(
            &relay.url,
            JOIN_SECRET,
            Party::Respondent,
            100_000,
            FIRST_ATTEMPT
        ),
    );
    assert!(initiator.expect("Initiator"));
    assert!(respondent.expect("Respondent"));

    let acks = relay.log.acks.lock().expect("ack list");
    assert_eq!(acks.len(), 2);
    assert_eq!(
        acks[0].2, acks[1].2,
        "the split path must hash one transcript, not one per call"
    );
    assert_eq!(acks[0].1, FIRST_ATTEMPT);
    assert_eq!(acks[1].1, FIRST_ATTEMPT);
    assert_eq!(
        relay.connections.load(Ordering::SeqCst),
        2,
        "the second call must not open a second connection"
    );
}

/// One attempt driven the way the shell drives it: `confirm`, then `run`,
/// against the attempt the relay is expected to have named.
async fn two_calls(
    url: &str,
    token: &str,
    party: Party,
    bound: u64,
    attempt: u32,
) -> Result<bool, Ended> {
    let session =
        sounding_client::native_client::confirm(url, SOUNDING_ID, token, party, &code(CODE))
            .await?;
    assert_eq!(session.attempt(), attempt);
    session.run(bound).await
}

/// Step 1 alone, the session dropped either way: the shell's state while a
/// human is still reading the check words.
async fn confirm_only(url: &str, token: &str, party: Party, text: &str) -> Result<(), CoreError> {
    sounding_client::native_client::confirm(url, SOUNDING_ID, token, party, &code(text))
        .await
        .map(|_confirmed| ())
        .map_err(Ended::into_error)
}

#[tokio::test]
async fn transcript_is_continuous_across_the_two_calls() {
    // The seam's central invariant, asserted on the frames a relay in the
    // middle actually sees. One attempt driven as `confirm` then `run` numbers
    // its envelopes 0, 1, 2, … in each direction with no restart where the
    // calls meet, and the transcript hash the two parties ack is the hash of
    // exactly those frames from zero — the handshake's two included.
    //
    // The relay recomputes that hash from the wire rather than taking either
    // client's word for it, which is what makes this the fused path's
    // equivalence as well as the split's continuity: a seam that reset the
    // counters or the hasher, or that let anything of its own through the
    // transport between the calls, would ack a hash the wire does not support.
    let relay = start_relay(&[Behaviour::Complete]).await;
    let (initiator, respondent) = tokio::join!(
        two_calls(
            &relay.url,
            CREATOR_KEY,
            Party::Initiator,
            250_000,
            FIRST_ATTEMPT
        ),
        two_calls(
            &relay.url,
            JOIN_SECRET,
            Party::Respondent,
            100_000,
            FIRST_ATTEMPT
        ),
    );
    assert!(initiator.expect("Initiator"));
    assert!(respondent.expect("Respondent"));

    let wire = relay.log.wire.lock().expect("wire log");
    assert_eq!(wire.len(), 1, "one attempt, one round");
    let attempt = &wire[0];
    for party in [Party::Initiator, Party::Respondent] {
        let seqs = attempt.seqs_from(party);
        assert!(
            seqs.len() as u64 > FIRST_SEALED_SEQ,
            "{party:?} sent no engine frames at all"
        );
        assert_eq!(
            seqs,
            (0..seqs.len() as u64).collect::<Vec<_>>(),
            "{party:?} did not number one attempt's frames 0, 1, 2, … in one run"
        );
    }

    let from_the_wire = attempt.transcript.finish(SOUNDING_ID, FIRST_ATTEMPT);
    let acks = relay.log.acks.lock().expect("ack list");
    assert_eq!(acks.len(), 2);
    for (party, _, acked) in acks.iter() {
        assert_eq!(
            *acked, from_the_wire,
            "{party:?} acked a transcript the relay's own record of the attempt does not produce"
        );
    }
    // And so the words the two humans read out are the words the wire says.
    assert_eq!(Sas::for_result(&acks[0].2), Sas::for_result(&from_the_wire));
}

#[tokio::test]
async fn a_failed_confirmation_leaves_nothing_behind() {
    // Symmetric discard, across the split.
    // A confirmation that fails builds no session on either side, and what the
    // retry then puts on the wire has nothing of the failed attempt in it:
    // fresh ephemerals, numbering from zero again, and a transcript the relay
    // can reproduce from the retry's frames alone. There is no state between
    // the two calls that one side could keep while the other dropped it.
    let relay = start_relay(&[Behaviour::Complete]).await;
    let (initiator, respondent) = tokio::join!(
        confirm_only(&relay.url, CREATOR_KEY, Party::Initiator, CODE),
        confirm_only(
            &relay.url,
            JOIN_SECRET,
            Party::Respondent,
            "anchor bagel cactus donkey"
        ),
    );
    for (who, result) in [("Initiator", initiator), ("Respondent", respondent)] {
        assert_eq!(
            result.expect_err(&format!("{who} confirmed a code it does not share")),
            CoreError::CodeMismatch,
            "{who}"
        );
    }
    wait_for_handshake_failures(&relay, 2).await;

    // The humans compare notes and one of them re-types. The relay names the
    // next attempt; the client takes that number from it.
    let retry = FIRST_ATTEMPT + 1;
    let (initiator, respondent) = tokio::join!(
        two_calls(&relay.url, CREATOR_KEY, Party::Initiator, 250_000, retry),
        two_calls(&relay.url, JOIN_SECRET, Party::Respondent, 100_000, retry),
    );
    assert!(initiator.expect("Initiator"));
    assert!(respondent.expect("Respondent"));

    let wire = relay.log.wire.lock().expect("wire log");
    assert_eq!(wire.len(), 2, "a failed confirmation and its retry");
    let (failed, retried) = (&wire[0], &wire[1]);
    assert_eq!(
        failed.frames.len(),
        HANDSHAKE_FRAMES,
        "a failed confirmation must not put an engine frame on the wire"
    );

    for party in [Party::Initiator, Party::Respondent] {
        let seqs = retried.seqs_from(party);
        assert_eq!(
            seqs,
            (0..seqs.len() as u64).collect::<Vec<_>>(),
            "{party:?} carried the failed attempt's numbering into the retry"
        );
    }
    // Fresh ephemerals on both sides: nothing of the half-finished handshake
    // was kept and re-sent.
    for (party, seq, frame) in &failed.handshake_frames {
        assert!(
            !retried
                .handshake_frames
                .iter()
                .any(|(_, _, retried_frame)| retried_frame == frame),
            "{party:?} re-sent its frame {seq} from the failed confirmation"
        );
    }
    // And nothing of the failed attempt is inside the transcript the retry
    // acks: the relay's record of the retry alone reproduces it.
    let from_the_wire = retried.transcript.finish(SOUNDING_ID, retry);
    let acks = relay.log.acks.lock().expect("ack list");
    assert_eq!(acks.len(), 2, "only the retry acked anything");
    for (party, attempt, acked) in acks.iter() {
        assert_eq!(*attempt, retry, "{party:?} acked a stale attempt");
        assert_eq!(
            *acked, from_the_wire,
            "{party:?} acked a transcript with something other than the retry in it"
        );
    }

    // The two reports stay exclusive across the pair of attempts.
    let failures = relay
        .log
        .handshake_failures
        .lock()
        .expect("handshake failure list");
    assert!(
        failures
            .iter()
            .all(|(_, attempt)| *attempt == FIRST_ATTEMPT)
    );
    let confirmations = relay.log.confirmations.lock().expect("confirmation list");
    assert_eq!(
        confirmations.len(),
        2,
        "one confirmation per party, on the retry"
    );
    assert!(
        confirmations
            .iter()
            .all(|(_, attempt, _)| *attempt == retry)
    );
}

#[tokio::test]
async fn a_confirmation_is_announced_to_the_relay_before_any_engine_frame() {
    // The mirror of the failure report: a client that got through key
    // confirmation says so, in band, carrying the attempt and nothing else.
    // relayd cannot work it out for itself — the socket's envelope numbering
    // does not restart on a same-socket retry, so a retried handshake frame
    // looks exactly like an engine frame.
    let relay = start_relay(&[Behaviour::Complete]).await;
    let (initiator, respondent) = both_clients(&relay.url).await;
    assert!(initiator.expect("Initiator"));
    assert!(respondent.expect("Respondent"));

    let announced = relay
        .log
        .confirmations
        .lock()
        .expect("confirmation list")
        .clone();
    assert_eq!(
        announced.len(),
        2,
        "one confirmation per party, exactly one"
    );
    assert_ne!(announced[0].0, announced[1].0, "one per party");
    for (party, attempt, frames_so_far) in &announced {
        assert_eq!(*attempt, FIRST_ATTEMPT, "{party:?} named the wrong attempt");
        assert!(
            *frames_so_far <= HANDSHAKE_FRAMES,
            "{party:?} confirmed after {frames_so_far} frames — an engine frame preceded it"
        );
    }
}

#[tokio::test]
async fn the_confirmation_on_the_wire_carries_the_attempt_and_nothing_else() {
    // `crates/protocol` freezes the shape of a `ClientMsg::Confirmed` value;
    // this is the text a real client actually put on a real socket, taken from
    // the relay's side of it and read as an anonymous object rather than
    // parsed back into the type that would quietly ignore extra fields.
    //
    // The rule it enforces is the never-the-code one: never the code, never a
    // digest of it, never a count of how close a human is to their lockout. A
    // relay is the party this message is addressed to and the party it must
    // tell nothing useful, so "the attempt and nothing else" is a claim about
    // the wire, not about a struct definition — and the assertion is on the
    // *key set*, so a field added anywhere between the core and the socket
    // fails it. Nothing here prints a value; a rogue field would be named, not
    // quoted.
    let relay = start_relay(&[Behaviour::Complete]).await;
    let (initiator, respondent) = both_clients(&relay.url).await;
    assert!(initiator.expect("Initiator"));
    assert!(respondent.expect("Respondent"));

    let raw = relay
        .log
        .confirmed_json
        .lock()
        .expect("confirmation json")
        .clone();
    assert_eq!(raw.len(), 2, "one confirmation per party");
    for json in &raw {
        let object: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(json).expect("a confirmation is a JSON object");
        let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            ["attempt", "type"],
            "the confirmation carried a field it must not"
        );
        assert_eq!(object["type"], "confirmed");
        assert_eq!(object["attempt"], FIRST_ATTEMPT);
    }
}

#[tokio::test]
async fn a_failed_handshake_announces_nothing_but_the_failure() {
    // The two reports are exclusive: a client whose codes did not match has
    // nothing to confirm, and must not tell the relay otherwise.
    let relay = start_relay(&[Behaviour::Complete]).await;
    let (initiator, respondent) =
        both_clients_with_codes(&relay.url, CODE, "anchor bagel cactus donkey").await;
    assert_eq!(initiator.expect_err("Initiator"), CoreError::CodeMismatch);
    assert_eq!(respondent.expect_err("Respondent"), CoreError::CodeMismatch);
    wait_for_handshake_failures(&relay, 2).await;
    assert!(
        relay
            .log
            .confirmations
            .lock()
            .expect("confirmation list")
            .is_empty(),
        "a failed handshake must not report a confirmation"
    );
}

#[tokio::test]
async fn different_codes_abort_over_the_wire_without_reaching_the_engine() {
    // The PAKE's claim, over a real socket: a code the two sides do not
    // share stops the attempt at the handshake. Nothing is acked, because
    // nothing ran — no Bound was ever handed to the engine.
    let relay = start_relay(&[Behaviour::Complete]).await;
    let (initiator, respondent) =
        both_clients_with_codes(&relay.url, CODE, "anchor bagel cactus donkey").await;

    for (who, result) in [("Initiator", initiator), ("Respondent", respondent)] {
        let error = result.expect_err(&format!("{who} should not have obtained a result bit"));
        assert_eq!(error, CoreError::CodeMismatch, "{who}");
        // Not retryable: a reconnect cannot fix a code, only a human can, and
        // retrying would spend the Sounding's metered attempts on the typo.
        assert!(!error.is_retryable(), "{who}");
    }
    assert_eq!(
        relay.connections.load(Ordering::SeqCst),
        2,
        "a code mismatch must not be retried as if it were a network failure"
    );
    assert!(
        relay.log.acks.lock().expect("ack list").is_empty(),
        "nothing ran, so nothing may have been acked"
    );
}

#[tokio::test]
async fn a_failed_handshake_is_announced_to_the_relay_before_the_socket_closes() {
    // relayd cannot tell a typo apart from a mid-2PC death by watching the
    // socket die, and a typo must not cost one of the Sounding's metered
    // attempts. So the client says so, in band, on its way out
    // (`ClientMsg::HandshakeFailed`) — carrying the attempt and nothing else.
    let relay = start_relay(&[Behaviour::Complete]).await;
    let (initiator, respondent) =
        both_clients_with_codes(&relay.url, CODE, "anchor bagel cactus donkey").await;
    assert_eq!(initiator.expect_err("Initiator"), CoreError::CodeMismatch);
    assert_eq!(respondent.expect_err("Respondent"), CoreError::CodeMismatch);

    let announced = wait_for_handshake_failures(&relay, 2).await;
    assert_eq!(announced.len(), 2, "both clients must announce the failure");
    for (party, attempt) in &announced {
        assert_eq!(*attempt, FIRST_ATTEMPT, "{party:?} named the wrong attempt");
    }
    let (first, second) = (announced[0].0, announced[1].0);
    assert_ne!(first, second, "one announcement per party");
}

#[tokio::test]
async fn a_failed_handshake_returns_only_once_the_relay_has_closed_the_socket() {
    // relayd settles a disconnect before it closes the socket, so a client
    // that waits for the close knows the relay has finished with it. Without
    // that, a caller that retries at once can bind while its *peer's* old
    // socket is still open — and pair with it (the e2e tolerance walk did,
    // and spent an attempt nobody owed).
    let relay = start_relay(&[Behaviour::Linger { millis: 300 }]).await;
    let ((initiator, initiator_at), (respondent, respondent_at)) =
        both_clients_timed(&relay.url, CODE, "anchor bagel cactus donkey").await;
    assert_eq!(initiator.expect_err("Initiator"), CoreError::CodeMismatch);
    assert_eq!(respondent.expect_err("Respondent"), CoreError::CodeMismatch);

    let closed_at = relay
        .log
        .closed_at
        .lock()
        .expect("close time")
        .expect("both clients returned before the relay had closed their sockets");
    for (who, at) in [("Initiator", initiator_at), ("Respondent", respondent_at)] {
        assert!(
            at >= closed_at,
            "{who} returned {:?} before the relay closed its socket",
            closed_at - at
        );
    }
}

#[tokio::test]
async fn a_relay_that_never_closes_holds_a_failed_handshake_only_so_long() {
    // Waiting for the close is a courtesy to the relay's bookkeeping, not
    // something the client depends on: a relay that never closes costs a
    // client at most `LEAVE_WAIT`, and the mismatch still comes back.
    let relay = start_relay(&[Behaviour::Linger { millis: 60_000 }]).await;
    let started = Instant::now();
    let ((initiator, initiator_at), (respondent, respondent_at)) =
        both_clients_timed(&relay.url, CODE, "anchor bagel cactus donkey").await;
    assert_eq!(initiator.expect_err("Initiator"), CoreError::CodeMismatch);
    assert_eq!(respondent.expect_err("Respondent"), CoreError::CodeMismatch);
    for (who, at) in [("Initiator", initiator_at), ("Respondent", respondent_at)] {
        assert!(
            at - started < LEAVE_WAIT + Duration::from_secs(2),
            "{who} took {:?} to give up on a relay that never closes",
            at - started
        );
    }
}

#[tokio::test]
async fn a_confirmed_session_that_leaves_returns_only_once_the_relay_has_closed() {
    // The shell's `free()`, done so the relay has finished with the socket
    // before anything binds again: a caller that leaves a confirmed channel
    // and confirms afresh at once must not find its old socket still counted
    // as present (`e2e_drop_between_steps` did, and paired with it).
    let relay = start_relay(&[Behaviour::Linger { millis: 300 }]).await;
    let shared = code(CODE);
    let (initiator, respondent) = tokio::join!(
        sounding_client::native_client::confirm(
            &relay.url,
            SOUNDING_ID,
            CREATOR_KEY,
            Party::Initiator,
            &shared,
        ),
        sounding_client::native_client::confirm(
            &relay.url,
            SOUNDING_ID,
            JOIN_SECRET,
            Party::Respondent,
            &shared,
        ),
    );
    let (initiator, respondent) = (
        initiator.map_err(Ended::into_error).expect("Initiator"),
        respondent.map_err(Ended::into_error).expect("Respondent"),
    );
    let (initiator_at, respondent_at) = tokio::join!(
        async {
            initiator.leave().await;
            Instant::now()
        },
        async {
            respondent.leave().await;
            Instant::now()
        },
    );

    let closed_at = relay
        .log
        .closed_at
        .lock()
        .expect("close time")
        .expect("both sessions left before the relay had closed their sockets");
    for (who, at) in [("Initiator", initiator_at), ("Respondent", respondent_at)] {
        assert!(
            at >= closed_at,
            "{who} left {:?} before the relay closed its socket",
            closed_at - at
        );
    }
}

/// [`both_clients_with_codes`], with the moment each client resolved.
async fn both_clients_timed(
    url: &str,
    initiator_code: &str,
    respondent_code: &str,
) -> (
    (Result<bool, CoreError>, Instant),
    (Result<bool, CoreError>, Instant),
) {
    let (initiator_code, respondent_code) = (code(initiator_code), code(respondent_code));
    tokio::join!(
        async {
            // Boxed: two engine-sized futures nested in these blocks overflow
            // rustc's layout depth limit otherwise.
            let result = Box::pin(connect_and_run(
                url,
                SOUNDING_ID,
                CREATOR_KEY,
                Party::Initiator,
                250_000,
                &initiator_code,
            ))
            .await;
            (result, Instant::now())
        },
        async {
            // Boxed: two engine-sized futures nested in these blocks overflow
            // rustc's layout depth limit otherwise.
            let result = Box::pin(connect_and_run(
                url,
                SOUNDING_ID,
                JOIN_SECRET,
                Party::Respondent,
                100_000,
                &respondent_code,
            ))
            .await;
            (result, Instant::now())
        },
    )
}

/// Waits out the short race between a client returning and the stand-in relay
/// reading the message it sent on its way out.
async fn wait_for_handshake_failures(relay: &Relay, wanted: usize) -> Vec<(Party, u32)> {
    for _ in 0..200 {
        let announced = relay
            .log
            .handshake_failures
            .lock()
            .expect("handshake failure list")
            .clone();
        if announced.len() >= wanted {
            return announced;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the relay never saw {wanted} handshake failures");
}

#[tokio::test]
async fn a_meddled_engine_frame_is_refused_rather_than_retried() {
    // The other half of the PAKE's claim, over a real socket: once the
    // codes match, every engine frame is sealed to the counterparty, so a relay
    // that alters one in flight cannot have it opened. The client that meets
    // the altered frame must call it what it is — a deviation, not a flake —
    // because a retry would hand the relay another go for free.
    //
    // The handshake is the first four binary frames of the attempt (two per
    // direction), so the fifth is the first engine frame.
    let relay = start_relay(&[Behaviour::Tamper { after_frames: 4 }]).await;
    let shared = code(CODE);
    let initiator = connect_and_run(
        &relay.url,
        SOUNDING_ID,
        CREATOR_KEY,
        Party::Initiator,
        250_000,
        &shared,
    );
    let respondent = connect_and_run(
        &relay.url,
        SOUNDING_ID,
        JOIN_SECRET,
        Party::Respondent,
        100_000,
        &shared,
    );
    tokio::pin!(initiator, respondent);

    // Only the party the altered frame reaches learns anything: its peer sees
    // a socket die and goes on reconnecting, so the first result back is the
    // one this test is about, and the other future is dropped with it.
    let refused = tokio::time::timeout(Duration::from_secs(120), async {
        tokio::select! {
            result = &mut initiator => result,
            result = &mut respondent => result,
        }
    })
    .await
    .expect("an altered frame must fail the attempt, not stall it");

    let error = refused.expect_err("an altered frame must not yield a result bit");
    assert!(
        matches!(error, CoreError::CounterpartyDeviation { .. }),
        "expected a deviation, got {error}"
    );
    assert!(
        !error.is_retryable(),
        "retrying would hand the relay another frame to meddle with"
    );
    assert!(
        relay.log.acks.lock().expect("ack list").is_empty(),
        "an altered frame must not produce a result anybody acks"
    );
}

#[tokio::test]
async fn a_relay_that_dies_and_returns_is_recovered_from() {
    // Recovery from a relay restart, in miniature: the relay dies deep enough
    // into the attempt that both clients are mid-2PC, then comes back. Both
    // clients discard the engine and the hasher, re-auth with the same token,
    // and complete the attempt the server names.
    let relay = start_relay(&[Behaviour::Die { after_frames: 6 }, Behaviour::Complete]).await;
    let both = tokio::time::timeout(Duration::from_secs(120), both_clients(&relay.url))
        .await
        .expect("a relay that comes back must not stall the clients");
    let (initiator, respondent) = both;
    assert!(initiator.expect("Initiator"));
    assert!(respondent.expect("Respondent"));

    // Two connections per attempt, and the completed Sounding is the *second*
    // attempt — the number the server named, not one the client invented.
    assert_eq!(relay.connections.load(Ordering::SeqCst), 4);
    let acks = relay.log.acks.lock().expect("ack list");
    assert_eq!(acks.len(), 2);
    for (party, attempt, _) in acks.iter() {
        assert_eq!(
            *attempt,
            FIRST_ATTEMPT + 1,
            "{party:?} acked a stale attempt"
        );
    }
    assert_eq!(acks[0].2, acks[1].2, "the retried transcripts disagree");
}

#[tokio::test]
async fn a_relay_that_dies_mid_handshake_is_recovered_from_and_never_blamed_on_the_code() {
    // The other half of the recovery story: the relay dies while the
    // *handshake* is in flight rather than the 2PC. One frame forwarded is one
    // client holding its peer's SPAKE2 message and the other holding nothing,
    // which is the deepest a relay can be inside the exchange.
    //
    // Two things must hold. The pair recovers, exactly as from a mid-2PC death
    // — the handshake is fresh per attempt, so there is no half-state to
    // resume. And nobody calls it a code failure: before key confirmation a
    // mangled or missing frame is indistinguishable from a bad relay
    // (`crates/core/src/handshake.rs`), and counting it would let a relay burn
    // an honest client's guessing budget by doing nothing but dying.
    let relay = start_relay(&[Behaviour::Die { after_frames: 1 }, Behaviour::Complete]).await;
    let both = tokio::time::timeout(Duration::from_secs(120), both_clients(&relay.url))
        .await
        .expect("a relay that comes back must not stall the clients");
    let (initiator, respondent) = both;
    assert!(initiator.expect("Initiator"));
    assert!(respondent.expect("Respondent"));

    assert!(
        relay
            .log
            .handshake_failures
            .lock()
            .expect("handshake failure list")
            .is_empty(),
        "a relay that died mid-handshake was reported as a failed code"
    );
    assert_eq!(relay.connections.load(Ordering::SeqCst), 4);
    let acks = relay.log.acks.lock().expect("ack list");
    assert_eq!(acks.len(), 2);
    for (party, attempt, _) in acks.iter() {
        assert_eq!(
            *attempt,
            FIRST_ATTEMPT + 1,
            "{party:?} acked a stale attempt"
        );
    }
}

#[tokio::test]
async fn a_relay_that_never_recovers_stops_at_the_attempt_cap() {
    // The counter is the server's, but the client must not hammer it forever.
    let relay = start_relay(&[Behaviour::Die { after_frames: 6 }]).await;
    let both = tokio::time::timeout(Duration::from_secs(120), both_clients(&relay.url))
        .await
        .expect("a dying relay must fail the protocol, not stall it");
    let (initiator, respondent) = both;

    for (who, result) in [("Initiator", initiator), ("Respondent", respondent)] {
        let error = result.expect_err(&format!("{who} should not have obtained a result bit"));
        assert!(
            matches!(error, CoreError::Transport { .. }),
            "{who}: expected a transport failure, got {error}"
        );
    }
    assert_eq!(
        relay.connections.load(Ordering::SeqCst),
        2 * MAX_ATTEMPTS,
        "the client did not stop at {MAX_ATTEMPTS} attempts"
    );
    assert!(
        relay.log.acks.lock().expect("ack list").is_empty(),
        "nothing was ever completed, so nothing may have been acked"
    );
}

/// A side that computed the result keeps it (`docs/protocol.md` §7): a relay
/// that dies after both acks and before `COMPLETED` cannot take the bit away
/// from either client, and nobody retries into a second comparison.
#[tokio::test]
async fn a_relay_that_dies_after_the_comparison_leaves_both_bits_in_hand() {
    let relay = start_relay(&[Behaviour::DropAfterAcks]).await;
    let both = tokio::time::timeout(Duration::from_secs(120), both_clients(&relay.url))
        .await
        .expect("a relay that dies after the comparison must not stall the clients");
    let (initiator, respondent) = both;
    for (who, result) in [("Initiator", initiator), ("Respondent", respondent)] {
        assert_eq!(
            result,
            Err(CoreError::partial_with_result(true)),
            "{who} lost the bit it computed"
        );
    }
    assert_eq!(
        relay.connections.load(Ordering::SeqCst),
        2,
        "a client came back for a second comparison"
    );
}

/// The same, through the house's own entry point.
#[tokio::test]
async fn play_side_keeps_the_bit_when_the_relay_dies_after_the_comparison() {
    use sounding_client::{Endpoint, Side, play_side};

    let relay = start_relay(&[Behaviour::DropAfterAcks]).await;
    let endpoint = Endpoint::new(&relay.base);
    let code = code("745 219");
    let sides = [
        Side {
            sounding_id: SOUNDING_ID,
            token: CREATOR_KEY,
            party: Party::Initiator,
            code: &code,
            bound: 60,
            expected_role: Some(Role::Ceiling),
        },
        Side {
            sounding_id: SOUNDING_ID,
            token: JOIN_SECRET,
            party: Party::Respondent,
            code: &code,
            bound: 40,
            expected_role: None,
        },
    ];
    let joinable = Duration::from_secs(20);
    let (house, respondent) = tokio::time::timeout(
        Duration::from_secs(60),
        futures_util::future::join(
            play_side(&endpoint, &sides[0], joinable),
            play_side(&endpoint, &sides[1], joinable),
        ),
    )
    .await
    .expect("a relay that dies after the comparison must not stall the house");
    assert_eq!(
        house,
        Err(Some(CoreError::partial_with_result(true))),
        "the house lost the bit it computed"
    );
    assert_eq!(
        respondent,
        Err(Some(CoreError::partial_with_result(true))),
        "the Respondent lost the bit it computed"
    );
    assert_eq!(relay.connections.load(Ordering::SeqCst), 2);
}

/// The house's side of a stand-in Sounding that stays joinable for `joinable`.
fn house_side(code: &Code) -> sounding_client::Side<'_> {
    sounding_client::Side {
        sounding_id: SOUNDING_ID,
        token: CREATOR_KEY,
        party: Party::Initiator,
        code,
        bound: 60,
        expected_role: Some(Role::Ceiling),
    }
}

/// A Respondent who confirms the check words and then never enters a number
/// leaves the house waiting for the first engine frame, which the stall bound
/// deliberately leaves to a person typing — and relayd's sweeper leaves a
/// `RUNNING` room alone while a party is connected. So the Sounding's own life
/// bounds that wait: the house gives up once it is no longer joinable.
///
/// Real sockets and real time, on a three-second Sounding.
#[tokio::test]
async fn a_respondent_who_confirms_and_never_enters_a_number_is_given_up_on() {
    use sounding_client::{Endpoint, play_side};

    let relay = start_relay(&[Behaviour::Complete]).await;
    let endpoint = Endpoint::new(&relay.base);
    let shared = code("745 219");
    let joinable = Duration::from_secs(3);

    let respondent = async {
        let session = confirm_within(
            &relay.url,
            SOUNDING_ID,
            JOIN_SECRET,
            Party::Respondent,
            &shared,
            Duration::from_secs(10),
        )
        .await
        .unwrap_or_else(|ended| panic!("the Respondent confirms: {ended:?}"));
        // Holding the confirmed session, socket open, and never running it.
        tokio::time::sleep(Duration::from_secs(60)).await;
        drop(session);
    };
    let house = async {
        let started = Instant::now();
        let side = house_side(&shared);
        let ended = Box::pin(play_side(&endpoint, &side, joinable)).await;
        (ended, started.elapsed())
    };
    let (ended, waited) = tokio::time::timeout(Duration::from_secs(20), async {
        tokio::select! {
            ended = house => ended,
            () = respondent => panic!("the Respondent gave up before the house"),
        }
    })
    .await
    .expect("the house must give up on a Respondent who never enters a number");

    let Err(Some(error)) = ended else {
        panic!("the house cannot have a result: {ended:?}");
    };
    assert!(
        matches!(error, CoreError::Transport { .. }),
        "expected a transport failure, got {error}"
    );
    assert!(
        waited >= joinable - Duration::from_millis(500),
        "gave up after {waited:?}, inside the {joinable:?} the Sounding had left"
    );
    assert!(
        relay.log.acks.lock().expect("ack list").is_empty(),
        "nothing was computed, so nothing may have been acked"
    );
}

/// Joining and confirming share one deadline: a Respondent who takes most of
/// the Sounding's life to arrive and then never confirms holds the house only
/// until the Sounding stops being joinable, not for a second full budget.
#[tokio::test]
async fn joining_and_confirming_share_one_deadline() {
    use sounding_client::{Endpoint, play_side};

    let relay = start_relay(&[Behaviour::Complete]).await;
    let endpoint = Endpoint::new(&relay.base);
    let shared = code("745 219");
    let joinable = Duration::from_secs(3);
    let late = Duration::from_secs(2);

    let respondent = async {
        tokio::time::sleep(late).await;
        let joined = join_within_with_roots(
            &relay.url,
            SOUNDING_ID,
            JOIN_SECRET,
            Party::Respondent,
            Duration::from_secs(10),
            None,
        )
        .await
        .unwrap_or_else(|ended| panic!("the Respondent joins: {ended:?}"));
        // Bound and started, and never confirming.
        tokio::time::sleep(Duration::from_secs(60)).await;
        drop(joined);
    };
    let house = async {
        let started = Instant::now();
        let side = house_side(&shared);
        let ended = Box::pin(play_side(&endpoint, &side, joinable)).await;
        (ended, started.elapsed())
    };
    let (ended, waited) = tokio::time::timeout(Duration::from_secs(20), async {
        tokio::select! {
            ended = house => ended,
            () = respondent => panic!("the Respondent gave up before the house"),
        }
    })
    .await
    .expect("the house must give up on a Respondent who never confirms");

    assert!(
        matches!(ended, Err(Some(CoreError::Transport { .. }))),
        "expected a transport failure, got {ended:?}"
    );
    // The joinable time once, with a second of slack — not the two-second
    // arrival plus a fresh three-second budget.
    assert!(
        waited < joinable + Duration::from_secs(1),
        "the house waited {waited:?} on a Sounding joinable for {joinable:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_lobby_the_relay_never_starts_is_given_up_on() {
    // `PeerLeft` is not terminal, so a client that reconnects after
    // its peer vanished lands in LOBBY and waits. A headless client with nobody
    // watching must not wait there forever. Time is paused: the runtime jumps
    // the lobby wait rather than the suite spending it.
    let relay = start_relay(&[Behaviour::StayInTheLobby]).await;
    let (initiator, respondent) = both_clients(&relay.url).await;

    for (who, result) in [("Initiator", initiator), ("Respondent", respondent)] {
        let error = result.expect_err(&format!("{who} should not have obtained a result bit"));
        assert!(
            matches!(error, CoreError::Transport { .. }),
            "{who}: expected a transport failure, got {error}"
        );
    }
    assert_eq!(
        relay.connections.load(Ordering::SeqCst),
        2 * MAX_ATTEMPTS,
        "the client did not stop at {MAX_ATTEMPTS} attempts"
    );
    assert!(
        relay.log.acks.lock().expect("ack list").is_empty(),
        "no attempt ever started, so nothing may have been acked"
    );
}

/// How long a client sits in the lobby is the caller's to choose. The default
/// suits a suite whose peer is another task starting in the same millisecond;
/// the house client's Respondent is a human opening a printed URL later, so it
/// waits out the Sounding's own expiry on one socket instead of reconnecting
/// every half minute. Time is paused: the runtime jumps the wait rather than
/// the suite spending it.
#[tokio::test(start_paused = true)]
async fn a_caller_chooses_how_long_to_wait_in_the_lobby() {
    let relay = start_relay(&[Behaviour::StayInTheLobby]).await;
    let wait = Duration::from_secs(3600);
    let shared = code(CODE);
    let started = tokio::time::Instant::now();

    let (initiator, respondent) = tokio::join!(
        confirm_within(
            &relay.url,
            SOUNDING_ID,
            token_of(Party::Initiator),
            Party::Initiator,
            &shared,
            wait,
        ),
        confirm_within(
            &relay.url,
            SOUNDING_ID,
            token_of(Party::Respondent),
            Party::Respondent,
            &shared,
            wait,
        ),
    );
    let waited = started.elapsed();

    for (who, ended) in [("Initiator", initiator), ("Respondent", respondent)] {
        let Err(ended) = ended else {
            panic!("{who}: the relay never started the attempt, so nothing may have confirmed");
        };
        let error = ended.into_error();
        assert!(
            matches!(error, CoreError::Transport { .. }),
            "{who}: expected a transport failure, got {error}"
        );
    }
    assert!(
        waited >= wait,
        "gave up after {waited:?}, well inside the {wait:?} the caller asked for"
    );
    // One socket per party, held for the whole wait: the point of choosing it
    // is not reconnecting once a minute for hours.
    assert_eq!(relay.connections.load(Ordering::SeqCst), 2);
}

/// A relay that queues the first binder's `Welcome` from that party's own
/// task after `Room::bind` has released the room — while the peer's bind, on
/// another task, queues `PeerJoined` and `State { RUNNING }` onto the same
/// channel the moment it lands — lets a party read the attempt's start before
/// its own `Welcome` (an earlier relayd did; seen on the CI runner, loop run
/// 36: a Respondent hung up 43 ms after the pair formed and never came back —
/// the start was taken for a relay that had never welcomed, which is
/// `Ended::Over`). The Welcome is on its way and carries the Role the attempt
/// needs, so the start must be kept and the Welcome waited for. Its `state`
/// is a bind-time snapshot: within one connection, anything already read is
/// newer than it.
#[tokio::test]
async fn a_welcome_racing_behind_the_attempts_start_is_waited_for() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let url = format!(
        "ws://{}/api/soundings/{SOUNDING_ID}/ws",
        listener.local_addr().expect("local addr")
    );
    let served = tokio::spawn(async move {
        let connections = AtomicU32::new(0);
        let (mut socket, party) = accept_party(&listener, &connections).await;
        assert_eq!(party, Party::Respondent);
        // The reordering under test: the peer's arrival and the start it
        // caused, then a Welcome whose bind-time snapshot predates both.
        control(&mut socket, &ServerMsg::PeerJoined).await;
        control(
            &mut socket,
            &ServerMsg::State {
                state: SoundingState::Running,
                attempt: FIRST_ATTEMPT,
            },
        )
        .await;
        control(
            &mut socket,
            &ServerMsg::Welcome {
                party,
                state: SoundingState::Lobby,
                peer_present: false,
                role: Role::of(party, Role::Ceiling),
                attempt: FIRST_ATTEMPT,
                expires_in_seconds: 3600,
            },
        )
        .await;
        // A client that took the start for a relay that never welcomed hangs
        // up here; one that waited for its Welcome holds the socket for the
        // handshake. Wait long enough for a hang-up to reach us.
        tokio::time::timeout(Duration::from_millis(500), socket.next())
            .await
            .is_err()
    });

    let joined = join_within_with_roots(
        &url,
        SOUNDING_ID,
        JOIN_SECRET,
        Party::Respondent,
        Duration::from_secs(5),
        None,
    )
    .await
    .unwrap_or_else(|ended| panic!("the start is not a relay that never welcomed: {ended:?}"));
    assert_eq!(joined.attempt(), FIRST_ATTEMPT);
    assert_eq!(joined.role(), Role::of(Party::Respondent, Role::Ceiling));
    assert!(
        served.await.expect("the stand-in"),
        "the client hung up on the relay instead of starting the attempt"
    );
    drop(joined);
}
