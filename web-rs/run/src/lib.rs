//! The relay-free parts of a Sounding's run in the browser: what a party needs
//! between "the pipe to the other party is open" and "the result bit is known"
//! that does not depend on who carries the pipe. The paid client's session
//! (`sounding-web-session`) runs these over relayd's channel; a client with
//! another pipe can run them over its own.
//!
//! What lives here: the [`attempt`]'s confirm and run steps over a
//! [`RunLink`](attempt::RunLink), the client-side [`lockout`] on failed
//! handshakes and its persistence seam ([`lockout_store`]), the transcript
//! [`recorded`]-pipe wrapper, the run's half of the [`screen`] decision, and
//! the [`trace`] bus with its pipe decorator and engine observer.

pub mod attempt;
pub mod lockout;
pub mod lockout_store;
pub mod recorded;
pub mod release;
pub mod screen;
pub mod stall;
pub mod trace;

/// What a session-level failure says: a sentence for the caller, never a
/// structure to match on — `DriverError`'s twin, one layer up. `Clone`
/// because the router stores the close error and replays it to every
/// later recv.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelError(pub String);

impl ChannelError {
    pub fn of(context: &str, error: impl std::fmt::Display) -> ChannelError {
        ChannelError(format!("{context}: {error}"))
    }
}

impl std::fmt::Display for ChannelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// A paired in-memory frame pipe for tests: end A's sends are end B's
/// receives and vice versa — the two-parties-in-one-process fixture the
/// real-handshake and transcript tests run over. Other crates' tests take
/// it through the `test-support` feature.
#[cfg(any(test, feature = "test-support"))]
pub mod test_pair {
    use std::cell::{Cell, RefCell};

    use sounding_core::{SealedTransport, Transport, circuit_variant, run_handshake, run_sounding};
    use sounding_protocol_core::{Code, Party, Role};
    use tokio::sync::mpsc;

    use crate::ChannelError;

    pub struct PairEnd {
        out: mpsc::UnboundedSender<Vec<u8>>,
        inbound: RefCell<mpsc::UnboundedReceiver<Vec<u8>>>,
    }

    /// Two connected ends.
    pub fn pair() -> (PairEnd, PairEnd) {
        let (a_out, b_in) = mpsc::unbounded_channel();
        let (b_out, a_in) = mpsc::unbounded_channel();
        (
            PairEnd {
                out: a_out,
                inbound: RefCell::new(a_in),
            },
            PairEnd {
                out: b_out,
                inbound: RefCell::new(b_in),
            },
        )
    }

    impl Transport for PairEnd {
        type Error = ChannelError;

        async fn send(&self, _to: Party, frame: Vec<u8>) -> Result<(), ChannelError> {
            self.out
                .send(frame)
                .map_err(|_| ChannelError("the paired end is gone".into()))
        }

        // The receiver's `recv` needs the mutable borrow for the whole
        // await, and holding it is sound here: the pair is a single-threaded
        // test fixture, and exactly one task ever reads an end, so nothing
        // else borrows `inbound` while a receive waits.
        #[allow(clippy::await_holding_refcell_ref)]
        async fn recv(&self, _from: Party) -> Result<Vec<u8>, ChannelError> {
            self.inbound
                .borrow_mut()
                .recv()
                .await
                .ok_or_else(|| ChannelError("the paired end is gone".into()))
        }
    }

    /// A pipe that forwards every frame but the one at `drop_at`, and says
    /// when it has dropped it. With `drop_at` the Initiator's last engine
    /// frame (its `lambda`) it is the dishonest Initiator: it learns the bit
    /// and the Respondent does not. With `usize::MAX` it only counts.
    pub struct WithholdOne<'a, T: Transport> {
        inner: &'a T,
        sent: Cell<usize>,
        drop_at: usize,
        dropped: &'a Cell<bool>,
    }

    impl<'a, T: Transport> WithholdOne<'a, T> {
        pub fn new(inner: &'a T, drop_at: usize, dropped: &'a Cell<bool>) -> Self {
            WithholdOne {
                inner,
                sent: Cell::new(0),
                drop_at,
                dropped,
            }
        }

        /// Frames handed to this pipe so far, the dropped one included.
        pub fn sent(&self) -> usize {
            self.sent.get()
        }
    }

    impl<T: Transport> Transport for WithholdOne<'_, T> {
        type Error = T::Error;

        async fn send(&self, to: Party, frame: Vec<u8>) -> Result<(), T::Error> {
            let index = self.sent.get();
            self.sent.set(index + 1);
            if index == self.drop_at {
                self.dropped.set(true);
                return Ok(());
            }
            self.inner.send(to, frame).await
        }

        async fn recv(&self, from: Party) -> Result<Vec<u8>, T::Error> {
            self.inner.recv(from).await
        }
    }

    /// How many engine frames the Initiator sends in one honest run when it
    /// holds `initiator_role`: fixed by the circuit, not by the Bounds.
    pub async fn initiator_engine_frames(initiator_role: Role) -> usize {
        let (a, b) = pair();
        let code = Code::new("745 219").expect("parses");
        let (ka, kb) = futures_util::future::join(
            run_handshake(Party::Initiator, "snd_frames", 1, &code, &a),
            run_handshake(Party::Respondent, "snd_frames", 1, &code, &b),
        )
        .await;
        let sa = SealedTransport::new(&a, ka.expect("confirms"));
        let sb = SealedTransport::new(&b, kb.expect("confirms"));
        let never = Cell::new(false);
        let counting = WithholdOne::new(&sa, usize::MAX, &never);
        let (bit_a, bit_b) = futures_util::future::join(
            run_sounding(
                Party::Initiator,
                circuit_variant(Party::Initiator, initiator_role),
                1,
                &counting,
            ),
            run_sounding(
                Party::Respondent,
                circuit_variant(Party::Respondent, initiator_role.opposite()),
                1,
                &sb,
            ),
        )
        .await;
        assert!(bit_a.is_ok() && bit_b.is_ok(), "the honest run completes");
        counting.sent()
    }
}
