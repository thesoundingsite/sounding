//! The WebRTC half of a non-browser party: one peer connection, one ordered
//! and reliable data channel, and the engine [`Transport`] over it.
//!
//! Deliberately the same plumbing as the relay path, not a parallel one: the
//! identical [`Envelope`] codec, the same strict per-direction FIFO, the same
//! "a dead pipe fails the receive rather than parking the engine forever"
//! rule. Only the pipe changes — which is exactly what the spec claims
//! (`docs/signaling.md` §2), so the code had better say it too.
//! The browser's implementation of the same thing is the web driver's
//! `transport.rs` (`web-rs/driver`).
//!
//! Three properties of webrtc-rs are load-bearing here, all three measured
//! live against this stack:
//!
//! 1. **It writes no `a=max-message-size` into its SDP.** An absent attribute
//!    means 64 KiB to the peer (RFC 8841 §6.1), which is under any sane
//!    usability gate — `sounding_peer::channel_is_usable` refuses a stock
//!    webrtc-rs answer. So the copy of the session description
//!    that goes *on the wire* carries the attribute
//!    ([`advertising_max_message_size`]); the pristine one goes to
//!    `set_local_description`, because a munged local description is a lie
//!    told to one's own stack.
//! 2. **The send ceiling defaults to 64 KiB** and the effective limit is
//!    `min(remote advertised, it)`, so it is raised to [`MAX_FRAME_BYTES`] —
//!    the same ceiling the relay channel has and the same one browsers
//!    negotiate.
//! 3. **The convenient `on_message` API hard-closes the channel above 64 KiB**
//!    (its read loop owns a fixed `u16::MAX` buffer and a larger reassembled
//!    message errors it, which fires `on_error` *and* closes the channel). The
//!    supported escape is detached data channels, where the caller owns the
//!    read buffer — which is why [`Messages`] is shaped around a buffer this
//!    crate allocates, sized for a whole [`MAX_FRAME_BYTES`] frame plus its
//!    envelope header.

use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use sounding_core::Transport;
use sounding_protocol::{ENVELOPE_HEADER_BYTES, Envelope, MAX_FRAME_BYTES, Opaque, Party};
use tokio::sync::{Mutex, mpsc};
use webrtc::api::APIBuilder;
use webrtc::api::setting_engine::{SctpMaxMessageSize, SettingEngine};
use webrtc::data::data_channel::DataChannel as DetachedDataChannel;
use webrtc::data_channel::RTCDataChannel;
use webrtc::data_channel::data_channel_init::RTCDataChannelInit;
use webrtc::ice_transport::ice_candidate::{RTCIceCandidate, RTCIceCandidateInit};
use webrtc::ice_transport::ice_connection_state::RTCIceConnectionState;
use webrtc::ice_transport::ice_server::RTCIceServer;
use webrtc::peer_connection::RTCPeerConnection;
use webrtc::peer_connection::configuration::RTCConfiguration;
use webrtc::peer_connection::policy::ice_transport_policy::RTCIceTransportPolicy;
use webrtc::peer_connection::sdp::session_description::RTCSessionDescription;

use crate::peer::{DATA_CHANNEL_LABEL, SignalPayload, TransportPath};

/// What this client advertises it will accept in one message, and the ceiling
/// it will send up to: the published [`MAX_FRAME_BYTES`], so a data channel is
/// interchangeable with the relay channel it replaces.
pub const ADVERTISED_MAX_MESSAGE_BYTES: usize = MAX_FRAME_BYTES;

/// What a peer that advertised nothing is taken to accept (RFC 8841 §6.1).
/// Well under the usability gate, which is the point: it is the value that
/// would otherwise be discovered mid-run, on the first large frame.
pub const UNANNOUNCED_MAX_MESSAGE_BYTES: usize = 64 * 1024;

/// The SDP attribute both halves of this file are about.
const MAX_MESSAGE_SIZE_ATTRIBUTE: &str = "a=max-message-size:";

/// A data-channel failure. Carries no payload bytes and no Bound, like the
/// relay path's own wire error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelError(pub String);

impl std::fmt::Display for ChannelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ChannelError {}

impl ChannelError {
    pub(crate) fn of(what: &str, e: impl std::fmt::Display) -> ChannelError {
        ChannelError(format!("{what}: {e}"))
    }
}

/// The session description as it goes **on the wire**: webrtc-rs's own, plus
/// the `a=max-message-size` line it never writes.
///
/// Idempotent — a description that already carries the attribute (a future
/// webrtc-rs that learned to write one) is returned untouched, because two
/// attributes would be a worse answer than none.
pub fn advertising_max_message_size(sdp: &str) -> String {
    if sdp.contains(MAX_MESSAGE_SIZE_ATTRIBUTE) {
        return sdp.to_string();
    }
    format!("{sdp}{MAX_MESSAGE_SIZE_ATTRIBUTE}{ADVERTISED_MAX_MESSAGE_BYTES}\r\n")
}

/// What the peer's session description says it will accept in one message —
/// the number the usability gate judges
/// ([`crate::peer::channel_is_usable`]).
///
/// This is what a browser reports as `RTCPeerConnection.sctp.maxMessageSize`
/// on its side of the same channel. It is read from the SDP because webrtc-rs
/// keeps the negotiated value to itself; the effective *send* limit is this
/// capped by our own [`ADVERTISED_MAX_MESSAGE_BYTES`], which is exactly how
/// the SCTP association computes it.
pub fn advertised_max_message_bytes(sdp: &str) -> usize {
    sdp.lines()
        .filter_map(|line| line.trim().strip_prefix(MAX_MESSAGE_SIZE_ATTRIBUTE))
        .find_map(|value| value.trim().parse::<usize>().ok())
        .unwrap_or(UNANNOUNCED_MAX_MESSAGE_BYTES)
}

/// Which way an agreed channel actually flows, read off the selected ICE
/// candidate pair as webrtc-rs renders it — the one fact about the path only
/// the endpoints can see, and the whole content of a `transport_report`.
///
/// `None` when the rendering is not one this can read: the report is
/// volunteered, so saying nothing beats volunteering a guess.
///
/// The rendering is webrtc-rs's `RTCIceCandidatePair`/`RTCIceCandidate`
/// `Display` — `(local) udp relay 127.0.0.1:49170 <-> (remote) udp host …` —
/// parsed here because the pair's two candidates are private fields with no
/// accessor in 0.14.
pub fn path_of_selected_pair(rendered: &str) -> Option<TransportPath> {
    let (local, remote) = rendered.split_once(" <-> ")?;
    let kind = |side: &str| -> Option<String> {
        // "(local) udp relay 127.0.0.1:49170" — protocol, then the type.
        side.split_whitespace().nth(2).map(str::to_string)
    };
    let (local, remote) = (kind(local)?, kind(remote)?);
    let known = |k: &str| matches!(k, "relay" | "host" | "srflx" | "prflx");
    if !known(&local) || !known(&remote) {
        return None;
    }
    // Either end on a TURN relay means the bytes go through TURN.
    if local == "relay" || remote == "relay" {
        return Some(TransportPath::Turn);
    }
    Some(TransportPath::Direct)
}

/// The ICE servers one peer connection runs with: a TURN username and
/// credential pair, and credential-less STUN URIs beside it.
///
/// The pair is opaque and placed in an ICE server entry as given.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IceServers {
    pub turn_urls: Vec<String>,
    pub username: String,
    pub credential: String,
    pub stun_urls: Vec<String>,
}

impl IceServers {
    /// The two entries webrtc-rs takes: TURN with the minted pair, STUN with
    /// no credentials at all — STUN needs no secret, which is why the spec
    /// keeps the two lists apart.
    fn entries(&self) -> Vec<RTCIceServer> {
        let mut entries = Vec::new();
        if !self.turn_urls.is_empty() {
            entries.push(RTCIceServer {
                urls: self.turn_urls.clone(),
                username: self.username.clone(),
                credential: self.credential.clone(),
            });
        }
        if !self.stun_urls.is_empty() {
            entries.push(RTCIceServer {
                urls: self.stun_urls.clone(),
                ..RTCIceServer::default()
            });
        }
        entries
    }
}

/// Something that happened to this attempt's peer connection, in the order it
/// happened. The driver turns each into a `docs/signaling.md` §5 event.
#[derive(Debug)]
pub enum PeerEvent {
    /// One trickled local candidate, or the end of them, ready for the wire.
    Local(SignalPayload),
    /// This side's data channel is open and detached, with what the peer said
    /// it will accept in one message.
    ChannelOpen {
        channel: Arc<DetachedDataChannel>,
        peer_max_message_bytes: usize,
    },
    /// ICE found no path at all. Nothing is gained by holding the window open
    /// for the rest of its run.
    IceFailed,
}

/// One attempt's peer connection: fresh per attempt, like the negotiation it
/// belongs to (`docs/signaling.md` §5 rule 7).
pub struct PeerLink {
    connection: Arc<RTCPeerConnection>,
    events: Mutex<mpsc::UnboundedReceiver<PeerEvent>>,
    /// The sender the callbacks push onto — held so the Initiator's own data
    /// channel, created after construction, can announce itself the same way
    /// the Respondent's arriving one does.
    announce: mpsc::UnboundedSender<PeerEvent>,
    /// Candidates that outran the description they belong to. webrtc-rs
    /// refuses one before a remote description exists, and a trickled
    /// candidate routinely arrives first.
    held: Mutex<Vec<RTCIceCandidateInit>>,
    remote_set: Mutex<bool>,
}

impl PeerLink {
    /// Build this attempt's peer connection, or fail — and a failure here is
    /// an ordinary `ws_relay` verdict, not an error the caller reports
    /// anywhere: it is the native shape of "no WebRTC in this browser".
    ///
    /// `force_turn` forces every candidate through TURN
    /// (`iceTransportPolicy: "relay"`, browser-side).
    pub async fn new(ice: &IceServers, force_turn: bool) -> Result<PeerLink, ChannelError> {
        let mut settings = SettingEngine::default();
        // Sharp edge 2: without this the effective send limit is 64 KiB and a
        // real protocol frame fails to send.
        settings.set_sctp_max_message_size_can_send(SctpMaxMessageSize::Bounded(
            ADVERTISED_MAX_MESSAGE_BYTES as u32,
        ));
        // Sharp edge 3: the caller owns the read buffer, or the first large
        // frame kills the channel.
        settings.detach_data_channels();
        let api = APIBuilder::new().with_setting_engine(settings).build();

        let connection = api
            .new_peer_connection(RTCConfiguration {
                ice_servers: ice.entries(),
                ice_transport_policy: if force_turn {
                    RTCIceTransportPolicy::Relay
                } else {
                    RTCIceTransportPolicy::All
                },
                ..RTCConfiguration::default()
            })
            .await
            .map_err(|e| ChannelError::of("no peer connection", e))?;
        let connection = Arc::new(connection);

        let (events, receiver) = mpsc::unbounded_channel();
        let outbound = events.clone();
        connection.on_ice_candidate(Box::new(move |candidate: Option<RTCIceCandidate>| {
            let outbound = outbound.clone();
            Box::pin(async move {
                let payload = match candidate {
                    Some(candidate) => match candidate.to_json() {
                        Ok(init) => SignalPayload::Candidate {
                            candidate: init.candidate,
                            // Present-as-null, never absent: one wire shape
                            // (`docs/signaling.md` §4).
                            sdp_mid: init.sdp_mid,
                            sdp_m_line_index: init.sdp_mline_index,
                        },
                        // A candidate this stack will not render is one the
                        // peer cannot use either; ICE has others.
                        Err(_) => return,
                    },
                    // Said explicitly so the peer need not infer it
                    // (`docs/signaling.md` §4).
                    None => SignalPayload::EndOfCandidates,
                };
                let _ = outbound.send(PeerEvent::Local(payload));
            })
        }));

        let failures = events.clone();
        connection.on_ice_connection_state_change(Box::new(move |state: RTCIceConnectionState| {
            let failures = failures.clone();
            Box::pin(async move {
                if state == RTCIceConnectionState::Failed {
                    let _ = failures.send(PeerEvent::IceFailed);
                }
            })
        }));

        // The Respondent's side: the Initiator creates the channel, this end
        // receives it.
        let arriving = Arc::clone(&connection);
        let opened = events.clone();
        connection.on_data_channel(Box::new(move |channel: Arc<RTCDataChannel>| {
            let connection = Arc::clone(&arriving);
            let opened = opened.clone();
            Box::pin(async move {
                if channel.label() == DATA_CHANNEL_LABEL {
                    detach_on_open(channel, connection, opened);
                }
            })
        }));

        Ok(PeerLink {
            connection,
            events: Mutex::new(receiver),
            announce: events,
            held: Mutex::new(Vec::new()),
            remote_set: Mutex::new(false),
        })
    }

    /// The next thing that happened to this connection.
    ///
    /// Parks forever once nothing more can arrive, which is the shape a
    /// `select!` arm wants: this connection having gone quiet is not a verdict
    /// — the negotiation window is what decides.
    pub async fn next_event(&self) -> PeerEvent {
        match self.events.lock().await.recv().await {
            Some(event) => event,
            None => std::future::pending().await,
        }
    }

    /// The Initiator's opening move (`docs/signaling.md` §4: the Initiator is
    /// always the offerer): create the one data channel, and the offer that
    /// announces it. What comes back is the description **for the wire**.
    pub async fn offer(&self) -> Result<String, ChannelError> {
        let channel = self
            .connection
            .create_data_channel(
                DATA_CHANNEL_LABEL,
                Some(RTCDataChannelInit {
                    // Ordered and reliable, like the relay channel it
                    // replaces: no `max_retransmits`, no
                    // `max_packet_life_time`.
                    ordered: Some(true),
                    ..RTCDataChannelInit::default()
                }),
            )
            .await
            .map_err(|e| ChannelError::of("no data channel", e))?;
        detach_on_open(channel, Arc::clone(&self.connection), self.announce.clone());

        let offer = self
            .connection
            .create_offer(None)
            .await
            .map_err(|e| ChannelError::of("no offer", e))?;
        let wire = advertising_max_message_size(&offer.sdp);
        self.connection
            .set_local_description(offer)
            .await
            .map_err(|e| ChannelError::of("the offer would not set", e))?;
        Ok(wire)
    }

    /// The Respondent's move: take the peer's offer and produce the answer
    /// **for the wire**.
    pub async fn answer(&self, offer: &str) -> Result<String, ChannelError> {
        let offer = RTCSessionDescription::offer(offer.to_string())
            .map_err(|e| ChannelError::of("unreadable offer", e))?;
        self.connection
            .set_remote_description(offer)
            .await
            .map_err(|e| ChannelError::of("the offer would not set", e))?;
        self.drain_held().await;

        let answer = self
            .connection
            .create_answer(None)
            .await
            .map_err(|e| ChannelError::of("no answer", e))?;
        let wire = advertising_max_message_size(&answer.sdp);
        self.connection
            .set_local_description(answer)
            .await
            .map_err(|e| ChannelError::of("the answer would not set", e))?;
        Ok(wire)
    }

    /// The Initiator taking the peer's answer.
    pub async fn accept_answer(&self, answer: &str) -> Result<(), ChannelError> {
        let answer = RTCSessionDescription::answer(answer.to_string())
            .map_err(|e| ChannelError::of("unreadable answer", e))?;
        self.connection
            .set_remote_description(answer)
            .await
            .map_err(|e| ChannelError::of("the answer would not set", e))?;
        self.drain_held().await;
        Ok(())
    }

    /// One trickled candidate from the peer.
    ///
    /// A candidate the platform will not take is not a reason to end the
    /// negotiation: ICE either finds a path without it, or the window closes
    /// and this attempt takes the relay. So this never fails.
    pub async fn add_candidate(&self, candidate: RTCIceCandidateInit) {
        if !*self.remote_set.lock().await {
            self.held.lock().await.push(candidate);
            return;
        }
        let _ = self.connection.add_ice_candidate(candidate).await;
    }

    /// What the peer said it will accept in one message, from the description
    /// it sent. [`UNANNOUNCED_MAX_MESSAGE_BYTES`] if it said nothing, and if
    /// there is no remote description at all — which is not a channel this
    /// side would ever commit to anyway.
    pub async fn peer_max_message_bytes(&self) -> usize {
        match self.connection.remote_description().await {
            Some(description) => advertised_max_message_bytes(&description.sdp),
            None => UNANNOUNCED_MAX_MESSAGE_BYTES,
        }
    }

    /// Which way the agreed channel actually flows, for the volunteered
    /// `transport_report`. `None` while there is no selected pair, or when it
    /// cannot be read.
    pub async fn selected_path(&self) -> Option<TransportPath> {
        let pair = self
            .connection
            .sctp()
            .transport()
            .ice_transport()
            .get_selected_candidate_pair()
            .await?;
        path_of_selected_pair(&pair.to_string())
    }

    /// Let go of the connection. Nothing else needs it, and a client holding
    /// an open one keeps candidates — and, on the relay path, a TURN
    /// allocation — alive.
    pub async fn close(&self) {
        let _ = self.connection.close().await;
    }

    async fn drain_held(&self) {
        *self.remote_set.lock().await = true;
        for candidate in self.held.lock().await.drain(..) {
            let _ = self.connection.add_ice_candidate(candidate).await;
        }
    }
}

/// Detach the channel the moment it opens and announce it, with what the peer
/// said it will accept. Detached because the convenient API cannot carry this
/// protocol's frames (sharp edge 3).
fn detach_on_open(
    channel: Arc<RTCDataChannel>,
    connection: Arc<RTCPeerConnection>,
    opened: mpsc::UnboundedSender<PeerEvent>,
) {
    let handle = Arc::clone(&channel);
    channel.on_open(Box::new(move || {
        let channel = Arc::clone(&handle);
        let connection = Arc::clone(&connection);
        let opened = opened.clone();
        Box::pin(async move {
            let Ok(detached) = channel.detach().await else {
                // Nothing to commit `rtc` about: the window will close and
                // this attempt takes the relay.
                return;
            };
            let peer_max_message_bytes = match connection.remote_description().await {
                Some(description) => advertised_max_message_bytes(&description.sdp),
                None => UNANNOUNCED_MAX_MESSAGE_BYTES,
            };
            let _ = opened.send(PeerEvent::ChannelOpen {
                channel: detached,
                peer_max_message_bytes,
            });
        })
    }));
}

/// Whole messages in and out — all an [`RtcTransport`] needs of a data
/// channel, and the seam a unit test stands a queue in.
#[allow(async_fn_in_trait)]
pub trait Messages {
    /// Hands one whole message to the peer.
    async fn write(&self, message: Vec<u8>) -> Result<(), ChannelError>;
    /// Reads one whole message into `buffer` and returns its length. `Ok(0)`
    /// and every error alike mean the channel is gone.
    async fn read(&self, buffer: &mut [u8]) -> Result<usize, ChannelError>;
}

impl Messages for Arc<DetachedDataChannel> {
    async fn write(&self, message: Vec<u8>) -> Result<(), ChannelError> {
        DetachedDataChannel::write(self, &Bytes::from(message))
            .await
            .map(|_written| ())
            .map_err(|e| ChannelError::of("the data channel refused a frame", e))
    }

    async fn read(&self, buffer: &mut [u8]) -> Result<usize, ChannelError> {
        DetachedDataChannel::read(self, buffer)
            .await
            .map_err(|e| ChannelError::of("the data channel failed", e))
    }
}

/// The engine [`Transport`] over one ordered, reliable data channel.
///
/// Seq dedup is insurance rather than necessity: an ordered and reliable
/// channel neither reorders nor duplicates. Keeping it costs nothing and means
/// one set of expectations covers both transports — a gap is a correctness
/// failure on either pipe, because polytune matches frames positionally.
pub struct RtcTransport<M: Messages> {
    channel: M,
    party: Party,
    /// Next sequence number this direction will assign.
    send_seq: std::cell::Cell<u64>,
    /// Sequence number required on the next incoming frame.
    recv_seq: std::cell::Cell<u64>,
    /// The read buffer this side owns (sharp edge 3), big enough for a whole
    /// frame and its envelope header.
    buffer: Mutex<Vec<u8>>,
    /// The largest message this channel will carry: what the peer advertised,
    /// capped by what this side will send.
    send_limit: usize,
}

impl<M: Messages> RtcTransport<M> {
    /// A transport over `channel`, for a peer that advertised
    /// `peer_max_message_bytes`.
    pub fn new(channel: M, party: Party, peer_max_message_bytes: usize) -> RtcTransport<M> {
        RtcTransport {
            channel,
            party,
            send_seq: std::cell::Cell::new(0),
            recv_seq: std::cell::Cell::new(0),
            buffer: Mutex::new(vec![0u8; MAX_FRAME_BYTES + ENVELOPE_HEADER_BYTES]),
            send_limit: peer_max_message_bytes.min(ADVERTISED_MAX_MESSAGE_BYTES),
        }
    }
}

/// How long a `write` may sit unaccepted before this transport declares the
/// channel dead.
///
/// A healthy stack takes a whole frame in milliseconds on any path this
/// client runs (the 2PC's frames fit one congestion window within a couple of
/// round trips), so ten seconds is not a deadline a slow network can miss —
/// it exists because webrtc-sctp 0.13's send path can deadlock outright: a
/// message larger than its 128 KiB pending-queue budget is appended chunk by
/// chunk with the write loop woken only *after* the append returns, so if the
/// association goes quiet mid-append, the permits the append is waiting for
/// can never be freed (`PendingQueue::append_large` vs. `send_payload_data`'s
/// wake ordering). The protocol's largest frame is over that budget, so the
/// hang is reachable from healthy code. A write that stalls past this bound
/// is treated as channel death, which unwinds exactly like a disconnect and
/// retries — the same path a channel closed under a running attempt takes.
const WRITE_STALL_BOUND: Duration = Duration::from_secs(10);

impl<M: Messages> Transport for RtcTransport<M> {
    type Error = ChannelError;

    async fn send(&self, _to: Party, frame: Vec<u8>) -> Result<(), ChannelError> {
        let seq = self.send_seq.get();
        let envelope = Envelope {
            seq,
            from: self.party,
            payload: Opaque(frame),
        }
        .encode();
        if envelope.len() > self.send_limit {
            // Refused here rather than inside the stack's own `write`, which
            // reports it as a channel failure from within the engine's call
            // stack. This is the case the commit-time usability gate exists to
            // make impossible; if it happens anyway, say what happened.
            return Err(ChannelError(format!(
                "frame {seq} is {} B, over this channel's {} B message limit",
                envelope.len(),
                self.send_limit,
            )));
        }
        self.send_seq.set(seq + 1);
        match tokio::time::timeout(WRITE_STALL_BOUND, self.channel.write(envelope)).await {
            Ok(written) => written,
            Err(_elapsed) => Err(ChannelError(format!(
                "the data channel did not accept frame {seq} within {}s",
                WRITE_STALL_BOUND.as_secs(),
            ))),
        }
    }

    async fn recv(&self, from: Party) -> Result<Vec<u8>, ChannelError> {
        let mut buffer = self.buffer.lock().await;
        loop {
            let read = self.channel.read(&mut buffer).await?;
            if read == 0 {
                return Err(ChannelError("the data channel closed".into()));
            }
            let envelope = Envelope::decode(&buffer[..read])
                .map_err(|e| ChannelError::of("undecodable envelope", e))?;
            if envelope.from != from {
                return Err(ChannelError(format!(
                    "expected a frame from {from:?}, got one from {:?}",
                    envelope.from
                )));
            }
            let expected = self.recv_seq.get();
            if envelope.seq < expected {
                // A duplicate: dropped, not fatal. Nothing on an ordered and
                // reliable channel produces one, which is why this is
                // insurance rather than a code path with a story.
                continue;
            }
            if envelope.seq > expected {
                return Err(ChannelError(format!(
                    "expected frame {expected}, got frame {}",
                    envelope.seq
                )));
            }
            self.recv_seq.set(expected + 1);
            return Ok(envelope.payload.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use super::*;
    use crate::peer::channel_is_usable;

    /// A stock webrtc-rs answer: everything but the attribute this file adds.
    const BARE_SDP: &str = "v=0\r\no=- 1 2 IN IP4 127.0.0.1\r\ns=-\r\nt=0 0\r\n\
         m=application 9 UDP/DTLS/SCTP webrtc-datachannel\r\na=sctp-port:5000\r\n";

    /// A pair of queues standing in for a data channel, so the framing rules
    /// can be tested without a network. These in-process tests are all that
    /// exercises this file: no suite drives a real data channel end to end,
    /// because paid Soundings run over the relay only.
    #[derive(Default)]
    struct Queue {
        sent: Mutex<Vec<Vec<u8>>>,
        inbox: Mutex<VecDeque<Vec<u8>>>,
    }

    impl Queue {
        async fn holding(messages: Vec<Vec<u8>>) -> Queue {
            let queue = Queue::default();
            *queue.inbox.lock().await = messages.into();
            queue
        }
    }

    impl Messages for Queue {
        async fn write(&self, message: Vec<u8>) -> Result<(), ChannelError> {
            self.sent.lock().await.push(message);
            Ok(())
        }

        async fn read(&self, buffer: &mut [u8]) -> Result<usize, ChannelError> {
            match self.inbox.lock().await.pop_front() {
                Some(message) => {
                    buffer[..message.len()].copy_from_slice(&message);
                    Ok(message.len())
                }
                None => Err(ChannelError("the data channel closed".into())),
            }
        }
    }

    fn envelope(seq: u64, from: Party, payload: &[u8]) -> Vec<u8> {
        Envelope {
            seq,
            from,
            payload: Opaque(payload.to_vec()),
        }
        .encode()
    }

    #[test]
    fn the_description_on_the_wire_carries_the_size_webrtc_rs_never_writes() {
        let wire = advertising_max_message_size(BARE_SDP);
        assert!(
            wire.starts_with(BARE_SDP),
            "the description itself is untouched; the attribute is appended"
        );
        assert!(wire.ends_with("a=max-message-size:262144\r\n"), "{wire}");
        // And what the peer would read back off it is what this side meant.
        assert_eq!(advertised_max_message_bytes(&wire), MAX_FRAME_BYTES);
        assert!(channel_is_usable(
            advertised_max_message_bytes(&wire),
            MAX_FRAME_BYTES
        ));
    }

    #[test]
    fn a_description_that_already_says_it_is_left_alone() {
        let already = format!("{BARE_SDP}a=max-message-size:262144\r\n");
        assert_eq!(advertising_max_message_size(&already), already);
    }

    #[test]
    fn a_peer_that_advertised_nothing_is_read_as_the_rfc_default() {
        // RFC 8841 §6.1 — and the whole reason the gate exists: 64 KiB is
        // under it, so an unannounced peer is committed to the relay instead
        // of discovered mid-run.
        assert_eq!(
            advertised_max_message_bytes(BARE_SDP),
            UNANNOUNCED_MAX_MESSAGE_BYTES
        );
        assert!(!channel_is_usable(
            advertised_max_message_bytes(BARE_SDP),
            MAX_FRAME_BYTES
        ));
    }

    #[test]
    fn what_a_browser_advertises_is_read_off_its_description() {
        let browser = format!("{BARE_SDP}a=max-message-size:262144\r\na=setup:actpass\r\n");
        assert_eq!(advertised_max_message_bytes(&browser), 262_144);
        // A peer offering less than a whole frame is still read honestly; the
        // gate is what refuses it.
        let small = format!("{BARE_SDP}a=max-message-size:65536\r\n");
        assert_eq!(advertised_max_message_bytes(&small), 65_536);
        assert!(!channel_is_usable(
            advertised_max_message_bytes(&small),
            MAX_FRAME_BYTES
        ));
    }

    #[test]
    fn the_selected_pair_says_direct_or_turn() {
        // webrtc-rs's own rendering of a pair (RTCIceCandidatePair::Display
        // over RTCIceCandidate::Display).
        assert_eq!(
            path_of_selected_pair(
                "(local) udp host 127.0.0.1:54321 <-> (remote) udp prflx 127.0.0.1:54322"
            ),
            Some(TransportPath::Direct)
        );
        assert_eq!(
            path_of_selected_pair(
                "(local) udp srflx 203.0.113.7:54321 <-> (remote) udp srflx 198.51.100.4:54322"
            ),
            Some(TransportPath::Direct)
        );
        // Either end on a TURN relay means the bytes go through TURN.
        assert_eq!(
            path_of_selected_pair(
                "(local) udp relay 127.0.0.1:49170 <-> (remote) udp host 127.0.0.1:54322"
            ),
            Some(TransportPath::Turn)
        );
        assert_eq!(
            path_of_selected_pair(
                "(local) udp host 127.0.0.1:54321 <-> (remote) udp relay 127.0.0.1:49180"
            ),
            Some(TransportPath::Turn)
        );
        // Unreadable: the report is volunteered, so nothing is volunteered.
        assert_eq!(path_of_selected_pair("who knows"), None);
        assert_eq!(
            path_of_selected_pair(
                "(local) udp unspecified 0.0.0.0:0 <-> (remote) udp host 127.0.0.1:1"
            ),
            None
        );
    }

    #[test]
    fn the_stun_urls_ride_beside_the_minted_pair_without_credentials() {
        let servers = IceServers {
            turn_urls: vec!["turn:relay.example.com:3478?transport=udp".into()],
            username: "1755205200".into(),
            credential: "dGVzdA==".into(),
            stun_urls: vec!["stun:stun.example.com:3478".into()],
        };
        let entries = servers.entries();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].username, "1755205200");
        assert_eq!(entries[0].credential, "dGVzdA==");
        assert_eq!(entries[1].urls, vec!["stun:stun.example.com:3478"]);
        assert!(
            entries[1].username.is_empty() && entries[1].credential.is_empty(),
            "STUN needs no secret, which is why the spec keeps the lists apart"
        );

        // A deployment with neither configured negotiates with no ICE servers
        // at all — host candidates still find a path on many networks.
        assert!(IceServers::default().entries().is_empty());
    }

    /// Pins the assumption the fallback rests on: a deployment whose TURN URI
    /// this stack cannot parse yields no peer connection at all, and that is
    /// an ordinary `ws_relay` verdict rather than a crash
    /// (`docs/signaling.md` §5 rule 2).
    /// What is asserted here is that the failure surfaces as an error and
    /// names itself.
    #[tokio::test]
    async fn a_turn_uri_this_stack_cannot_parse_yields_no_peer_connection() {
        let unusable = IceServers {
            turn_urls: vec!["turn:".to_string()],
            username: "u".into(),
            credential: "c".into(),
            stun_urls: vec![],
        };
        let refused = PeerLink::new(&unusable, false)
            .await
            .err()
            .expect("`turn:` with no host is not a URI this stack accepts");
        assert!(
            refused.to_string().starts_with("no peer connection"),
            "{refused}"
        );

        // And the ordinary case still builds one, with no ICE servers at all:
        // two parties on the same network find each other on host candidates.
        PeerLink::new(&IceServers::default(), false)
            .await
            .expect("a peer connection with no ICE servers")
            .close()
            .await;
    }

    #[tokio::test]
    async fn frames_ride_the_same_envelope_the_relay_channel_carries() {
        let transport = RtcTransport::new(Queue::default(), Party::Initiator, MAX_FRAME_BYTES);
        transport
            .send(Party::Respondent, b"first".to_vec())
            .await
            .expect("the channel took it");
        transport
            .send(Party::Respondent, b"second".to_vec())
            .await
            .expect("the channel took it");
        assert_eq!(
            *transport.channel.sent.lock().await,
            vec![
                envelope(0, Party::Initiator, b"first"),
                envelope(1, Party::Initiator, b"second"),
            ],
            "the seq numbering is the relay path's, per direction, from zero"
        );
    }

    /// A channel whose `write` never completes — the shape of the upstream
    /// webrtc-sctp deadlock ([`WRITE_STALL_BOUND`]): the future is accepted
    /// and then nothing ever happens.
    struct StalledChannel;

    impl Messages for StalledChannel {
        async fn write(&self, _message: Vec<u8>) -> Result<(), ChannelError> {
            std::future::pending().await
        }

        async fn read(&self, _buffer: &mut [u8]) -> Result<usize, ChannelError> {
            std::future::pending().await
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_write_that_stalls_forever_is_a_dead_channel_not_a_hung_party() {
        let transport = RtcTransport::new(StalledChannel, Party::Initiator, MAX_FRAME_BYTES);
        let refused = transport
            .send(Party::Respondent, b"a frame the stack never takes".to_vec())
            .await
            .expect_err("a stalled write must fail instead of hanging the 2PC");
        assert!(
            refused.to_string().contains("did not accept"),
            "the error says what happened: {refused}"
        );
    }

    #[tokio::test]
    async fn frames_come_back_in_order_and_a_gap_is_a_failure() {
        let queue = Queue::holding(vec![
            envelope(0, Party::Respondent, b"one"),
            envelope(2, Party::Respondent, b"three"),
        ])
        .await;
        let transport = RtcTransport::new(queue, Party::Initiator, MAX_FRAME_BYTES);
        assert_eq!(
            transport.recv(Party::Respondent).await.expect("frame 0"),
            b"one"
        );
        // polytune matches frames positionally, so a gap is a correctness
        // failure, not something to paper over.
        let gap = transport
            .recv(Party::Respondent)
            .await
            .expect_err("frame 1 never came");
        assert!(gap.to_string().contains("expected frame 1"), "{gap}");
    }

    #[tokio::test]
    async fn a_duplicate_is_dropped_rather_than_believed() {
        let queue = Queue::holding(vec![
            envelope(0, Party::Respondent, b"one"),
            envelope(0, Party::Respondent, b"one again"),
            envelope(1, Party::Respondent, b"two"),
        ])
        .await;
        let transport = RtcTransport::new(queue, Party::Initiator, MAX_FRAME_BYTES);
        assert_eq!(
            transport.recv(Party::Respondent).await.expect("frame 0"),
            b"one"
        );
        assert_eq!(
            transport.recv(Party::Respondent).await.expect("frame 1"),
            b"two",
            "the repeat was dropped, not delivered as the next frame"
        );
    }

    #[tokio::test]
    async fn a_frame_from_the_wrong_party_is_a_failure() {
        let queue = Queue::holding(vec![envelope(0, Party::Initiator, b"mine?")]).await;
        let transport = RtcTransport::new(queue, Party::Initiator, MAX_FRAME_BYTES);
        let wrong = transport
            .recv(Party::Respondent)
            .await
            .expect_err("that frame is this party's own");
        assert!(wrong.to_string().contains("Initiator"), "{wrong}");
    }

    #[tokio::test]
    async fn a_dead_channel_fails_the_receive_rather_than_parking_the_engine() {
        // The property `crates/core`'s transport seam owes the engine: recv
        // fails rather than hangs when the pipe dies, so `mpc()` unwinds.
        let transport = RtcTransport::new(Queue::default(), Party::Initiator, MAX_FRAME_BYTES);
        transport
            .recv(Party::Respondent)
            .await
            .expect_err("nothing more arrives on a dead channel");
    }

    #[tokio::test]
    async fn a_frame_over_the_channels_limit_is_refused_before_it_is_sent() {
        // The case the commit-time usability gate exists to prevent; if it
        // happens anyway the transport says so rather than letting the stack
        // report it from inside the engine's call stack.
        let transport = RtcTransport::new(Queue::default(), Party::Initiator, 65_536);
        let refused = transport
            .send(Party::Respondent, vec![0u8; 65_536])
            .await
            .expect_err("that frame does not fit");
        assert!(
            refused.to_string().contains("65536 B message limit"),
            "{refused}"
        );
        assert!(
            transport.channel.sent.lock().await.is_empty(),
            "nothing went on the wire"
        );

        // And the ceiling is this side's own when the peer offered more than
        // it: a frame of a whole MAX_FRAME_BYTES plus its header is over what
        // this client will send.
        let generous = RtcTransport::new(Queue::default(), Party::Initiator, usize::MAX);
        generous
            .send(Party::Respondent, vec![0u8; MAX_FRAME_BYTES])
            .await
            .expect_err("nothing sends more than it advertises");
    }
}
