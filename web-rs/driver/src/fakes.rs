//! The shared test doubles, one per seam — the promotion `clock.rs`
//! promised for the second trait's arrival. The pattern: one fake per
//! browser object, scripted by the test, capturing what the driver said.
//!
//! Every fake is single-threaded on purpose (`RefCell`, `Cell`): the browser
//! the impls front is single-threaded, driver tests run on a current-thread
//! runtime, and a `Send` bound nothing needs would only constrain the wasm
//! impls. The *traits* are frozen; these doubles are test code, and a test that
//! needs a richer script extends them freely.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

use crate::DriverError;
use crate::clock::Clock;
use crate::peer::{IceServers, Messages, PeerEvent, PeerFactory, PeerLink};
use crate::socket::{SocketEvent, WsSocket};

/// A clock the test winds by hand. Sleeping advances it and resolves — the
/// deterministic model of "that much time passed": a test that wants the
/// timeout to fire lets the sleep run; a test that wants an event to win
/// scripts the event first.
pub struct FakeClock {
    now: Cell<f64>,
    /// Whether [`Clock::stall_ms`] fires: off by default, since a sleep
    /// here resolves at once and a stall bound would fail any read not
    /// already queued. A test of a stall bound turns it on.
    stalls: bool,
}

impl Default for FakeClock {
    fn default() -> Self {
        Self::new()
    }
}

impl FakeClock {
    pub fn new() -> Self {
        Self {
            now: Cell::new(0.0),
            stalls: false,
        }
    }

    /// A fake clock whose stall bounds fire, at once, like its sleeps.
    pub fn with_stalls() -> Self {
        Self {
            stalls: true,
            ..Self::new()
        }
    }

    pub fn advance_ms(&self, ms: f64) {
        self.now.set(self.now.get() + ms);
    }
}

impl Clock for FakeClock {
    fn now_ms(&self) -> f64 {
        self.now.get()
    }

    async fn sleep_ms(&self, ms: f64) {
        self.advance_ms(ms);
    }

    async fn stall_ms(&self, ms: f64) {
        if self.stalls {
            self.advance_ms(ms);
        } else {
            std::future::pending::<()>().await
        }
    }
}

/// A clock whose sleeps never end: for tests where every bound must lose,
/// because the other side is another future that still has to run.
#[derive(Clone, Copy, Default)]
pub struct PatientClock;

impl Clock for PatientClock {
    fn now_ms(&self) -> f64 {
        0.0
    }

    async fn sleep_ms(&self, _ms: f64) {
        std::future::pending::<()>().await
    }
}

/// The scripted socket. Events come out in script order; an
/// empty script says nothing, forever — a socket that has nothing to say
/// must not invent an answer, and a test that reads past its script hangs
/// its own runtime, loudly. A reader parked on an empty script *is*
/// woken by a later [`script`](FakeSocket::script) call, so a test can
/// feed events mid-flight (the interactive driver's gate tests script
/// announcements in reaction to emitted screens); a script nobody ever
/// extends still hangs, as before.
pub struct FakeSocket {
    events: RefCell<VecDeque<SocketEvent>>,
    sent: RefCell<Vec<String>>,
    sent_bytes: RefCell<Vec<Vec<u8>>>,
    closed: Cell<bool>,
    /// The parked reader to wake when the script grows (one reader per
    /// socket, the channel seam's own rule).
    reader: RefCell<Option<std::task::Waker>>,
}

impl Default for FakeSocket {
    fn default() -> Self {
        Self::new()
    }
}

impl FakeSocket {
    pub fn new() -> Self {
        Self {
            events: RefCell::new(VecDeque::new()),
            sent: RefCell::new(Vec::new()),
            sent_bytes: RefCell::new(Vec::new()),
            closed: Cell::new(false),
            reader: RefCell::new(None),
        }
    }

    /// Append one event to the script, waking a parked reader.
    pub fn script(&self, event: SocketEvent) {
        self.events.borrow_mut().push_back(event);
        if let Some(waker) = self.reader.borrow_mut().take() {
            waker.wake();
        }
    }

    /// Every frame the driver sent, in order.
    pub fn sent(&self) -> Vec<String> {
        self.sent.borrow().clone()
    }

    /// Every binary frame sent, in order — the envelope path's capture.
    pub fn sent_bytes(&self) -> Vec<Vec<u8>> {
        self.sent_bytes.borrow().clone()
    }
}

impl WsSocket for FakeSocket {
    fn send_text(&self, text: &str) -> Result<(), DriverError> {
        if self.closed.get() {
            return Err(DriverError("the fake socket is closed".into()));
        }
        self.sent.borrow_mut().push(text.to_string());
        Ok(())
    }

    fn send_bytes(&self, bytes: &[u8]) -> Result<(), DriverError> {
        if self.closed.get() {
            return Err(DriverError("the fake socket is closed".into()));
        }
        self.sent_bytes.borrow_mut().push(bytes.to_vec());
        Ok(())
    }

    fn close(&self) {
        if !self.closed.replace(true) {
            self.script(SocketEvent::Closed {
                code: 1000,
                reason: "closed by this side".into(),
            });
        }
    }

    async fn next_event(&self) -> SocketEvent {
        std::future::poll_fn(|cx| match self.events.borrow_mut().pop_front() {
            Some(event) => std::task::Poll::Ready(event),
            None => {
                *self.reader.borrow_mut() = Some(cx.waker().clone());
                std::task::Poll::Pending
            }
        })
        .await
    }
}

/// A channel owns the seams it runs (they are `&self` throughout, but the
/// channel takes them by value); a test that must keep scripting — or
/// asserting — after the handover clones an `Rc` and hands over the clone.
/// Pure delegation: the trait stays exactly as frozen.
impl WsSocket for Rc<FakeSocket> {
    fn send_text(&self, text: &str) -> Result<(), DriverError> {
        (**self).send_text(text)
    }

    fn send_bytes(&self, bytes: &[u8]) -> Result<(), DriverError> {
        (**self).send_bytes(bytes)
    }

    fn close(&self) {
        (**self).close()
    }

    async fn next_event(&self) -> SocketEvent {
        (**self).next_event().await
    }
}

/// [`Rc<FakeSocket>`](FakeSocket)'s reasoning, for the clock.
impl Clock for Rc<FakeClock> {
    fn now_ms(&self) -> f64 {
        (**self).now_ms()
    }

    async fn sleep_ms(&self, ms: f64) {
        (**self).sleep_ms(ms).await
    }

    async fn stall_ms(&self, ms: f64) {
        (**self).stall_ms(ms).await
    }
}

/// The scripted data channel: writes are captured, reads replay the
/// inbound queue, and an empty queue reads as `Ok(0)` — the channel-is-gone
/// answer — until a test feeds it.
#[derive(Default)]
pub struct FakeChannel {
    written: RefCell<Vec<Vec<u8>>>,
    inbound: RefCell<VecDeque<Vec<u8>>>,
    stalled: Cell<bool>,
}

impl FakeChannel {
    /// Every message the driver wrote, in order.
    pub fn written(&self) -> Vec<Vec<u8>> {
        self.written.borrow().clone()
    }

    /// Queue one inbound message for the driver to read.
    pub fn feed(&self, message: Vec<u8>) {
        self.inbound.borrow_mut().push_back(message);
    }

    /// Move everything written so far onto the inbound queue — the
    /// two-fakes-wired-together trick, in one object.
    pub fn loop_back(&self) {
        let written = std::mem::take(&mut *self.written.borrow_mut());
        self.inbound.borrow_mut().extend(written);
    }

    /// Script every write from here on to hang forever unaccepted — the
    /// shape of a send path gone quiet, which the transport's write-stall
    /// bound exists to turn into channel death.
    pub fn stall_writes(&self) {
        self.stalled.set(true);
    }
}

impl Messages for FakeChannel {
    async fn write(&self, message: Vec<u8>) -> Result<(), DriverError> {
        if self.stalled.get() {
            std::future::pending::<()>().await;
        }
        self.written.borrow_mut().push(message);
        Ok(())
    }

    async fn read(&self, buffer: &mut [u8]) -> Result<usize, DriverError> {
        match self.inbound.borrow_mut().pop_front() {
            Some(message) => {
                if message.len() > buffer.len() {
                    return Err(DriverError("a fake message outgrew the buffer".into()));
                }
                buffer[..message.len()].copy_from_slice(&message);
                Ok(message.len())
            }
            None => Ok(0),
        }
    }
}

/// One ICE candidate as the driver hands it over: the candidate line, its
/// `sdpMid`, and its `sdpMLineIndex`.
type Candidate = (String, Option<String>, Option<u16>);

/// The scripted peer connection. Descriptions are canned strings — SDP is
/// opaque to the driver, so a test only ever asserts they travelled — and
/// events replay in script order, pending forever past the script's end
/// like [`FakeSocket`]'s.
pub struct FakePeer {
    events: RefCell<VecDeque<PeerEvent<FakeChannel>>>,
    candidates: RefCell<Vec<Candidate>>,
    path: Cell<Option<sounding_peer::TransportPath>>,
    closed: Cell<bool>,
    /// Which description calls fail, scripted per method — how a test forces
    /// the negotiation exits a healthy browser never takes.
    fail_offer: Cell<bool>,
    fail_answer: Cell<bool>,
    fail_accept_answer: Cell<bool>,
}

impl Default for FakePeer {
    fn default() -> Self {
        Self::new()
    }
}

impl FakePeer {
    pub fn new() -> Self {
        Self {
            events: RefCell::new(VecDeque::new()),
            candidates: RefCell::new(Vec::new()),
            path: Cell::new(None),
            closed: Cell::new(false),
            fail_offer: Cell::new(false),
            fail_answer: Cell::new(false),
            fail_accept_answer: Cell::new(false),
        }
    }

    /// Make the next `offer` call fail, the shape of a peer connection that
    /// will not produce a description.
    pub fn fail_offer(&self) {
        self.fail_offer.set(true);
    }

    pub fn fail_answer(&self) {
        self.fail_answer.set(true);
    }

    pub fn fail_accept_answer(&self) {
        self.fail_accept_answer.set(true);
    }

    /// Append one event to the script.
    pub fn script(&self, event: PeerEvent<FakeChannel>) {
        self.events.borrow_mut().push_back(event);
    }

    /// Set what [`PeerLink::selected_path`] reports.
    pub fn set_selected_path(&self, path: sounding_peer::TransportPath) {
        self.path.set(Some(path));
    }

    /// Every candidate the driver added, in order.
    pub fn candidates(&self) -> Vec<Candidate> {
        self.candidates.borrow().clone()
    }

    pub fn is_closed(&self) -> bool {
        self.closed.get()
    }
}

impl PeerLink for FakePeer {
    type Channel = FakeChannel;

    async fn offer(&self) -> Result<String, DriverError> {
        if self.fail_offer.get() {
            return Err(DriverError("the fake peer refuses to offer".into()));
        }
        Ok("fake-offer-sdp".into())
    }

    async fn answer(&self, _offer: &str) -> Result<String, DriverError> {
        if self.fail_answer.get() {
            return Err(DriverError("the fake peer refuses to answer".into()));
        }
        Ok("fake-answer-sdp".into())
    }

    async fn accept_answer(&self, _answer: &str) -> Result<(), DriverError> {
        if self.fail_accept_answer.get() {
            return Err(DriverError("the fake peer refuses the answer".into()));
        }
        Ok(())
    }

    async fn add_candidate(
        &self,
        candidate: String,
        sdp_mid: Option<String>,
        sdp_m_line_index: Option<u16>,
    ) {
        self.candidates
            .borrow_mut()
            .push((candidate, sdp_mid, sdp_m_line_index));
    }

    async fn next_event(&self) -> PeerEvent<FakeChannel> {
        let scripted = self.events.borrow_mut().pop_front();
        match scripted {
            Some(event) => event,
            None => std::future::pending().await,
        }
    }

    async fn selected_path(&self) -> Option<sounding_peer::TransportPath> {
        self.path.get()
    }

    fn close(&self) {
        self.closed.set(true);
    }
}

/// [`Rc<FakeSocket>`](FakeSocket)'s reasoning, for the peer: a test that
/// asserts on the link after the handover (that it was closed) keeps a
/// clone and hands over the other.
impl PeerLink for Rc<FakePeer> {
    type Channel = FakeChannel;

    async fn offer(&self) -> Result<String, DriverError> {
        (**self).offer().await
    }

    async fn answer(&self, offer: &str) -> Result<String, DriverError> {
        (**self).answer(offer).await
    }

    async fn accept_answer(&self, answer: &str) -> Result<(), DriverError> {
        (**self).accept_answer(answer).await
    }

    async fn add_candidate(
        &self,
        candidate: String,
        sdp_mid: Option<String>,
        sdp_m_line_index: Option<u16>,
    ) {
        (**self)
            .add_candidate(candidate, sdp_mid, sdp_m_line_index)
            .await
    }

    async fn next_event(&self) -> PeerEvent<FakeChannel> {
        (**self).next_event().await
    }

    async fn selected_path(&self) -> Option<sounding_peer::TransportPath> {
        (**self).selected_path().await
    }

    async fn path_detail(&self) -> Option<crate::path::PathDetail> {
        (**self).path_detail().await
    }

    fn close(&self) {
        (**self).close()
    }
}

/// A factory holding the one link a test built and scripted in advance.
/// Opening twice — or opening when built empty via [`refusing`]
/// (Self::refusing) — fails the way a browser with no WebRTC does. Generic
/// over the link, so a test can hand over any scripted one.
pub struct FakePeerFactory<L = FakePeer> {
    link: RefCell<Option<L>>,
}

impl<L> FakePeerFactory<L> {
    pub fn handing_over(link: L) -> Self {
        Self {
            link: RefCell::new(Some(link)),
        }
    }

    /// A factory that refuses to open at all: "no WebRTC in this browser".
    pub fn refusing() -> Self {
        Self {
            link: RefCell::new(None),
        }
    }
}

impl<L: PeerLink> PeerFactory for FakePeerFactory<L> {
    type Link = L;

    async fn open(&self, _ice: &IceServers, _force_turn: bool) -> Result<L, DriverError> {
        self.link
            .borrow_mut()
            .take()
            .ok_or_else(|| DriverError("the fake factory has no link to open".into()))
    }
}
