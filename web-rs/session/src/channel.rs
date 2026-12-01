//! The relay channel, over the driver's `WsSocket` seam — the channel rules
//! and the send-side halves of the envelope-numbering rules. One socket, one
//! router, one hello; control messages come out typed, envelope frames go
//! through the per-peer router, and every way the socket can end fails the
//! router so the engine unwinds instead of hanging.
//!
//! Pull-shaped rather than callback-shaped, one method as the single
//! socket reader: [`RelayChannel::next_control`] is the pump. Binary
//! frames are routed as a side effect of pumping, so whoever orchestrates
//! an attempt keeps pumping while the engine pulls frames — frames always
//! flow, as callbacks would, with the driver's pull ergonomics. Only one
//! `next_control` may be in flight at a time; the engine's
//! [`recv_frame`](RelayChannel::recv_frame) parks on the router and never
//! touches the socket.
//!
//! No protocol/crypto logic lives here: bytes and typed control frames,
//! shuttled.

use std::cell::{Cell, RefCell};

use sounding_protocol::{ClientMsg, Envelope, MAX_FRAME_BYTES, Opaque, Party, ServerMsg};
use sounding_web_driver::socket::{SocketEvent, WsSocket};

use crate::router::Router;
use sounding_web_run::ChannelError;

/// The Sounding's relay socket, bound and hello'd: the control channel
/// and the frame path both.
pub struct RelayChannel<S: WsSocket> {
    socket: S,
    router: Router,
    /// Which party this channel authenticated as. Known only after
    /// `Welcome`; the send side refuses to guess.
    party: Cell<Option<Party>>,
    /// Next outgoing envelope seq — this connection's numbering, restarted
    /// with the peer's connection on `PeerJoined`.
    out_seq: Cell<u64>,
    /// Set the moment the socket ends, however it ends; every later
    /// [`next_control`](Self::next_control) replays it without touching
    /// the socket again (the end is reported once, and the seam's
    /// never-read-past-Closed rule).
    terminal: RefCell<Option<ChannelError>>,
}

impl<S: WsSocket> RelayChannel<S> {
    /// Bind the slot: wait for the socket to open and say hello first.
    /// No timeout of its own — the browser decides when a connect has
    /// failed, and the reconnect loop above decides what to do about it.
    pub async fn bind(socket: S, token: &str) -> Result<RelayChannel<S>, ChannelError> {
        loop {
            match socket.next_event().await {
                SocketEvent::Open => break,
                SocketEvent::Closed { code, reason } => {
                    return Err(ChannelError(format!(
                        "the relay socket closed before it opened ({code} {reason})"
                    )));
                }
                SocketEvent::Error => {
                    return Err(ChannelError(
                        "the relay socket errored before it opened".into(),
                    ));
                }
                // Nothing else can precede open on a real socket; a fake
                // that scripts it is exercising the loop, not the contract.
                SocketEvent::Text(_) | SocketEvent::Binary(_) => {}
            }
        }
        let hello = serde_json::to_string(&ClientMsg::Hello {
            token: token.to_string(),
        })
        .expect("a hello is one string field; serializing it cannot fail");
        socket
            .send_text(&hello)
            .map_err(|e| ChannelError::of("the hello would not send", e))?;
        Ok(RelayChannel {
            socket,
            router: Router::new(),
            party: Cell::new(None),
            out_seq: Cell::new(0),
            terminal: RefCell::new(None),
        })
    }

    /// Which party this channel authenticated as. `None` until `Welcome`.
    pub fn party(&self) -> Option<Party> {
        self.party.get()
    }

    /// The pump and the single socket reader: the next control message,
    /// with binary frames routed to [`recv_frame`](Self::recv_frame)'s
    /// queues on the way. Channel-level bookkeeping happens here —
    /// `Welcome` fixes the party, `PeerJoined` restarts both
    /// directions' numbering — and everything is still returned to
    /// the caller, whose bookkeeping is its own.
    ///
    /// Every way the socket can end — close, error, an unparseable control
    /// frame, an undecodable or lawless envelope — fails the
    /// router, sticks, and comes back as `Err` here and on
    /// every later call.
    pub async fn next_control(&self) -> Result<ServerMsg, ChannelError> {
        if let Some(error) = self.terminal.borrow().as_ref() {
            return Err(error.clone());
        }
        loop {
            match self.socket.next_event().await {
                SocketEvent::Text(json) => match serde_json::from_str::<ServerMsg>(&json) {
                    Ok(msg) => {
                        self.bookkeep(&msg);
                        return Ok(msg);
                    }
                    Err(e) => {
                        return Err(self.finish(ChannelError::of(
                            "the relay sent an unparseable control message",
                            e,
                        )));
                    }
                },
                SocketEvent::Binary(bytes) => {
                    if let Err(error) = self.route(&bytes) {
                        return Err(self.finish(error));
                    }
                }
                SocketEvent::Error => {
                    // Not yet terminal on its own — the close that follows
                    // says what there is to say (the seam's contract) — but
                    // a socket the browser distrusts is not one to keep
                    // reading; fall through to that close.
                    continue;
                }
                SocketEvent::Closed { code, reason } => {
                    return Err(self.finish(ChannelError(format!(
                        "the relay socket closed ({code} {reason})"
                    ))));
                }
                SocketEvent::Open => continue,
            }
        }
    }

    /// One incoming envelope: decode, check it is lawful, hand it to the
    /// router. A frame this channel cannot attribute — undecodable, before
    /// `Welcome`, or claiming to be from this party — is the relay
    /// violating the wire contract, not something to route
    /// around.
    fn route(&self, bytes: &[u8]) -> Result<(), ChannelError> {
        let envelope =
            Envelope::decode(bytes).map_err(|e| ChannelError::of("undecodable envelope", e))?;
        if envelope.payload.0.len() > MAX_FRAME_BYTES {
            return Err(ChannelError(format!(
                "an envelope of {} bytes, over the {MAX_FRAME_BYTES}-byte frame limit",
                envelope.payload.0.len()
            )));
        }
        let Some(party) = self.party.get() else {
            return Err(ChannelError(
                "the relay sent an envelope before Welcome".into(),
            ));
        };
        if envelope.from != party.peer() {
            return Err(ChannelError(format!(
                "an envelope claiming to be from {:?}, which this channel is",
                envelope.from
            )));
        }
        self.router
            .deliver(envelope.from, envelope.seq, envelope.payload.0);
        Ok(())
    }

    /// The channel-level side effects of a control message; the message
    /// itself still goes to the caller.
    fn bookkeep(&self, msg: &ServerMsg) {
        match msg {
            ServerMsg::Welcome { party, .. } => {
                self.party.set(Some(*party));
            }
            ServerMsg::PeerJoined => {
                // The peer is on a connection this socket has never
                // exchanged a frame with, so the numbering restarts at 0 in
                // *both* directions: theirs because their socket is new,
                // ours because their fresh receive side expects ours to.
                // relayd sends PeerJoined before it can forward anything
                // from that connection, and messages on one socket arrive
                // in order, so there is no window where a frame is numbered
                // under the old scheme after the reset.
                self.out_seq.set(0);
                if let Some(party) = self.party.get() {
                    self.router.peer_reconnected(party.peer());
                }
            }
            _ => {}
        }
    }

    /// Fail everything once, remember why, and answer with it.
    fn finish(&self, error: ChannelError) -> ChannelError {
        self.router.fail(error.clone());
        *self.terminal.borrow_mut() = Some(error.clone());
        error
    }

    /// Send a control message (JSON text frame).
    pub fn send_control(&self, msg: &ClientMsg) -> Result<(), ChannelError> {
        let json = serde_json::to_string(msg)
            .map_err(|e| ChannelError::of("a control message would not serialize", e))?;
        self.socket
            .send_text(&json)
            .map_err(|e| ChannelError::of("a control message would not send", e))
    }

    /// Send one envelope to the peer, assigning the next seq in this
    /// connection's outgoing direction. Sending before `Welcome` is
    /// a programming error — the sender's party index is not yet known
    /// — and fails at call time.
    pub fn send_frame(&self, payload: Vec<u8>) -> Result<(), ChannelError> {
        let party = self
            .party
            .get()
            .expect("cannot send a frame before Welcome is received");
        let seq = self.out_seq.get();
        self.out_seq.set(seq + 1);
        let envelope = Envelope {
            seq,
            from: party,
            payload: Opaque(payload),
        };
        self.socket
            .send_bytes(&envelope.encode())
            .map_err(|e| ChannelError::of(&format!("could not send frame {seq}"), e))
    }

    /// The next frame from `from`, or a park until one arrives — the router's
    /// rules verbatim. Never touches the socket: frames arrive while
    /// [`next_control`](Self::next_control) pumps.
    pub fn recv_frame(
        &self,
        from: Party,
    ) -> impl std::future::Future<Output = Result<Vec<u8>, ChannelError>> {
        self.router.recv(from)
    }

    /// Release the previous attempt's claim on this channel: the
    /// retry rides this same socket, and the numbering is the socket's.
    pub fn discard_attempt(&self) {
        self.router
            .discard_attempt(&ChannelError("this attempt was abandoned".into()));
    }

    /// Close the socket. The `Closed` event still arrives through the
    /// pump, which is where the router fails and the error sticks.
    pub fn close(&self) {
        self.socket.close();
    }
}

#[cfg(test)]
mod tests {
    use futures_util::FutureExt;
    use sounding_protocol::{Role, SoundingState};
    use sounding_web_driver::fakes::FakeSocket;
    use std::rc::Rc;

    use super::*;

    fn welcome(party: Party) -> String {
        serde_json::to_string(&ServerMsg::Welcome {
            party,
            state: SoundingState::Lobby,
            peer_present: false,
            role: Role::Ceiling,
            attempt: 1,
            expires_in_seconds: 300,
        })
        .expect("a welcome serializes")
    }

    fn envelope(from: Party, seq: u64, payload: &[u8]) -> Vec<u8> {
        Envelope {
            seq,
            from,
            payload: Opaque(payload.to_vec()),
        }
        .encode()
    }

    /// The socket, scripted through open, and the channel bound over it.
    async fn bound(socket: &Rc<FakeSocket>) -> RelayChannel<Rc<FakeSocket>> {
        socket.script(SocketEvent::Open);
        RelayChannel::bind(Rc::clone(socket), "token-1")
            .await
            .expect("an opened socket binds")
    }

    /// A channel that has heard its Welcome as the Initiator.
    async fn welcomed(socket: &Rc<FakeSocket>) -> RelayChannel<Rc<FakeSocket>> {
        let channel = bound(socket).await;
        socket.script(SocketEvent::Text(welcome(Party::Initiator)));
        channel.next_control().await.expect("the welcome");
        channel
    }

    /// Hello is the first frame, sent only once the socket opens,
    /// and it is the wire's exact JSON.
    #[tokio::test]
    async fn hello_is_the_first_frame_and_waits_for_open() {
        let socket = Rc::new(FakeSocket::new());
        assert!(socket.sent().is_empty());
        let _channel = bound(&socket).await;
        assert_eq!(
            socket.sent(),
            vec![r#"{"type":"hello","token":"token-1"}"#.to_string()]
        );
    }

    /// A socket that dies before opening never binds — the reconnect loop
    /// above decides what happens next, not this layer.
    #[tokio::test]
    async fn a_socket_that_closes_before_opening_does_not_bind() {
        let socket = Rc::new(FakeSocket::new());
        socket.script(SocketEvent::Closed {
            code: 1006,
            reason: "refused".into(),
        });
        let error = RelayChannel::bind(Rc::clone(&socket), "token-1")
            .await
            .err()
            .expect("no open, no bind");
        assert!(error.0.contains("before it opened"), "{error}");
        assert!(socket.sent().is_empty(), "no hello on a dead socket");
    }

    /// The Welcome comes back typed, and the channel now knows which
    /// party it is.
    #[tokio::test]
    async fn welcome_is_dispatched_and_fixes_the_party() {
        let socket = Rc::new(FakeSocket::new());
        let channel = bound(&socket).await;
        assert_eq!(channel.party(), None);
        socket.script(SocketEvent::Text(welcome(Party::Respondent)));
        let msg = channel.next_control().await.expect("the welcome");
        assert!(matches!(
            msg,
            ServerMsg::Welcome {
                party: Party::Respondent,
                ..
            }
        ));
        assert_eq!(channel.party(), Some(Party::Respondent));
    }

    /// Binary frames are routed to the frame queues as a side effect
    /// of pumping; control messages come back to the pumper.
    #[tokio::test]
    async fn envelopes_route_to_the_frame_queue_while_pumping() {
        let socket = Rc::new(FakeSocket::new());
        let channel = welcomed(&socket).await;
        socket.script(SocketEvent::Binary(envelope(Party::Respondent, 0, &[7])));
        socket.script(SocketEvent::Text(
            serde_json::to_string(&ServerMsg::PeerLeft).unwrap(),
        ));
        let msg = channel.next_control().await.expect("the control frame");
        assert!(matches!(msg, ServerMsg::PeerLeft));
        assert_eq!(channel.recv_frame(Party::Respondent).await, Ok(vec![7]));
    }

    /// After Welcome, outgoing envelopes carry this party's
    /// index and a per-connection seq starting at 0.
    #[tokio::test]
    async fn send_frame_numbers_the_outgoing_direction_from_zero() {
        let socket = Rc::new(FakeSocket::new());
        let channel = welcomed(&socket).await;
        channel.send_frame(vec![1]).expect("frame 0 sends");
        channel.send_frame(vec![2]).expect("frame 1 sends");
        let sent = socket.sent_bytes();
        let first = Envelope::decode(&sent[0]).expect("frame 0 decodes");
        let second = Envelope::decode(&sent[1]).expect("frame 1 decodes");
        assert_eq!((first.seq, first.from), (0, Party::Initiator));
        assert_eq!((second.seq, second.from), (1, Party::Initiator));
        assert_eq!(second.payload.0, vec![2]);
    }

    /// Sending before Welcome is a programming error at call time.
    #[tokio::test]
    #[should_panic(expected = "before Welcome")]
    async fn send_frame_before_welcome_panics() {
        let socket = Rc::new(FakeSocket::new());
        let channel = bound(&socket).await;
        let _ = channel.send_frame(vec![1]);
    }

    /// PeerJoined restarts the numbering in both directions — the
    /// peer's receive side is new, and so is their sending socket.
    #[tokio::test]
    async fn peer_joined_restarts_both_directions_at_zero() {
        let socket = Rc::new(FakeSocket::new());
        let channel = welcomed(&socket).await;

        // One frame each way under the old connection's numbering.
        channel.send_frame(vec![1]).expect("outgoing frame 0");
        socket.script(SocketEvent::Binary(envelope(Party::Respondent, 0, &[1])));

        socket.script(SocketEvent::Text(
            serde_json::to_string(&ServerMsg::PeerJoined).unwrap(),
        ));
        let msg = channel.next_control().await.expect("peer_joined");
        assert!(matches!(msg, ServerMsg::PeerJoined));

        // Their new connection's first frame is seq 0 again and must not
        // be read as a duplicate.
        socket.script(SocketEvent::Binary(envelope(Party::Respondent, 0, &[2])));
        socket.script(SocketEvent::Text(
            serde_json::to_string(&ServerMsg::PeerLeft).unwrap(),
        ));
        channel.next_control().await.expect("the pump ran");
        assert_eq!(channel.recv_frame(Party::Respondent).await, Ok(vec![2]));

        // And ours restarts at 0 for their fresh receive side.
        channel.send_frame(vec![3]).expect("outgoing frame 0 again");
        let sent = socket.sent_bytes();
        let last = Envelope::decode(sent.last().unwrap()).expect("decodes");
        assert_eq!(last.seq, 0);
    }

    /// An unparseable control frame is a relay bug — the channel
    /// ends, the router fails, the engine unwinds.
    #[tokio::test]
    async fn an_unparseable_control_frame_fails_the_channel() {
        let socket = Rc::new(FakeSocket::new());
        let channel = welcomed(&socket).await;
        let mut parked = Box::pin(channel.recv_frame(Party::Respondent));
        assert!((&mut parked).now_or_never().is_none());
        socket.script(SocketEvent::Text("not a server message".into()));
        let error = channel.next_control().await.expect_err("a relay bug");
        assert!(error.0.contains("unparseable"), "{error}");
        assert!(parked.await.unwrap_err().0.contains("unparseable"));
    }

    /// An envelope the channel cannot attribute — undecodable,
    /// pre-Welcome, or claiming this party's own index — fails the channel.
    #[tokio::test]
    async fn a_lawless_envelope_fails_the_channel() {
        // Undecodable: too short to be an envelope at all.
        let socket = Rc::new(FakeSocket::new());
        let channel = welcomed(&socket).await;
        socket.script(SocketEvent::Binary(vec![1, 2]));
        let error = channel.next_control().await.expect_err("undecodable");
        assert!(error.0.contains("undecodable"), "{error}");

        // Before Welcome: a binary frame cannot precede RUNNING, let alone
        // the Welcome (the silent re-confirm's never-before-RUNNING rule,
        // at the wire).
        let socket = Rc::new(FakeSocket::new());
        let channel = bound(&socket).await;
        socket.script(SocketEvent::Binary(envelope(Party::Respondent, 0, &[1])));
        let error = channel.next_control().await.expect_err("pre-welcome");
        assert!(error.0.contains("before Welcome"), "{error}");

        // From this party's own index: the relay echoing nonsense.
        let socket = Rc::new(FakeSocket::new());
        let channel = welcomed(&socket).await;
        socket.script(SocketEvent::Binary(envelope(Party::Initiator, 0, &[1])));
        let error = channel.next_control().await.expect_err("wrong sender");
        assert!(error.0.contains("claiming"), "{error}");

        // Over the frame limit relayd itself enforces.
        let socket = Rc::new(FakeSocket::new());
        let channel = welcomed(&socket).await;
        socket.script(SocketEvent::Binary(envelope(
            Party::Respondent,
            0,
            &vec![0; MAX_FRAME_BYTES + 1],
        )));
        // Bounded: a channel that queued the frame instead would wait for a
        // control message for ever.
        let error = tokio::time::timeout(std::time::Duration::from_secs(5), channel.next_control())
            .await
            .expect("the channel fails at once, it does not queue the frame")
            .expect_err("oversized");
        assert!(error.0.contains("frame limit"), "{error}");
    }

    /// The close ends everything once — the parked recv is
    /// rejected, and every later pump call replays the same error without
    /// touching the socket again.
    #[tokio::test]
    async fn close_fails_everything_once_and_sticks() {
        let socket = Rc::new(FakeSocket::new());
        let channel = welcomed(&socket).await;
        let mut parked = Box::pin(channel.recv_frame(Party::Respondent));
        assert!((&mut parked).now_or_never().is_none());

        socket.script(SocketEvent::Closed {
            code: 1001,
            reason: "going away".into(),
        });
        let error = channel.next_control().await.expect_err("the close");
        assert!(error.0.contains("closed"), "{error}");
        assert!(parked.await.unwrap_err().0.contains("closed"));

        // Sticky: the socket's script is empty, so a second read would
        // hang forever — the latch answers instead (the seam's
        // never-read-past-Closed rule).
        let again = channel.next_control().await.expect_err("still closed");
        assert_eq!(again, error);
    }

    /// Control messages serialize onto the wire as the typed ClientMsg —
    /// the confirmed/handshake-failed/ack announcements the session sends.
    #[tokio::test]
    async fn send_control_writes_the_typed_wire_json() {
        let socket = Rc::new(FakeSocket::new());
        let channel = welcomed(&socket).await;
        channel
            .send_control(&ClientMsg::Confirmed { attempt: 2 })
            .expect("a control message sends");
        assert_eq!(
            socket.sent().last().unwrap(),
            r#"{"type":"confirmed","attempt":2}"#
        );
    }

    /// At the channel surface, discarding the attempt frees the
    /// parked recv but the channel and its numbering live on.
    #[tokio::test]
    async fn discard_attempt_frees_the_recv_but_not_the_channel() {
        let socket = Rc::new(FakeSocket::new());
        let channel = welcomed(&socket).await;
        let mut parked = Box::pin(channel.recv_frame(Party::Respondent));
        assert!((&mut parked).now_or_never().is_none());
        channel.discard_attempt();
        assert!(parked.await.unwrap_err().0.contains("abandoned"));

        // The next attempt reads from the same socket, same numbering.
        socket.script(SocketEvent::Binary(envelope(Party::Respondent, 0, &[9])));
        socket.script(SocketEvent::Text(
            serde_json::to_string(&ServerMsg::PeerLeft).unwrap(),
        ));
        channel.next_control().await.expect("the pump ran");
        assert_eq!(channel.recv_frame(Party::Respondent).await, Ok(vec![9]));
    }
}
