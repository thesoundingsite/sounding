//! The engine [`Transport`] over one ordered, reliable data channel — the
//! browser twin of `crates/sounding-client/src/rtc.rs`'s `RtcTransport`,
//! ported frame-for-frame: the identical [`Envelope`] codec, the identical
//! seq rules, the identical "a dead pipe fails the receive rather than
//! parking the engine forever" rule. The spec (`docs/signaling.md` §2) is
//! what both copies answer to.
//!
//! The one structural difference from the native copy: the write-stall bound
//! runs on the [`Clock`] seam instead of `tokio::time`, because a browser
//! has no tokio reactor — a bounded wait here is the sleep raced against the
//! write, exactly the race the clock trait exists to let a fake script.

use std::cell::Cell;

use futures_util::future::{Either, select};
use sounding_core::Transport;
use sounding_peer::TransportPath;
use sounding_protocol::{ENVELOPE_HEADER_BYTES, Envelope, MAX_FRAME_BYTES, Opaque, Party};

use crate::DriverError;
use crate::clock::Clock;
use crate::peer::Messages;

/// What this client advertises it will accept in one message, and the
/// ceiling it will send up to: the published [`MAX_FRAME_BYTES`], so a data
/// channel is interchangeable with the relay channel it replaces. Ported
/// from `crates/sounding-client/src/rtc.rs`.
pub const ADVERTISED_MAX_MESSAGE_BYTES: usize = MAX_FRAME_BYTES;

/// What a peer that advertised nothing is taken to accept (RFC 8841 §6.1).
/// Well under the usability gate, which is the point: it is the value that
/// would otherwise be discovered mid-run, on the first large frame. Ported
/// from `crates/sounding-client/src/rtc.rs`.
pub const UNANNOUNCED_MAX_MESSAGE_BYTES: usize = 64 * 1024;

/// The SDP attribute the two helpers below are about.
const MAX_MESSAGE_SIZE_ATTRIBUTE: &str = "a=max-message-size:";

/// The session description as it goes **on the wire**: the stack's own, plus
/// the `a=max-message-size` line if it carries none. Ported from
/// `crates/sounding-client/src/rtc.rs`, where it papers over webrtc-rs never
/// writing the attribute; a browser writes its own, which is why this is
/// idempotent — a description that already carries the attribute is returned
/// untouched, because two attributes would be a worse answer than none.
pub fn advertising_max_message_size(sdp: &str) -> String {
    if sdp.contains(MAX_MESSAGE_SIZE_ATTRIBUTE) {
        return sdp.to_string();
    }
    format!("{sdp}{MAX_MESSAGE_SIZE_ATTRIBUTE}{ADVERTISED_MAX_MESSAGE_BYTES}\r\n")
}

/// What the peer's session description says it will accept in one message —
/// the number the commit-time usability gate judges. Ported from
/// `crates/sounding-client/src/rtc.rs`; the effective *send* limit is this
/// capped by our own [`ADVERTISED_MAX_MESSAGE_BYTES`], which is exactly how
/// the SCTP association computes it.
pub fn advertised_max_message_bytes(sdp: &str) -> usize {
    sdp.lines()
        .filter_map(|line| line.trim().strip_prefix(MAX_MESSAGE_SIZE_ATTRIBUTE))
        .find_map(|value| value.trim().parse::<usize>().ok())
        .unwrap_or(UNANNOUNCED_MAX_MESSAGE_BYTES)
}

/// Which way an agreed channel actually flows, classified from the selected
/// ICE candidate pair's two candidate types — the classification half of
/// `crates/sounding-client/src/rtc.rs`'s `path_of_selected_pair`, without
/// its webrtc-rs `Display` parsing: a browser hands the types over directly,
/// as each stats candidate's `candidateType` (the wasm `selected_path`
/// walks the stats).
///
/// `None` when a type is not one this can read: the report is volunteered,
/// so saying nothing beats volunteering a guess.
pub fn path_of_candidate_types(local: &str, remote: &str) -> Option<TransportPath> {
    let known = |k: &str| matches!(k, "relay" | "host" | "srflx" | "prflx");
    if !known(local) || !known(remote) {
        return None;
    }
    // Either end on a TURN relay means the bytes go through TURN.
    if local == "relay" || remote == "relay" {
        return Some(TransportPath::Turn);
    }
    Some(TransportPath::Direct)
}

/// How long a `write` may sit unaccepted before this transport declares the
/// channel dead, in the [`Clock`]'s milliseconds. Ported from
/// `crates/sounding-client/src/rtc.rs`'s `WRITE_STALL_BOUND`, and kept at
/// its ten seconds: a healthy stack takes a whole frame in milliseconds on
/// any path this client runs, so this is not a deadline a slow network can
/// miss — a write that stalls past it is treated as channel death, which
/// unwinds exactly like a disconnect and retries.
const WRITE_STALL_BOUND_MS: f64 = 10_000.0;

/// The engine [`Transport`] over one open data channel.
///
/// Seq dedup is insurance rather than necessity: an ordered and reliable
/// channel neither reorders nor duplicates. Keeping it costs nothing and
/// means one set of expectations covers both transports — a gap is a
/// correctness failure on either pipe, because polytune matches frames
/// positionally.
pub struct RtcTransport<M: Messages, C: Clock> {
    channel: M,
    clock: C,
    party: Party,
    /// Next sequence number this direction will assign.
    send_seq: Cell<u64>,
    /// Sequence number required on the next incoming frame.
    recv_seq: Cell<u64>,
    /// The read buffer this side owns, big enough for a whole frame and its
    /// envelope header.
    buffer: tokio::sync::Mutex<Vec<u8>>,
    /// The largest message this channel will carry: what the peer
    /// advertised, capped by what this side will send.
    send_limit: usize,
}

impl<M: Messages, C: Clock> RtcTransport<M, C> {
    /// A transport over `channel`, for a peer that advertised
    /// `peer_max_message_bytes`, with `clock` timing the write-stall bound.
    pub fn new(
        channel: M,
        clock: C,
        party: Party,
        peer_max_message_bytes: usize,
    ) -> RtcTransport<M, C> {
        RtcTransport {
            channel,
            clock,
            party,
            send_seq: Cell::new(0),
            recv_seq: Cell::new(0),
            buffer: tokio::sync::Mutex::new(vec![0u8; MAX_FRAME_BYTES + ENVELOPE_HEADER_BYTES]),
            send_limit: peer_max_message_bytes.min(ADVERTISED_MAX_MESSAGE_BYTES),
        }
    }
}

impl<M: Messages, C: Clock> Transport for RtcTransport<M, C> {
    type Error = DriverError;

    async fn send(&self, _to: Party, frame: Vec<u8>) -> Result<(), DriverError> {
        let seq = self.send_seq.get();
        let envelope = Envelope {
            seq,
            from: self.party,
            payload: Opaque(frame),
        }
        .encode();
        if envelope.len() > self.send_limit {
            // Refused here rather than inside the browser's own `send`,
            // which reports it as a channel failure from within the engine's
            // call stack. This is the case the commit-time usability gate
            // exists to make impossible; if it happens anyway, say what
            // happened.
            return Err(DriverError(format!(
                "frame {seq} is {} B, over this channel's {} B message limit",
                envelope.len(),
                self.send_limit,
            )));
        }
        self.send_seq.set(seq + 1);
        // The race the module doc names: `select` polls the write first, so
        // a channel that takes the frame at once never consults the clock.
        let write = std::pin::pin!(self.channel.write(envelope));
        let stall = std::pin::pin!(self.clock.sleep_ms(WRITE_STALL_BOUND_MS));
        match select(write, stall).await {
            Either::Left((written, _)) => written,
            Either::Right(((), _)) => Err(DriverError(format!(
                "the data channel did not accept frame {seq} within {}s",
                (WRITE_STALL_BOUND_MS / 1000.0) as u64,
            ))),
        }
    }

    async fn recv(&self, from: Party) -> Result<Vec<u8>, DriverError> {
        let mut buffer = self.buffer.lock().await;
        loop {
            let read = self.channel.read(&mut buffer).await?;
            if read == 0 {
                return Err(DriverError("the data channel closed".into()));
            }
            let envelope = Envelope::decode(&buffer[..read])
                .map_err(|e| DriverError::of("undecodable envelope", e))?;
            if envelope.from != from {
                return Err(DriverError(format!(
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
                return Err(DriverError(format!(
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
    use super::*;
    use crate::fakes::{FakeChannel, FakeClock};

    /// A stock attribute-less answer, as webrtc-rs produces one: everything
    /// but the line the wire copy adds.
    const BARE_SDP: &str = "v=0\r\no=- 1 2 IN IP4 127.0.0.1\r\ns=-\r\nt=0 0\r\n\
         m=application 9 UDP/DTLS/SCTP webrtc-datachannel\r\na=sctp-port:5000\r\n";

    fn envelope(seq: u64, from: Party, payload: &[u8]) -> Vec<u8> {
        Envelope {
            seq,
            from,
            payload: Opaque(payload.to_vec()),
        }
        .encode()
    }

    fn transport_over(
        channel: FakeChannel,
        peer_max: usize,
    ) -> RtcTransport<FakeChannel, FakeClock> {
        RtcTransport::new(channel, FakeClock::new(), Party::Initiator, peer_max)
    }

    #[test]
    fn the_description_on_the_wire_carries_the_size_a_bare_stack_never_writes() {
        let wire = advertising_max_message_size(BARE_SDP);
        assert!(
            wire.starts_with(BARE_SDP),
            "the description itself is untouched; the attribute is appended"
        );
        assert!(wire.ends_with("a=max-message-size:262144\r\n"), "{wire}");
        // And what the peer would read back off it is what this side meant.
        assert_eq!(advertised_max_message_bytes(&wire), MAX_FRAME_BYTES);
    }

    #[test]
    fn a_description_that_already_says_it_is_left_alone() {
        // A browser's description already carries the attribute, so on this
        // driver the idempotent arm is the one that runs.
        let already = format!("{BARE_SDP}a=max-message-size:262144\r\n");
        assert_eq!(advertising_max_message_size(&already), already);
    }

    #[test]
    fn a_peer_that_advertised_nothing_is_read_as_the_rfc_default() {
        // RFC 8841 §6.1 — and the whole reason the usability gate exists:
        // 64 KiB is under it, so an unannounced peer is committed to the
        // relay instead of discovered mid-run.
        assert_eq!(
            advertised_max_message_bytes(BARE_SDP),
            UNANNOUNCED_MAX_MESSAGE_BYTES
        );
    }

    #[test]
    fn what_a_browser_advertises_is_read_off_its_description() {
        let browser = format!("{BARE_SDP}a=max-message-size:262144\r\na=setup:actpass\r\n");
        assert_eq!(advertised_max_message_bytes(&browser), 262_144);
        // A peer offering less than a whole frame is still read honestly;
        // the gate is what refuses it.
        let small = format!("{BARE_SDP}a=max-message-size:65536\r\n");
        assert_eq!(advertised_max_message_bytes(&small), 65_536);
    }

    #[test]
    fn the_selected_pair_says_direct_or_turn() {
        // The same verdicts the native parser's tests pin, over the types a
        // browser's stats report hands over directly.
        assert_eq!(
            path_of_candidate_types("host", "prflx"),
            Some(TransportPath::Direct)
        );
        assert_eq!(
            path_of_candidate_types("srflx", "srflx"),
            Some(TransportPath::Direct)
        );
        // Either end on a TURN relay means the bytes go through TURN.
        assert_eq!(
            path_of_candidate_types("relay", "host"),
            Some(TransportPath::Turn)
        );
        assert_eq!(
            path_of_candidate_types("host", "relay"),
            Some(TransportPath::Turn)
        );
        // Unreadable: the report is volunteered, so nothing is volunteered.
        assert_eq!(path_of_candidate_types("unspecified", "host"), None);
        assert_eq!(path_of_candidate_types("host", "who knows"), None);
    }

    #[tokio::test]
    async fn frames_ride_the_same_envelope_the_relay_channel_carries() {
        let transport = transport_over(FakeChannel::default(), MAX_FRAME_BYTES);
        transport
            .send(Party::Respondent, b"first".to_vec())
            .await
            .expect("the channel took it");
        transport
            .send(Party::Respondent, b"second".to_vec())
            .await
            .expect("the channel took it");
        assert_eq!(
            transport.channel.written(),
            vec![
                envelope(0, Party::Initiator, b"first"),
                envelope(1, Party::Initiator, b"second"),
            ],
            "the seq numbering is the relay path's, per direction, from zero"
        );
    }

    #[tokio::test]
    async fn a_write_that_stalls_forever_is_a_dead_channel_not_a_hung_party() {
        // The fake clock resolves its sleep at once, so the stall bound
        // fires the moment the scripted write refuses to complete — the
        // deterministic model of ten silent seconds.
        let channel = FakeChannel::default();
        channel.stall_writes();
        let transport = transport_over(channel, MAX_FRAME_BYTES);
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
        let channel = FakeChannel::default();
        channel.feed(envelope(0, Party::Respondent, b"one"));
        channel.feed(envelope(2, Party::Respondent, b"three"));
        let transport = transport_over(channel, MAX_FRAME_BYTES);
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
        let channel = FakeChannel::default();
        channel.feed(envelope(0, Party::Respondent, b"one"));
        channel.feed(envelope(0, Party::Respondent, b"one again"));
        channel.feed(envelope(1, Party::Respondent, b"two"));
        let transport = transport_over(channel, MAX_FRAME_BYTES);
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
        let channel = FakeChannel::default();
        channel.feed(envelope(0, Party::Initiator, b"mine?"));
        let transport = transport_over(channel, MAX_FRAME_BYTES);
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
        // An unfed fake reads as `Ok(0)`, the channel-is-gone answer.
        let transport = transport_over(FakeChannel::default(), MAX_FRAME_BYTES);
        let dead = transport
            .recv(Party::Respondent)
            .await
            .expect_err("nothing more arrives on a dead channel");
        assert!(dead.to_string().contains("closed"), "{dead}");
    }

    #[tokio::test]
    async fn an_undecodable_envelope_is_a_failure() {
        // Nothing but the peer's own transport writes here, so this is not
        // a frame to skip past — the pipe is not what this side thinks it
        // is. The native twin (`sounding-client`'s `rtc.rs`) unwinds
        // identically.
        let channel = FakeChannel::default();
        channel.feed(vec![1, 2, 3]);
        let transport = transport_over(channel, MAX_FRAME_BYTES);
        let garbled = transport
            .recv(Party::Respondent)
            .await
            .expect_err("three bytes are not an envelope");
        assert!(garbled.to_string().contains("undecodable"), "{garbled}");
    }

    #[tokio::test]
    async fn a_frame_over_the_channels_limit_is_refused_before_it_is_sent() {
        // The case the commit-time usability gate exists to prevent; if it
        // happens anyway the transport says so rather than letting the
        // stack report it from inside the engine's call stack.
        let transport = transport_over(FakeChannel::default(), 65_536);
        let refused = transport
            .send(Party::Respondent, vec![0u8; 65_536])
            .await
            .expect_err("that frame does not fit");
        assert!(
            refused.to_string().contains("65536 B message limit"),
            "{refused}"
        );
        assert!(
            transport.channel.written().is_empty(),
            "nothing went on the wire"
        );

        // A refused frame did not consume a seq: the next frame that fits
        // is frame 0, keeping the peer's positional expectations intact.
        transport
            .send(Party::Respondent, b"fits".to_vec())
            .await
            .expect("a frame under the limit still sends");
        assert_eq!(
            transport.channel.written(),
            vec![envelope(0, Party::Initiator, b"fits")]
        );

        // And the ceiling is this side's own when the peer offered more
        // than it: a frame of a whole MAX_FRAME_BYTES plus its header is
        // over what this client will send.
        let generous = transport_over(FakeChannel::default(), usize::MAX);
        generous
            .send(Party::Respondent, vec![0u8; MAX_FRAME_BYTES])
            .await
            .expect_err("nothing sends more than it advertises");
    }
}
