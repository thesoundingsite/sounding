//! The reconnect loop: the browser shell's backoff schedule, behind the
//! driver's `Clock` seam. A socket that drops for any reason other than
//! the session being over gets a fresh connection with the same token — a
//! token binds its slot only while the slot is live — after a capped
//! exponential backoff, and a spent budget gives up honestly rather than
//! retry forever.
//!
//! The *decision* to reconnect is not made here: `Bookkeeping` answers it,
//! and the session's orchestration asks it on every channel death. This module
//! only knows how to try again: whom to ask for a socket, how long to wait
//! between tries, and when the budget is gone. The schedule resets on the
//! orchestrator's word — a successful `Welcome` — never on this module's
//! own.

use std::cell::Cell;

use sounding_web_driver::clock::Clock;
use sounding_web_driver::socket::WsSocket;

use crate::channel::RelayChannel;
use sounding_web_run::ChannelError;

/// The browser shell's backoff schedule: capped, finite, walked one
/// entry per failed try; walking off the end is the honest give-up.
pub const RECONNECT_DELAYS_MS: [f64; 5] = [500.0, 1000.0, 2000.0, 4000.0, 8000.0];

/// The connection supervisor: makes sockets through `factory`, binds them
/// into channels, and paces the retries.
pub struct Reconnector<F, C> {
    factory: F,
    clock: C,
    /// The next schedule entry a failed try will consume. Persists across
    /// [`connect`](Reconnector::connect) calls on purpose: a connection
    /// that bound but died before its `Welcome` spent its entry, and only
    /// a Welcome buys the budget back.
    delay_index: Cell<usize>,
}

impl<S, F, C> Reconnector<F, C>
where
    S: WsSocket,
    F: Fn() -> Result<S, ChannelError>,
    C: Clock,
{
    pub fn new(factory: F, clock: C) -> Reconnector<F, C> {
        Reconnector {
            factory,
            clock,
            delay_index: Cell::new(0),
        }
    }

    /// A bound channel, however many tries it takes: the first try is
    /// immediate (the initial connect), every failed try consumes the
    /// next schedule entry and waits it out, and a spent schedule is a
    /// fatal, final `Err`.
    pub async fn connect(&self, token: &str) -> Result<RelayChannel<S>, ChannelError> {
        match self.try_once(token).await {
            Ok(channel) => Ok(channel),
            Err(error) => self.retry_after(token, error).await,
        }
    }

    /// A bound channel after a connection was *lost*: a delay is consumed
    /// before the first dial, because the socket that just died was itself
    /// a spent try. Same schedule, same budget, same give-up.
    pub async fn reconnect(&self, token: &str) -> Result<RelayChannel<S>, ChannelError> {
        self.retry_after(token, ChannelError("the connection was lost".into()))
            .await
    }

    async fn try_once(&self, token: &str) -> Result<RelayChannel<S>, ChannelError> {
        match (self.factory)() {
            Ok(socket) => RelayChannel::bind(socket, token).await,
            Err(e) => Err(e),
        }
    }

    /// Walk the schedule: consume an entry, wait it out, dial — until a
    /// bind succeeds or the budget is spent.
    async fn retry_after(
        &self,
        token: &str,
        mut error: ChannelError,
    ) -> Result<RelayChannel<S>, ChannelError> {
        loop {
            let index = self.delay_index.get();
            let Some(delay) = RECONNECT_DELAYS_MS.get(index) else {
                return Err(ChannelError(format!(
                    "the reconnect budget is spent; the last try said: {error}"
                )));
            };
            self.delay_index.set(index + 1);
            self.clock.sleep_ms(*delay).await;
            match self.try_once(token).await {
                Ok(channel) => return Ok(channel),
                Err(e) => error = e,
            }
        }
    }

    /// Start the schedule over: the relay welcomed us.
    pub fn reset(&self) {
        self.delay_index.set(0);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::rc::Rc;

    use sounding_web_driver::fakes::{FakeClock, FakeSocket};
    use sounding_web_driver::socket::SocketEvent;

    use super::*;

    /// One scripted outcome per factory call.
    enum Try {
        /// The constructor itself refuses (no socket at all).
        Refuse,
        /// A socket that closes before it opens.
        Dead,
        /// A socket that opens and binds.
        Opens,
    }

    struct Fixture {
        tries: Rc<RefCell<VecDeque<Try>>>,
        calls: Rc<Cell<usize>>,
        clock: Rc<FakeClock>,
    }

    impl Fixture {
        fn new(tries: Vec<Try>) -> Fixture {
            Fixture {
                tries: Rc::new(RefCell::new(tries.into())),
                calls: Rc::new(Cell::new(0)),
                clock: Rc::new(FakeClock::new()),
            }
        }

        fn reconnector(
            &self,
        ) -> Reconnector<impl Fn() -> Result<Rc<FakeSocket>, ChannelError>, Rc<FakeClock>> {
            let tries = Rc::clone(&self.tries);
            let calls = Rc::clone(&self.calls);
            let factory = move || {
                calls.set(calls.get() + 1);
                match tries.borrow_mut().pop_front() {
                    Some(Try::Refuse) => Err(ChannelError("no socket".into())),
                    Some(Try::Dead) => {
                        let socket = Rc::new(FakeSocket::new());
                        socket.script(SocketEvent::Closed {
                            code: 1006,
                            reason: "refused".into(),
                        });
                        Ok(socket)
                    }
                    Some(Try::Opens) => {
                        let socket = Rc::new(FakeSocket::new());
                        socket.script(SocketEvent::Open);
                        Ok(socket)
                    }
                    None => panic!("the test scripted too few tries"),
                }
            };
            Reconnector::new(factory, Rc::clone(&self.clock))
        }
    }

    /// The first try is immediate: no delay is consumed when the socket is
    /// simply there — the initial connect.
    #[tokio::test]
    async fn the_first_try_is_immediate() {
        let fixture = Fixture::new(vec![Try::Opens]);
        fixture
            .reconnector()
            .connect("token-1")
            .await
            .expect("an opening socket binds");
        assert_eq!(fixture.clock.now_ms(), 0.0);
        assert_eq!(fixture.calls.get(), 1);
    }

    /// Each failed try consumes the next schedule entry — 500, 1000,
    /// 2000 — and the try after the waits succeeds.
    #[tokio::test]
    async fn failed_tries_walk_the_schedule() {
        let fixture = Fixture::new(vec![Try::Dead, Try::Refuse, Try::Dead, Try::Opens]);
        fixture
            .reconnector()
            .connect("token-1")
            .await
            .expect("the fourth try binds");
        assert_eq!(fixture.clock.now_ms(), 500.0 + 1000.0 + 2000.0);
        assert_eq!(fixture.calls.get(), 4);
    }

    /// The schedule's honest end: a spent schedule is a final error,
    /// after every entry was waited out — never an unbounded retry.
    #[tokio::test]
    async fn a_spent_budget_gives_up() {
        let fixture = Fixture::new(vec![
            Try::Dead,
            Try::Dead,
            Try::Dead,
            Try::Dead,
            Try::Dead,
            Try::Dead,
        ]);
        let error = fixture
            .reconnector()
            .connect("token-1")
            .await
            .err()
            .expect("six failures spend the budget");
        assert!(error.0.contains("budget is spent"), "{error}");
        assert_eq!(
            fixture.clock.now_ms(),
            500.0 + 1000.0 + 2000.0 + 4000.0 + 8000.0
        );
        assert_eq!(fixture.calls.get(), 6);
    }

    /// The lost-connection shape: reconnect() consumes a delay
    /// before its first dial — the socket that died was a spent try.
    #[tokio::test]
    async fn reconnect_waits_before_the_first_dial() {
        let fixture = Fixture::new(vec![Try::Opens]);
        fixture
            .reconnector()
            .reconnect("token-1")
            .await
            .expect("the delayed dial binds");
        assert_eq!(fixture.clock.now_ms(), 500.0);
        assert_eq!(fixture.calls.get(), 1);
    }

    /// The schedule is a budget per welcomed connection, not per
    /// call — it persists across connects until reset() (the Welcome, or
    /// the human's own reconnect), then starts over at 500.
    #[tokio::test]
    async fn reset_restarts_the_schedule() {
        let fixture = Fixture::new(vec![
            Try::Dead,
            Try::Opens,
            Try::Dead,
            Try::Opens,
            Try::Dead,
            Try::Opens,
        ]);
        let reconnector = fixture.reconnector();

        reconnector
            .connect("token-1")
            .await
            .expect("second try binds");
        assert_eq!(fixture.clock.now_ms(), 500.0);

        // No reset (this connection never got its Welcome): the next
        // failure consumes the *next* entry, 1000.
        reconnector
            .connect("token-1")
            .await
            .expect("fourth try binds");
        assert_eq!(fixture.clock.now_ms(), 500.0 + 1000.0);

        // Reset (the Welcome arrived, or a human asked): back to 500.
        reconnector.reset();
        reconnector
            .connect("token-1")
            .await
            .expect("sixth try binds");
        assert_eq!(fixture.clock.now_ms(), 500.0 + 1000.0 + 500.0);
    }
}
