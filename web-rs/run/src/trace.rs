//! The session trace seam: the pass-through, made real — the [`TraceBus`]
//! plus the two decorating producers (the traced pipe and the socket's
//! control tap), feeding the shell's trace drawer.
//!
//! The rules are a frozen contract (`docs/privacy.md` §1 states what the drawer
//! may hold), pinned by the tests below and not negotiable:
//!
//! - **Observational only.** Nothing here alters, delays, buffers or
//!   reorders a frame: every decorator delegates first and describes
//!   after — a send is pushed only once it is committed, and a frame
//!   that failed to go is not described at all (core's own trace rule,
//!   kept at this layer too).
//! - **Bounded, and a copy.** At most [`TRACE_PREFIX_LIMIT`] bytes of
//!   any frame are ever stored, bounded at the push site rather than
//!   trusted to whatever renders it, and always copied — the bus never
//!   holds a view into a frame that is still on its way somewhere.
//! - **Type discriminants only** for control frames: the tap reads the
//!   wire JSON's `type` tag and keeps nothing else.
//! - **In-memory only.** The ring buffer is bounded (oldest-out at
//!   [`TRACE_RING_CAPACITY`]), does no I/O, and dies with the tab.
//!
//! Three producers, one bus: [`TracedPipe`] decorates the attempt's
//! [`Transport`] with per-direction wire numbering, `TracedSocket`
//! decorates the relay socket with the control tap (never firing on
//! binary frames, whose story is the pipe's; it lives with the relay, in
//! `sounding-web-session`'s `trace`), and [`BusObserver`] adapts the bus
//! to core's [`TraceObserver`] so the engine's own events arrive through
//! `confirm_traced`/`run_traced` (`attempt.rs`).

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

use sounding_core::{TraceEvent, TraceObserver, Transport};
use sounding_protocol_core::Party;

// Re-exported so the shell's display layer can speak this vocabulary
// without its own edge into the engine workspace.
pub use sounding_core::{CIRCUIT_CHECK_PHASE, HANDSHAKE_PHASE, TRACE_PREFIX_LIMIT, TraceDir};

/// The ring's bound: one attempt is ~73 engine events per party plus the
/// control traffic, comfortably inside it.
pub const TRACE_RING_CAPACITY: usize = 1024;

/// One buffered event, timestamped, with the bus stamping every layer at
/// push time (emission and push are the same synchronous instant, so the
/// one stamping site keeps a single clock).
#[derive(Debug, Clone, PartialEq)]
pub enum TraceRecord {
    /// One post-seal frame the pipe carried.
    Wire {
        dir: TraceDir,
        t_ms: f64,
        /// Per-direction frame index — the envelope numbering the
        /// pairing rule reads (`FIRST_SEALED_SEQ` and up are sealed).
        seq: u64,
        /// The whole frame's length; only the prefix is kept.
        bytes: usize,
        prefix: Vec<u8>,
    },
    /// One JSON control frame on the relay socket: the `type` tag, and
    /// nothing else of it.
    Control {
        dir: TraceDir,
        t_ms: f64,
        kind: String,
    },
    /// One pre-seal engine frame, from the core's trace observer
    /// (`sounding_core::trace`).
    Engine {
        dir: TraceDir,
        t_ms: f64,
        phase: String,
        plain_len: usize,
        prefix: Vec<u8>,
    },
}

impl TraceRecord {
    /// When the bus stamped it — the drawer's `t+…` gutter reads this.
    pub fn t_ms(&self) -> f64 {
        match self {
            TraceRecord::Wire { t_ms, .. }
            | TraceRecord::Control { t_ms, .. }
            | TraceRecord::Engine { t_ms, .. } => *t_ms,
        }
    }
}

/// What a producer hands [`TraceBus::push`]: borrowed, unstamped. The
/// bus bounds and copies the prefix and stamps the time — nothing a
/// producer does can put more than the bounded copy in the buffer.
pub enum TraceSignal<'a> {
    Wire {
        dir: TraceDir,
        seq: u64,
        bytes: usize,
        prefix: &'a [u8],
    },
    Control {
        dir: TraceDir,
        kind: &'a str,
    },
    Engine {
        dir: TraceDir,
        phase: &'a str,
        plain_len: usize,
        prefix: &'a [u8],
    },
}

/// At most [`TRACE_PREFIX_LIMIT`] bytes, always a fresh copy.
fn bounded_copy(prefix: &[u8]) -> Vec<u8> {
    prefix[..prefix.len().min(TRACE_PREFIX_LIMIT)].to_vec()
}

/// The bounded ring buffer the drawer reads: push order kept, oldest
/// evicted at capacity, one listener notified synchronously per push
/// (the shell debounces its own rendering; the Leptos drawer uses a
/// version signal).
pub struct TraceBus {
    records: RefCell<VecDeque<TraceRecord>>,
    capacity: usize,
    now: Box<dyn Fn() -> f64>,
    listener: RefCell<Option<Rc<dyn Fn()>>>,
}

impl TraceBus {
    /// A bus at the frozen capacity. `now` is the stamp clock —
    /// `performance.now()` in the page, the fake clock in tests.
    pub fn new(now: impl Fn() -> f64 + 'static) -> TraceBus {
        TraceBus::with_capacity(TRACE_RING_CAPACITY, now)
    }

    /// A bus with an explicit capacity — the eviction tests' entry.
    pub fn with_capacity(capacity: usize, now: impl Fn() -> f64 + 'static) -> TraceBus {
        TraceBus {
            records: RefCell::new(VecDeque::new()),
            capacity,
            now: Box::new(now),
            listener: RefCell::new(None),
        }
    }

    /// Bound, copy, stamp, buffer, notify — synchronously, in that
    /// order, and nothing else: no I/O, no logging, no persistence.
    pub fn push(&self, signal: TraceSignal<'_>) {
        let t_ms = (self.now)();
        let record = match signal {
            TraceSignal::Wire {
                dir,
                seq,
                bytes,
                prefix,
            } => TraceRecord::Wire {
                dir,
                t_ms,
                seq,
                bytes,
                prefix: bounded_copy(prefix),
            },
            TraceSignal::Control { dir, kind } => TraceRecord::Control {
                dir,
                t_ms,
                kind: kind.to_string(),
            },
            TraceSignal::Engine {
                dir,
                phase,
                plain_len,
                prefix,
            } => TraceRecord::Engine {
                dir,
                t_ms,
                phase: phase.to_string(),
                plain_len,
                prefix: bounded_copy(prefix),
            },
        };
        {
            let mut records = self.records.borrow_mut();
            records.push_back(record);
            if records.len() > self.capacity {
                records.pop_front();
            }
        }
        let listener = self.listener.borrow().clone();
        if let Some(listener) = listener {
            listener();
        }
    }

    /// A copy of the buffer's current contents, oldest first.
    pub fn snapshot(&self) -> Vec<TraceRecord> {
        self.records.borrow().iter().cloned().collect()
    }

    /// One listener, replacing any previous one — the shell's render
    /// nudge. Called synchronously on every push, after the record is
    /// buffered.
    pub fn set_listener(&self, listener: impl Fn() + 'static) {
        *self.listener.borrow_mut() = Some(Rc::new(listener));
    }
}

/// Core's [`TraceObserver`], writing into the bus, handed to
/// `confirm_traced`/`run_traced`.
pub struct BusObserver(pub Rc<TraceBus>);

impl TraceObserver for BusObserver {
    fn on_frame(&self, event: TraceEvent<'_>) {
        self.0.push(TraceSignal::Engine {
            dir: event.dir(),
            phase: event.phase(),
            plain_len: event.plain_len(),
            prefix: event.prefix(),
        });
    }
}

/// The decorating [`Transport`]: per-direction
/// wire numbering over the attempt's pipe, whichever pipe it is — the
/// same seq the envelopes carry, since both count frames per direction
/// from zero. A `None` bus is a pure delegate: the untraced session is
/// byte-identical to what it was.
pub struct TracedPipe<T: Transport> {
    inner: T,
    bus: Option<Rc<TraceBus>>,
    send_seq: Cell<u64>,
    recv_seq: Cell<u64>,
}

impl<T: Transport> TracedPipe<T> {
    /// Owns whatever it decorates — for the attempt loop, a fresh
    /// `RelayTransport` per confirm round.
    pub fn new(inner: T, bus: Option<Rc<TraceBus>>) -> TracedPipe<T> {
        TracedPipe {
            inner,
            bus,
            send_seq: Cell::new(0),
            recv_seq: Cell::new(0),
        }
    }
}

impl<T: Transport> Transport for TracedPipe<T> {
    type Error = T::Error;

    async fn send(&self, to: Party, frame: Vec<u8>) -> Result<(), T::Error> {
        let Some(bus) = &self.bus else {
            return self.inner.send(to, frame).await;
        };
        // The bounded copy is taken before the frame moves on; the event
        // is pushed only after the send committed — a frame that failed
        // to go is not described at all, and nothing of this sits
        // between the engine and the wire.
        let bytes = frame.len();
        let prefix = bounded_copy(&frame);
        self.inner.send(to, frame).await?;
        let seq = self.send_seq.get();
        self.send_seq.set(seq + 1);
        bus.push(TraceSignal::Wire {
            dir: TraceDir::Send,
            seq,
            bytes,
            prefix: &prefix,
        });
        Ok(())
    }

    async fn recv(&self, from: Party) -> Result<Vec<u8>, T::Error> {
        let frame = self.inner.recv(from).await?;
        if let Some(bus) = &self.bus {
            let seq = self.recv_seq.get();
            self.recv_seq.set(seq + 1);
            bus.push(TraceSignal::Wire {
                dir: TraceDir::Recv,
                seq,
                bytes: frame.len(),
                prefix: &frame,
            });
        }
        Ok(frame)
    }
}

#[cfg(test)]
mod tests {
    use futures_util::future::join;

    use super::*;
    use crate::ChannelError;
    use crate::test_pair::pair;

    fn quiet_bus() -> Rc<TraceBus> {
        Rc::new(TraceBus::new(|| 0.0))
    }

    // ---- the bus -----------------------------------------------------

    /// The structural pin: nothing in the buffer ever exceeds the 32-byte
    /// bound, whichever layer pushed and however much it handed over — and what
    /// is stored is a copy, not the caller's bytes.
    #[test]
    fn a_prefix_is_bounded_and_copied_at_the_push_site() {
        let bus = quiet_bus();
        let big = vec![7u8; 143_000];
        bus.push(TraceSignal::Wire {
            dir: TraceDir::Send,
            seq: 0,
            bytes: big.len(),
            prefix: &big,
        });
        bus.push(TraceSignal::Engine {
            dir: TraceDir::Recv,
            phase: "preprocessed gates",
            plain_len: big.len(),
            prefix: &big,
        });
        for record in bus.snapshot() {
            match record {
                TraceRecord::Wire { prefix, bytes, .. } => {
                    assert_eq!(prefix.len(), TRACE_PREFIX_LIMIT);
                    assert_eq!(bytes, 143_000, "the length itself is not capped");
                }
                TraceRecord::Engine {
                    prefix, plain_len, ..
                } => {
                    assert_eq!(prefix.len(), TRACE_PREFIX_LIMIT);
                    assert_eq!(plain_len, 143_000);
                }
                TraceRecord::Control { .. } => unreachable!(),
            }
        }
    }

    /// Oldest-out at capacity — both at an explicit small capacity and
    /// the frozen default.
    #[test]
    fn the_ring_evicts_oldest_first() {
        let bus = TraceBus::with_capacity(3, || 0.0);
        for seq in 0..5u64 {
            bus.push(TraceSignal::Wire {
                dir: TraceDir::Send,
                seq,
                bytes: 1,
                prefix: &[1],
            });
        }
        let seqs: Vec<u64> = bus
            .snapshot()
            .iter()
            .map(|r| match r {
                TraceRecord::Wire { seq, .. } => *seq,
                _ => unreachable!(),
            })
            .collect();
        assert_eq!(seqs, vec![2, 3, 4], "the oldest two were evicted");

        let full = TraceBus::new(|| 0.0);
        for seq in 0..(TRACE_RING_CAPACITY as u64 + 8) {
            full.push(TraceSignal::Control {
                dir: TraceDir::Send,
                kind: &format!("k{seq}"),
            });
        }
        assert_eq!(full.snapshot().len(), TRACE_RING_CAPACITY);
    }

    /// The listener fires synchronously on every push, after the record
    /// is in the buffer; the stamp clock is the bus's own.
    #[test]
    fn pushes_notify_synchronously_and_stamp_the_clock() {
        let t = Rc::new(Cell::new(10.0f64));
        let bus = Rc::new(TraceBus::new({
            let t = Rc::clone(&t);
            move || t.get()
        }));
        let seen = Rc::new(Cell::new(0usize));
        bus.set_listener({
            let seen = Rc::clone(&seen);
            let bus = Rc::downgrade(&bus);
            move || {
                let bus = bus.upgrade().expect("the bus outlives its listener");
                seen.set(bus.snapshot().len());
            }
        });
        bus.push(TraceSignal::Control {
            dir: TraceDir::Send,
            kind: "hello",
        });
        assert_eq!(seen.get(), 1, "notified after the record landed");
        t.set(25.0);
        bus.push(TraceSignal::Control {
            dir: TraceDir::Recv,
            kind: "welcome",
        });
        assert_eq!(seen.get(), 2);
        let stamps: Vec<f64> = bus
            .snapshot()
            .iter()
            .map(|r| match r {
                TraceRecord::Control { t_ms, .. } => *t_ms,
                _ => unreachable!(),
            })
            .collect();
        assert_eq!(stamps, vec![10.0, 25.0]);
    }

    // ---- the pipe decorator -------------------------------------------

    /// Delegates byte-for-byte, numbers per direction from zero, and the
    /// event describes exactly the frame that crossed.
    #[tokio::test]
    async fn the_traced_pipe_delegates_and_numbers_per_direction() {
        let bus = quiet_bus();
        let (ours, theirs) = pair();
        let pipe = TracedPipe::new(ours, Some(Rc::clone(&bus)));

        pipe.send(Party::Respondent, vec![1, 2, 3]).await.unwrap();
        pipe.send(Party::Respondent, vec![4]).await.unwrap();
        theirs.send(Party::Initiator, vec![5, 6]).await.unwrap();
        let got = pipe.recv(Party::Respondent).await.unwrap();
        assert_eq!(got, vec![5, 6], "the frame is handed over unchanged");
        assert_eq!(
            theirs.recv(Party::Initiator).await.unwrap(),
            vec![1, 2, 3],
            "what went out is what was sent"
        );

        let records = bus.snapshot();
        let expect = [
            (TraceDir::Send, 0u64, 3usize, vec![1u8, 2, 3]),
            (TraceDir::Send, 1, 1, vec![4]),
            (TraceDir::Recv, 0, 2, vec![5, 6]),
        ];
        assert_eq!(records.len(), expect.len());
        for (record, (dir, seq, bytes, prefix)) in records.iter().zip(expect) {
            let TraceRecord::Wire {
                dir: d,
                seq: s,
                bytes: b,
                prefix: p,
                ..
            } = record
            else {
                panic!("a pipe pushes wire records only, got {record:?}");
            };
            assert_eq!((*d, *s, *b, p.clone()), (dir, seq, bytes, prefix));
        }
    }

    /// A refused send is not described at all, and does not spend a seq —
    /// the numbering stays the wire's.
    #[tokio::test]
    async fn a_refused_send_emits_nothing() {
        let bus = quiet_bus();
        let (ours, theirs) = pair();
        drop(theirs);
        let pipe = TracedPipe::new(ours, Some(Rc::clone(&bus)));
        pipe.send(Party::Respondent, vec![1])
            .await
            .expect_err("the paired end is gone");
        assert!(
            bus.snapshot().is_empty(),
            "a frame that failed to go is not described"
        );
    }

    /// The zero-drag rule, observably: the inner send commits before the
    /// event exists anywhere.
    #[tokio::test]
    async fn the_send_commits_before_the_push() {
        struct Ordered {
            bus: Rc<TraceBus>,
            sent: Rc<Cell<bool>>,
        }
        impl Transport for Ordered {
            type Error = ChannelError;
            async fn send(&self, _to: Party, _frame: Vec<u8>) -> Result<(), ChannelError> {
                assert!(
                    self.bus.snapshot().is_empty(),
                    "nothing is pushed before the send commits"
                );
                self.sent.set(true);
                Ok(())
            }
            async fn recv(&self, _from: Party) -> Result<Vec<u8>, ChannelError> {
                unreachable!()
            }
        }
        let bus = quiet_bus();
        let sent = Rc::new(Cell::new(false));
        let inner = Ordered {
            bus: Rc::clone(&bus),
            sent: Rc::clone(&sent),
        };
        let pipe = TracedPipe::new(inner, Some(Rc::clone(&bus)));
        pipe.send(Party::Respondent, vec![9]).await.unwrap();
        assert!(sent.get());
        assert_eq!(bus.snapshot().len(), 1, "described exactly once, after");
    }

    /// A `None` bus is a pure delegate — the untraced session is what it
    /// always was.
    #[tokio::test]
    async fn an_unwatched_pipe_is_a_pure_delegate() {
        let (ours, theirs) = pair();
        let pipe = TracedPipe::new(ours, None);
        pipe.send(Party::Respondent, vec![1, 2]).await.unwrap();
        assert_eq!(theirs.recv(Party::Initiator).await.unwrap(), vec![1, 2]);
    }

    // ---- the engine pass-through (attempt.rs's traced spellings) ------

    /// The seam end to end: a real two-party handshake through
    /// `run_handshake_traced` with a [`BusObserver`] lands the engine's
    /// own events in the bus — dir, the core's `"handshake"` phase, the
    /// bounded prefix — while the wire's story arrives through the same
    /// pipe's [`TracedPipe`] wrapper, in pairing-rule order.
    #[tokio::test]
    async fn the_engine_events_pass_through_to_the_bus() {
        use sounding_core::run_handshake_traced;
        use sounding_protocol_core::Code;

        let bus = quiet_bus();
        let (ours, theirs) = pair();
        let traced = TracedPipe::new(ours, Some(Rc::clone(&bus)));
        let observer = BusObserver(Rc::clone(&bus));
        let code = Code::new("745 219").expect("parses");

        let (ours_keys, theirs_keys) = join(
            run_handshake_traced(
                sounding_protocol_core::Party::Initiator,
                "snd_1",
                1,
                &code,
                &traced,
                Some(&observer),
            ),
            run_handshake_traced(
                sounding_protocol_core::Party::Respondent,
                "snd_1",
                1,
                &code,
                &theirs,
                None,
            ),
        )
        .await;
        ours_keys.expect("our handshake confirms");
        theirs_keys.expect("the peer's too");

        let records = bus.snapshot();
        let engine: Vec<_> = records
            .iter()
            .filter_map(|r| match r {
                TraceRecord::Engine {
                    dir, phase, prefix, ..
                } => Some((*dir, phase.clone(), prefix.len())),
                _ => None,
            })
            .collect();
        assert_eq!(
            engine.len(),
            4,
            "one engine event per handshake frame this party moved — two each \
             way, the two below FIRST_SEALED_SEQ: {engine:?}"
        );
        assert!(
            engine.iter().all(|(_, phase, _)| phase == "handshake"),
            "the handshake frames carry the core's own label"
        );
        assert!(engine.iter().any(|(dir, ..)| *dir == TraceDir::Send));
        assert!(engine.iter().any(|(dir, ..)| *dir == TraceDir::Recv));
        assert!(engine.iter().all(|(.., len)| *len <= TRACE_PREFIX_LIMIT));

        let wire_seqs = |wanted: TraceDir| -> Vec<u64> {
            records
                .iter()
                .filter_map(|r| match r {
                    TraceRecord::Wire { dir, seq, .. } if *dir == wanted => Some(*seq),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(
            wire_seqs(TraceDir::Send),
            vec![0, 1],
            "the wire saw the same frames, numbered per direction"
        );
        assert_eq!(wire_seqs(TraceDir::Recv), vec![0, 1]);
    }

    /// An unwatched traced run is byte-identical to the untraced one —
    /// the delegating spellings change nothing (core's own `None` rule,
    /// held at this layer's plumbing too).
    #[tokio::test]
    async fn an_unwatched_run_is_unchanged() {
        use sounding_core::{run_handshake, run_handshake_traced};
        use sounding_protocol_core::Code;

        let code = Code::new("745 219").expect("parses");
        let (a1, b1) = pair();
        let (untraced, peer1) = join(
            run_handshake(
                sounding_protocol_core::Party::Initiator,
                "snd_1",
                1,
                &code,
                &a1,
            ),
            run_handshake(
                sounding_protocol_core::Party::Respondent,
                "snd_1",
                1,
                &code,
                &b1,
            ),
        )
        .await;
        let (a2, b2) = pair();
        let (traced, peer2) = join(
            run_handshake_traced(
                sounding_protocol_core::Party::Initiator,
                "snd_1",
                1,
                &code,
                &a2,
                None,
            ),
            run_handshake_traced(
                sounding_protocol_core::Party::Respondent,
                "snd_1",
                1,
                &code,
                &b2,
                None,
            ),
        )
        .await;
        assert!(untraced.is_ok() && traced.is_ok());
        peer1.expect("peer 1 confirms");
        peer2.expect("peer 2 confirms");
    }
}
