//! The peer half of a WebRTC data channel, shared by the native client
//! (`crates/sounding-client/src/rtc.rs`) and the browser driver
//! (`web-rs/driver`): the one channel's label, the usability gate, what a
//! peer connection hands its signaler, and which way an open channel flows.
//!
//! No I/O, no clock and no wire of its own: how the payloads travel between
//! the two parties is the signaler's business, and this crate names none.
//! It compiles for wasm32 as it is, which is what lets the browser driver
//! and the native client meet on one vocabulary.

use serde::{Deserialize, Serialize};

/// The one data channel a Sounding uses: ordered and reliable, like the relay
/// channel it replaces. The label is the browser's, so the two clients meet on
/// the same channel.
pub const DATA_CHANNEL_LABEL: &str = "sounding";

/// Whether a data channel that will carry at most `max_message_bytes` in one
/// message can carry this protocol at all, judged before any frame is sent
/// rather than discovered mid-run.
///
/// The bar, `frame_cap`, is the published cap the relay channel already
/// enforces (`sounding_protocol::MAX_FRAME_BYTES`,
/// `contract/protocol-constants.json`): a data channel is interchangeable
/// with the relay only if it takes the frames the relay would have taken.
/// It is also exactly what every mainstream browser negotiates and what this
/// client advertises for itself, so the gate refuses no real channel — it
/// refuses the 64 KiB default a peer that never advertised a size is assumed
/// to have (RFC 8841 §6.1), which is the case that would otherwise die
/// mid-run on the first large frame.
///
/// The envelope header rides *inside* this budget, as it does on the relay
/// channel: the largest frame the engine has ever produced is 142 892 B
/// (`docs/protocol.md` §4), so the header's nine bytes are nowhere near
/// the edge, and requiring the cap plus the header would refuse every
/// browser on earth.
pub fn channel_is_usable(max_message_bytes: usize, frame_cap: usize) -> bool {
    max_message_bytes >= frame_cap
}

/// What one party's peer connection hands the other through a signaler:
/// the session descriptions and the trickled candidates, and nothing else.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SignalPayload {
    /// A session description offer. The Initiator (party 0) is always the
    /// offerer, so the two sides can never glare at each other in symmetric
    /// roles.
    Offer { sdp: String },
    /// The Respondent's session description answer.
    Answer { sdp: String },
    /// One trickled ICE candidate, in the shape the browser API produces:
    /// the candidate line plus the m-line it belongs to. `sdp_mid` and
    /// `sdp_m_line_index` are nullable because the platform's dictionary
    /// makes them so; with one data channel there is only one m-line.
    Candidate {
        candidate: String,
        sdp_mid: Option<String>,
        sdp_m_line_index: Option<u16>,
    },
    /// Candidate gathering finished (the browser's null-candidate event),
    /// said explicitly so the peer need not infer it from a timeout.
    EndOfCandidates,
}

/// How an open WebRTC channel actually flows, read off this party's own
/// selected ICE candidate pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransportPath {
    /// The selected candidate pair reaches the peer without a TURN relay
    /// (host, server-reflexive or peer-reflexive candidates on both ends).
    Direct,
    /// The selected candidate pair runs through a TURN relay on either end.
    Turn,
}

#[cfg(test)]
mod tests {
    use super::*;
    use sounding_protocol::{ENVELOPE_HEADER_BYTES, MAX_FRAME_BYTES};

    #[test]
    fn a_channel_is_usable_when_it_takes_the_frames_the_relay_would_have() {
        assert!(channel_is_usable(MAX_FRAME_BYTES, MAX_FRAME_BYTES));
        assert!(channel_is_usable(MAX_FRAME_BYTES + 1, MAX_FRAME_BYTES));
        // The 64 KiB an unannounced peer is assumed to offer (RFC 8841 §6.1)
        // — the case the gate exists for.
        assert!(!channel_is_usable(65_536, MAX_FRAME_BYTES));
        assert!(!channel_is_usable(MAX_FRAME_BYTES - 1, MAX_FRAME_BYTES));
        // The largest frame the engine has ever produced, header included,
        // fits inside the bar with room to spare — which is why the header is
        // not added to it.
        const { assert!(142_892 + ENVELOPE_HEADER_BYTES < MAX_FRAME_BYTES) };
    }

    #[test]
    fn signal_payload_json_shapes_are_frozen() {
        let offer = SignalPayload::Offer { sdp: "v=0".into() };
        assert_eq!(
            serde_json::to_string(&offer).unwrap(),
            r#"{"type":"offer","sdp":"v=0"}"#
        );
        let answer = SignalPayload::Answer { sdp: "v=0".into() };
        assert_eq!(
            serde_json::to_string(&answer).unwrap(),
            r#"{"type":"answer","sdp":"v=0"}"#
        );
        let candidate = SignalPayload::Candidate {
            candidate: "candidate:0 1 UDP 2122252543 192.0.2.1 54400 typ host".into(),
            sdp_mid: Some("0".into()),
            sdp_m_line_index: Some(0),
        };
        assert_eq!(
            serde_json::to_string(&candidate).unwrap(),
            r#"{"type":"candidate","candidate":"candidate:0 1 UDP 2122252543 192.0.2.1 54400 typ host","sdp_mid":"0","sdp_m_line_index":0}"#
        );
        // The nullable halves are *present* as null, not absent: one shape on
        // the wire, so a reader never branches on key existence.
        let bare = SignalPayload::Candidate {
            candidate: "candidate:1 1 TCP 1 198.51.100.2 9 typ host tcptype active".into(),
            sdp_mid: None,
            sdp_m_line_index: None,
        };
        assert_eq!(
            serde_json::to_string(&bare).unwrap(),
            r#"{"type":"candidate","candidate":"candidate:1 1 TCP 1 198.51.100.2 9 typ host tcptype active","sdp_mid":null,"sdp_m_line_index":null}"#
        );
        assert_eq!(
            serde_json::to_string(&SignalPayload::EndOfCandidates).unwrap(),
            r#"{"type":"end_of_candidates"}"#
        );
        for payload in [
            offer,
            answer,
            candidate,
            bare,
            SignalPayload::EndOfCandidates,
        ] {
            let round: SignalPayload =
                serde_json::from_str(&serde_json::to_string(&payload).unwrap()).unwrap();
            assert_eq!(round, payload);
        }
    }

    #[test]
    fn transport_path_spellings_are_frozen() {
        for (path, spelled) in [
            (TransportPath::Direct, r#""direct""#),
            (TransportPath::Turn, r#""turn""#),
        ] {
            assert_eq!(serde_json::to_string(&path).unwrap(), spelled);
            assert_eq!(
                serde_json::from_str::<TransportPath>(spelled).unwrap(),
                path
            );
        }
    }
}
