//! The relay socket's control tap: the one trace producer that belongs
//! to the relay, beside the trace bus it feeds (`sounding-web-run`'s
//! `trace`, which holds the bus, the pipe decorator and the engine
//! observer, and states the rules every producer keeps).

use std::rc::Rc;

use sounding_web_driver::socket::{SocketEvent, WsSocket};
use sounding_web_run::trace::{TraceBus, TraceDir, TraceSignal};

/// The wire JSON's `type` tag, and nothing else of the frame. A text
/// frame that does not parse to a tagged object taps nothing — the tap
/// is observational and never invents a discriminant.
fn control_kind(text: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    Some(value.get("type")?.as_str()?.to_string())
}

/// The control tap: decorates
/// the relay socket, describing each JSON control frame by its `type`
/// tag — after a send is committed, as each event is read — and never
/// firing on binary frames, whose story is [`TracedPipe`](sounding_web_run::trace::TracedPipe)'s.
pub struct TracedSocket<S: WsSocket> {
    inner: S,
    bus: Rc<TraceBus>,
}

impl<S: WsSocket> TracedSocket<S> {
    pub fn new(inner: S, bus: Rc<TraceBus>) -> TracedSocket<S> {
        TracedSocket { inner, bus }
    }
}

impl<S: WsSocket> WsSocket for TracedSocket<S> {
    fn send_text(&self, text: &str) -> Result<(), sounding_web_driver::DriverError> {
        self.inner.send_text(text)?;
        if let Some(kind) = control_kind(text) {
            self.bus.push(TraceSignal::Control {
                dir: TraceDir::Send,
                kind: &kind,
            });
        }
        Ok(())
    }

    fn send_bytes(&self, bytes: &[u8]) -> Result<(), sounding_web_driver::DriverError> {
        self.inner.send_bytes(bytes)
    }

    fn close(&self) {
        self.inner.close();
    }

    async fn next_event(&self) -> SocketEvent {
        let event = self.inner.next_event().await;
        if let SocketEvent::Text(text) = &event
            && let Some(kind) = control_kind(text)
        {
            self.bus.push(TraceSignal::Control {
                dir: TraceDir::Recv,
                kind: &kind,
            });
        }
        event
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use futures_util::FutureExt;
    use futures_util::future::join;
    use sounding_protocol::Party;
    use sounding_web_driver::fakes::FakeSocket;
    use sounding_web_run::test_pair::pair;
    use sounding_web_run::trace::{BusObserver, TRACE_PREFIX_LIMIT, TraceRecord, TracedPipe};

    use super::*;

    fn quiet_bus() -> Rc<TraceBus> {
        Rc::new(TraceBus::new(|| 0.0))
    }

    // ---- the control tap ----------------------------------------------

    /// Send and receive taps carry the `type` tag and nothing else;
    /// binary frames and untagged text tap nothing; delegation is exact.
    #[tokio::test]
    async fn the_socket_tap_reads_type_tags_only() {
        let bus = quiet_bus();
        let inner = Rc::new(FakeSocket::new());
        let socket = TracedSocket::new(Rc::clone(&inner), Rc::clone(&bus));

        socket
            .send_text(r#"{"type":"hello","token":"secret-t"}"#)
            .unwrap();
        socket.send_bytes(&[1, 2, 3]).unwrap();
        inner.script(SocketEvent::Text(
            r#"{"type":"welcome","attempt":1}"#.to_string(),
        ));
        inner.script(SocketEvent::Binary(vec![9, 9]));
        inner.script(SocketEvent::Text("not json".to_string()));
        assert!(matches!(socket.next_event().await, SocketEvent::Text(_)));
        assert!(matches!(socket.next_event().await, SocketEvent::Binary(_)));
        assert!(matches!(socket.next_event().await, SocketEvent::Text(_)));

        let records = bus.snapshot();
        assert_eq!(records.len(), 2, "two tagged control frames, nothing else");
        let TraceRecord::Control { dir, kind, .. } = &records[0] else {
            panic!("a control record");
        };
        assert_eq!((*dir, kind.as_str()), (TraceDir::Send, "hello"));
        let TraceRecord::Control { dir, kind, .. } = &records[1] else {
            panic!("a control record");
        };
        assert_eq!((*dir, kind.as_str()), (TraceDir::Recv, "welcome"));
        for record in &records {
            if let TraceRecord::Control { kind, .. } = record {
                assert!(
                    !kind.contains("secret"),
                    "discriminants only, never payload"
                );
            }
        }
        assert_eq!(
            inner.sent(),
            vec![r#"{"type":"hello","token":"secret-t"}"#.to_string()],
            "text delegated exactly once"
        );
    }

    /// A refused control send taps nothing — same rule as the pipe's.
    #[test]
    fn a_refused_control_send_taps_nothing() {
        let bus = quiet_bus();
        let inner = Rc::new(FakeSocket::new());
        inner.close();
        let socket = TracedSocket::new(Rc::clone(&inner), Rc::clone(&bus));
        socket
            .send_text(r#"{"type":"hello"}"#)
            .expect_err("the fake refuses");
        assert!(bus.snapshot().is_empty());
    }

    /// The whole traced attempt through `attempt.rs`'s traced spellings (the
    /// pass-through, grown beside the untraced ones the way core grew its own):
    /// confirm and run against a live counterparty with the pipe wrapped and
    /// the observer passed, then every layer's story checked — the engine's
    /// real polytune phases, the wire's sealed frames at `plain_len +
    /// SEAL_OVERHEAD_BYTES`, the pairing counts per direction.
    #[tokio::test]
    async fn the_traced_attempt_carries_all_three_layers() {
        use sounding_core::{SealedTransport, circuit_variant, run_handshake, run_sounding};
        use sounding_protocol::{Code, Role, SEAL_OVERHEAD_BYTES, ServerMsg, SoundingState};
        use sounding_web_driver::fakes::FakeClock;

        use crate::attempt::RelayLink;
        use crate::bookkeeping::Bookkeeping;
        use crate::channel::RelayChannel;
        use sounding_web_run::attempt::JoinedAttempt;
        use sounding_web_run::lockout::Lockout;
        use sounding_web_run::recorded::Recorded;

        let socket = Rc::new(FakeSocket::new());
        socket.script(SocketEvent::Open);
        let channel = RelayChannel::bind(Rc::clone(&socket), "token-i")
            .await
            .expect("binds");
        socket.script(SocketEvent::Text(
            serde_json::to_string(&ServerMsg::Welcome {
                party: Party::Initiator,
                state: SoundingState::Running,
                peer_present: true,
                role: Role::Ceiling,
                attempt: 1,
                expires_in_seconds: 300,
            })
            .unwrap(),
        ));
        channel.next_control().await.expect("the welcome");
        let books = Rc::new(RefCell::new(Bookkeeping::new()));
        books
            .borrow_mut()
            .on_welcome(SoundingState::Running, 1, true, 300);
        let channel = Rc::new(channel);

        let bus = quiet_bus();
        let observer = BusObserver(Rc::clone(&bus));
        let (ours, theirs) = pair();
        let code = Code::new("745 219").expect("parses");
        let lockout = Lockout::new();
        let clock = FakeClock::new();

        let peer = async {
            let peer_code = Code::new("745 219").expect("parses");
            let frames = Recorded::new(theirs, Party::Respondent);
            let keys = run_handshake(Party::Respondent, "snd_1", 1, &peer_code, &frames)
                .await
                .expect("the peer confirms");
            let sealed = SealedTransport::new(&frames, keys);
            run_sounding(
                Party::Respondent,
                circuit_variant(Party::Respondent, Role::Floor),
                40,
                &sealed,
            )
            .await
            .expect("the peer's 2PC completes")
        };

        let ours_run = async {
            let traced = TracedPipe::new(ours, Some(Rc::clone(&bus)));
            let joined = JoinedAttempt {
                link: RelayLink {
                    channel: Rc::clone(&channel),
                    books: Rc::clone(&books),
                    token: "token-i".into(),
                },
                sounding_id: "snd_1".into(),
                party: Party::Initiator,
                role: Role::Ceiling,
                attempt: 1,
            };
            let confirmed = joined
                .confirm_traced(&code, traced, &lockout, Some(&observer))
                .await
                .map_err(|e| format!("{e:?}"))
                .expect("confirm succeeds");
            socket.script(SocketEvent::Text(
                serde_json::to_string(&ServerMsg::State {
                    state: SoundingState::Completed,
                    attempt: 1,
                })
                .unwrap(),
            ));
            confirmed
                .run_traced(
                    60,
                    &clock,
                    Some(&observer),
                    &sounding_web_run::release::ReleaseGuard::new(),
                )
                .await
                .map_err(|e| format!("{e:?}"))
                .expect("run completes")
        };

        let (outcome, peer_bit) = join(ours_run, peer).await;
        assert_eq!(outcome.deal_possible, peer_bit, "the trace changed nothing");

        let records = bus.snapshot();
        let phases: Vec<String> = records
            .iter()
            .filter_map(|r| match r {
                TraceRecord::Engine { phase, .. } => Some(phase.clone()),
                _ => None,
            })
            .collect();
        assert!(
            phases.iter().any(|p| p == "handshake"),
            "the handshake frames are described: {phases:?}"
        );
        assert!(
            phases.iter().any(|p| p == "lambda"),
            "the engine's own labels arrive: {phases:?}"
        );
        for record in &records {
            if let TraceRecord::Engine { prefix, .. } | TraceRecord::Wire { prefix, .. } = record {
                assert!(prefix.len() <= TRACE_PREFIX_LIMIT);
            }
        }

        // The pairing rule's raw material, per direction: as many wire
        // frames as engine events, and each sealed frame is its engine
        // frame's plaintext plus the tag.
        for dir in [TraceDir::Send, TraceDir::Recv] {
            let wire: Vec<(u64, usize)> = records
                .iter()
                .filter_map(|r| match r {
                    TraceRecord::Wire {
                        dir: d, seq, bytes, ..
                    } if *d == dir => Some((*seq, *bytes)),
                    _ => None,
                })
                .collect();
            let engine: Vec<usize> = records
                .iter()
                .filter_map(|r| match r {
                    TraceRecord::Engine {
                        dir: d,
                        plain_len,
                        phase,
                        ..
                    } if *d == dir && phase != "handshake" => Some(*plain_len),
                    _ => None,
                })
                .collect();
            let sealed: Vec<(u64, usize)> = wire
                .iter()
                .copied()
                .filter(|(seq, _)| *seq >= sounding_protocol::FIRST_SEALED_SEQ)
                .collect();
            assert_eq!(
                sealed.len(),
                engine.len(),
                "{dir:?}: one sealed wire frame per engine frame"
            );
            for ((seq, bytes), plain_len) in sealed.iter().zip(&engine) {
                assert_eq!(
                    *bytes,
                    plain_len + SEAL_OVERHEAD_BYTES,
                    "{dir:?} seq {seq}: envelope = plaintext + tag"
                );
            }
        }
    }

    /// The tap never blocks a pull that should park: an empty socket's
    /// `next_event` stays pending through the decorator.
    #[test]
    fn the_tap_does_not_resolve_what_the_socket_did_not_say() {
        let bus = quiet_bus();
        let inner = Rc::new(FakeSocket::new());
        let socket = TracedSocket::new(Rc::clone(&inner), bus);
        assert!(
            socket.next_event().now_or_never().is_none(),
            "nothing scripted, nothing resolved"
        );
    }
}
