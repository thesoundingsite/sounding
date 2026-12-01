//! One data channel, two lanes. Every message on the channel starts with a lane
//! tag byte:
//!
//! - lane 0, the engine's: the tag, then the attempt number (4 bytes, big
//!   endian), then one envelope exactly as [`RtcTransport`] writes it;
//! - lane 1, control: the tag, then one control message.
//!
//! The attempt number is there because free reuses the one channel for
//! every attempt of a Sounding, and each attempt's transport numbers its
//! frames from zero: a frame the dead attempt left in flight must not be
//! read as the new attempt's. A reader drops frames of older attempts and
//! leaves frames of newer ones queued for the attempt they belong to.
//!
//! One reader pumps the channel at a time (the read buffer's lock) and
//! routes whatever it reads to its lane's queue. A reader first looks in
//! its own queue; if it is empty, it pumps when no one else is, and
//! otherwise waits for the pumper to route something and looks again.
//! Waiting on the lock instead would deadlock: a reader holding it would
//! block on the channel while the other lane's message sat queued behind
//! it, unread. So neither lane can starve the other, and nothing spawns a
//! task.
//!
//! The lane header rides inside the frame budget, as the envelope header
//! does (`sounding_peer::channel_is_usable`'s doc): the engine lane's
//! transport is told the peer's limit minus [`LANE_HEADER_BYTES`], so an
//! oversized frame is refused before it reaches the channel.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

use futures_util::future::{Either, select};
use sounding_protocol_core::{ENVELOPE_HEADER_BYTES, Party};
use sounding_web_driver::DriverError;
use sounding_web_driver::clock::Clock;
use sounding_web_driver::peer::Messages;
use sounding_web_driver::transport::{ADVERTISED_MAX_MESSAGE_BYTES, RtcTransport};
use tokio::sync::{MutexGuard, Notify};

/// The engine lane's header: the tag byte and the attempt number.
pub const LANE_HEADER_BYTES: usize = 5;

const ENGINE: u8 = 0;

/// The most this side holds for lanes nobody is reading yet: the same
/// bound relayd puts on each direction of a paid Sounding. Past it the peer
/// is flooding, not talking.
const MAX_QUEUED_BYTES: usize = 4 * 1024 * 1024;
const CONTROL: u8 = 1;

/// The largest message the mux reads: a whole engine frame, its envelope
/// header and the lane header.
const READ_BUFFER_BYTES: usize =
    ADVERTISED_MAX_MESSAGE_BYTES + ENVELOPE_HEADER_BYTES + LANE_HEADER_BYTES;

/// How long a comparison under way may go without a frame. An estimate: the
/// native comparison took about 80 ms, and a slow phone's wasm has not been
/// measured.
const FRAME_STALL_BOUND_MS: f64 = 60_000.0;

/// The two lanes over one channel. Shared (`Rc`) by the engine lane's
/// transport and whoever speaks the control lane.
pub struct Mux<M: Messages> {
    channel: M,
    engine: RefCell<VecDeque<(u32, Vec<u8>)>>,
    control: RefCell<VecDeque<Vec<u8>>>,
    /// Set once the channel is gone (a zero read, a read error, or a
    /// message on no known lane): every later read on either lane then
    /// answers `Ok(0)` once its queue is empty.
    closed: RefCell<Option<String>>,
    /// The read buffer. Holding it is being the one reader.
    reader: tokio::sync::Mutex<Vec<u8>>,
    /// Signalled whenever a pump ends, routed or not: the waiting readers
    /// look in their queues again.
    routed: Notify,
    /// The channel ended because the other side spoke no lane this side
    /// knows, as opposed to going away.
    violated: Cell<bool>,
    /// Whether a quiet peer is a person or a stall.
    stage: Cell<Stage>,
}

/// Where the current attempt stands, for the stall bound. A dead peer is the
/// connection's to report; this covers a live one that goes quiet, a frozen
/// tab being the realistic case. The wait is bounded only once the other
/// side has shown it submitted, because until then it may still be typing.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// The handshake, or the gate after it: a person may be the wait.
    Handshake,
    /// This side submitted; the other side's first frame is still due.
    AwaitingFirstFrame,
    /// Both have submitted, and the exchange is machine speed.
    Comparing,
}

impl<M: Messages> Mux<M> {
    pub fn new(channel: M) -> Rc<Mux<M>> {
        Rc::new(Mux {
            channel,
            engine: RefCell::new(VecDeque::new()),
            control: RefCell::new(VecDeque::new()),
            closed: RefCell::new(None),
            reader: tokio::sync::Mutex::new(vec![0u8; READ_BUFFER_BYTES]),
            routed: Notify::new(),
            violated: Cell::new(false),
            stage: Cell::new(Stage::Handshake),
        })
    }

    /// Why the channel is gone, once it is.
    pub fn closed(&self) -> Option<String> {
        self.closed.borrow().clone()
    }

    /// Whether the other side broke the lane protocol.
    pub fn violated(&self) -> bool {
        self.violated.get()
    }

    /// This side has submitted its Bound: from the other side's first
    /// frame on, the exchange is machine speed.
    pub fn begin_comparison(&self) {
        self.stage.set(Stage::AwaitingFirstFrame);
    }

    /// A new attempt's handshake is about to begin.
    pub fn new_attempt(&self) {
        self.stage.set(Stage::Handshake);
    }

    /// Sends one control message.
    pub async fn write_control(&self, message: &[u8]) -> Result<(), DriverError> {
        let mut framed = Vec::with_capacity(1 + message.len());
        framed.push(CONTROL);
        framed.extend_from_slice(message);
        self.channel.write(framed).await
    }

    /// The next control message, or `None` once the channel is gone and
    /// nothing is left queued.
    pub async fn read_control(&self) -> Option<Vec<u8>> {
        self.next_on(|| self.control.borrow_mut().pop_front()).await
    }

    async fn write_engine(&self, attempt: u32, message: Vec<u8>) -> Result<(), DriverError> {
        let mut framed = Vec::with_capacity(LANE_HEADER_BYTES + message.len());
        framed.push(ENGINE);
        framed.extend_from_slice(&attempt.to_be_bytes());
        framed.extend_from_slice(&message);
        self.channel.write(framed).await
    }

    async fn read_engine<C: Clock>(
        &self,
        attempt: u32,
        out: &mut [u8],
        clock: &C,
    ) -> Result<usize, DriverError> {
        let next = self.next_on(|| self.take_engine(attempt));
        let message = if self.stage.get() == Stage::Comparing {
            // `select` polls the read first: a frame already here is no
            // stall, and a dropped read loses nothing (the queues keep it).
            let next = std::pin::pin!(next);
            let stall = std::pin::pin!(clock.sleep_ms(FRAME_STALL_BOUND_MS));
            match select(next, stall).await {
                Either::Left((message, _)) => message,
                Either::Right(((), _)) => {
                    return Err(DriverError(format!(
                        "the other side sent nothing for {}s during the comparison",
                        (FRAME_STALL_BOUND_MS / 1000.0) as u64,
                    )));
                }
            }
        } else {
            next.await
        };
        let Some(message) = message else {
            return Ok(0);
        };
        if self.stage.get() == Stage::AwaitingFirstFrame {
            self.stage.set(Stage::Comparing);
        }
        if message.len() > out.len() {
            return Err(DriverError(format!(
                "an engine message of {} B outgrew the reader's {} B",
                message.len(),
                out.len()
            )));
        }
        out[..message.len()].copy_from_slice(&message);
        Ok(message.len())
    }

    /// A lane's next message, as `take` finds it in that lane's queue, or
    /// `None` once the channel is gone and nothing is left queued.
    async fn next_on(&self, take: impl Fn() -> Option<Vec<u8>>) -> Option<Vec<u8>> {
        loop {
            if let Some(message) = take() {
                return Some(message);
            }
            if self.closed.borrow().is_some() {
                return None;
            }
            match self.reader.try_lock() {
                Ok(guard) => {
                    let mut pumping = Pumping {
                        buffer: guard,
                        routed: &self.routed,
                    };
                    self.pump(&mut pumping.buffer).await;
                }
                // Registered on its first poll, which is this one: the
                // pumper cannot run between the check above and here.
                Err(_) => self.routed.notified().await,
            }
        }
    }

    /// This attempt's next frame, if queued: older attempts' frames are
    /// dropped on the way, newer ones left where they are.
    fn take_engine(&self, attempt: u32) -> Option<Vec<u8>> {
        let mut queue = self.engine.borrow_mut();
        while queue.front().is_some_and(|(a, _)| *a < attempt) {
            queue.pop_front();
        }
        let position = queue.iter().position(|(a, _)| *a == attempt)?;
        queue.remove(position).map(|(_, message)| message)
    }

    /// Reads one message off the channel and queues it on its lane.
    async fn pump(&self, buffer: &mut [u8]) {
        let read = match self.channel.read(buffer).await {
            Ok(0) => return self.close("the data channel closed"),
            Ok(read) => read,
            Err(error) => return self.close(&error.to_string()),
        };
        let message = &buffer[..read];
        let queued: usize = self
            .engine
            .borrow()
            .iter()
            .map(|(_, m)| m.len())
            .sum::<usize>()
            + self.control.borrow().iter().map(Vec::len).sum::<usize>();
        if queued + read > MAX_QUEUED_BYTES {
            self.violated.set(true);
            return self.close(&format!(
                "more than {MAX_QUEUED_BYTES} bytes queued from the peer with nobody reading"
            ));
        }
        match message[0] {
            ENGINE if read >= LANE_HEADER_BYTES => {
                let attempt = u32::from_be_bytes([message[1], message[2], message[3], message[4]]);
                self.engine
                    .borrow_mut()
                    .push_back((attempt, message[LANE_HEADER_BYTES..].to_vec()));
            }
            CONTROL => self.control.borrow_mut().push_back(message[1..].to_vec()),
            // A peer that speaks no lane this side knows is not running
            // this protocol: the channel is as good as gone.
            tag => {
                self.violated.set(true);
                self.close(&format!("a data channel message on no known lane ({tag})"));
            }
        }
    }

    fn close(&self, why: &str) {
        self.closed
            .borrow_mut()
            .get_or_insert_with(|| why.to_string());
    }
}

/// The pumper's hold on the read buffer. Dropping it, whether the pump
/// finished or its reader was dropped mid-read, wakes the waiting readers:
/// otherwise a reader dropped while pumping would leave the others waiting
/// for a pump that never ends.
struct Pumping<'a> {
    buffer: MutexGuard<'a, Vec<u8>>,
    routed: &'a Notify,
}

impl Drop for Pumping<'_> {
    fn drop(&mut self) {
        self.routed.notify_waiters();
    }
}

/// The engine's lane for one attempt, as the [`Messages`] an
/// [`RtcTransport`] runs over.
pub struct EngineLane<M: Messages, C: Clock> {
    mux: Rc<Mux<M>>,
    attempt: u32,
    clock: C,
}

impl<M: Messages, C: Clock> EngineLane<M, C> {
    pub fn new(mux: Rc<Mux<M>>, attempt: u32, clock: C) -> EngineLane<M, C> {
        EngineLane {
            mux,
            attempt,
            clock,
        }
    }
}

impl<M: Messages, C: Clock> Messages for EngineLane<M, C> {
    async fn write(&self, message: Vec<u8>) -> Result<(), DriverError> {
        self.mux.write_engine(self.attempt, message).await
    }

    async fn read(&self, buffer: &mut [u8]) -> Result<usize, DriverError> {
        self.mux
            .read_engine(self.attempt, buffer, &self.clock)
            .await
    }
}

/// The engine transport for one attempt over the mux: [`RtcTransport`]
/// over that attempt's [`EngineLane`], told the peer's message limit less
/// the lane header.
pub fn engine_transport<M: Messages, C: Clock + Clone>(
    mux: Rc<Mux<M>>,
    attempt: u32,
    clock: C,
    party: Party,
    peer_max_message_bytes: usize,
) -> RtcTransport<EngineLane<M, C>, C> {
    RtcTransport::new(
        EngineLane::new(mux, attempt, clock.clone()),
        clock,
        party,
        peer_max_message_bytes.saturating_sub(LANE_HEADER_BYTES),
    )
}

#[cfg(test)]
mod tests {
    use sounding_core::Transport;
    use sounding_web_driver::fakes::{FakeChannel, FakeClock, PatientClock};

    use super::*;

    fn engine(attempt: u32, payload: &[u8]) -> Vec<u8> {
        let mut framed = vec![ENGINE];
        framed.extend_from_slice(&attempt.to_be_bytes());
        framed.extend_from_slice(payload);
        framed
    }

    fn control(payload: &[u8]) -> Vec<u8> {
        let mut framed = vec![CONTROL];
        framed.extend_from_slice(payload);
        framed
    }

    #[tokio::test]
    async fn each_lane_writes_its_own_header() {
        let mux = Mux::new(FakeChannel::default());
        mux.write_control(b"hi").await.unwrap();
        EngineLane::new(mux.clone(), 3, PatientClock)
            .write(b"frame".to_vec())
            .await
            .unwrap();
        assert_eq!(
            mux.channel.written(),
            vec![control(b"hi"), engine(3, b"frame")]
        );
    }

    #[tokio::test]
    async fn interleaved_lanes_each_get_their_own_messages_in_order() {
        let mux = Mux::new(FakeChannel::default());
        for message in [
            engine(1, b"e1"),
            control(b"c1"),
            engine(1, b"e2"),
            control(b"c2"),
        ] {
            mux.channel.feed(message);
        }
        let lane = EngineLane::new(mux.clone(), 1, PatientClock);
        let mut buffer = [0u8; 16];
        // The control reader pumps past both engine frames, which wait.
        assert_eq!(mux.read_control().await.as_deref(), Some(&b"c1"[..]));
        assert_eq!(mux.read_control().await.as_deref(), Some(&b"c2"[..]));
        let read = lane.read(&mut buffer).await.unwrap();
        assert_eq!(&buffer[..read], b"e1");
        let read = lane.read(&mut buffer).await.unwrap();
        assert_eq!(&buffer[..read], b"e2");
    }

    #[tokio::test]
    async fn a_dead_attempts_frames_are_dropped_and_a_newer_ones_wait() {
        let mux = Mux::new(FakeChannel::default());
        for message in [engine(1, b"stale"), engine(3, b"later"), engine(2, b"mine")] {
            mux.channel.feed(message);
        }
        let mut buffer = [0u8; 16];
        let read = EngineLane::new(mux.clone(), 2, PatientClock)
            .read(&mut buffer)
            .await
            .unwrap();
        assert_eq!(&buffer[..read], b"mine", "attempt 1's frame was dropped");
        let read = EngineLane::new(mux.clone(), 3, PatientClock)
            .read(&mut buffer)
            .await
            .unwrap();
        assert_eq!(&buffer[..read], b"later", "attempt 3's frame waited");
        assert!(mux.engine.borrow().is_empty(), "nothing stale left queued");
    }

    #[tokio::test]
    async fn a_closed_channel_ends_both_lanes_after_what_was_queued() {
        let mux = Mux::new(FakeChannel::default());
        mux.channel.feed(control(b"last words"));
        let mut buffer = [0u8; 16];
        // The engine reader pumps the control message, then the empty
        // fake reads as closed: the channel-gone answer.
        let lane = EngineLane::new(mux.clone(), 1, PatientClock);
        assert_eq!(lane.read(&mut buffer).await.unwrap(), 0);
        assert!(mux.closed().is_some());
        assert_eq!(
            mux.read_control().await.as_deref(),
            Some(&b"last words"[..]),
            "what arrived before the close is still delivered"
        );
        assert_eq!(mux.read_control().await, None);
    }

    /// The deadlock this design exists to avoid: the engine reader pumps
    /// while the control reader waits; the frame that arrives is the engine
    /// reader's own, and it must be read rather than stranded behind a
    /// control reader now blocked on the channel.
    #[tokio::test]
    async fn a_waiting_reader_never_strands_the_pumpers_own_message() {
        let (ours, theirs) = crate::test_channel::channel_pair();
        let mux = Mux::new(ours);
        let lane = EngineLane::new(mux.clone(), 1, PatientClock);
        let mut buffer = [0u8; 16];
        let reading = async {
            let read = lane.read(&mut buffer).await.unwrap();
            buffer[..read].to_vec()
        };
        let watching = mux.read_control();
        let sending = async {
            tokio::task::yield_now().await;
            theirs.write(engine(1, b"e")).await.unwrap();
        };
        let raced = async {
            futures_util::pin_mut!(reading, watching);
            let read = match futures_util::future::select(reading, watching).await {
                futures_util::future::Either::Left((read, _)) => read,
                futures_util::future::Either::Right(_) => panic!("no control message was sent"),
            };
            assert_eq!(read, b"e");
        };
        tokio::time::timeout(
            std::time::Duration::from_secs(5),
            futures_util::future::join(raced, sending),
        )
        .await
        .expect("the engine frame was read, not stranded");
    }

    /// A lane on a channel whose other end stays open, timed by `clock`.
    fn lane_over<C: Clock>(
        clock: C,
    ) -> (
        Rc<Mux<crate::test_channel::ChannelEnd>>,
        EngineLane<crate::test_channel::ChannelEnd, C>,
        crate::test_channel::ChannelEnd,
    ) {
        let (ours, theirs) = crate::test_channel::channel_pair();
        let mux = Mux::new(ours);
        let lane = EngineLane::new(mux.clone(), 1, clock);
        (mux, lane, theirs)
    }

    /// Lets the reader start waiting, then sends one engine frame.
    async fn after_a_moment(theirs: &crate::test_channel::ChannelEnd, payload: &[u8]) {
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }
        theirs.write(engine(1, payload)).await.unwrap();
    }

    /// Before the other side's first frame the wait may be a person: a
    /// fake clock's sleep ends at once, and the read still waits.
    #[tokio::test]
    async fn the_first_comparison_frame_may_wait_for_a_person() {
        let (mux, lane, theirs) = lane_over(FakeClock::new());
        mux.begin_comparison();
        let mut buffer = [0u8; 16];
        let (read, ()) =
            futures_util::future::join(lane.read(&mut buffer), after_a_moment(&theirs, b"f1"))
                .await;
        assert_eq!(read.expect("not bounded yet"), 2);
    }

    /// From then on a quiet peer is an error, after the bound.
    #[tokio::test]
    async fn a_comparison_that_stops_moving_is_an_error() {
        let clock = Rc::new(FakeClock::new());
        let (mux, lane, theirs) = lane_over(Rc::clone(&clock));
        mux.begin_comparison();
        theirs.write(engine(1, b"f1")).await.unwrap();
        let mut buffer = [0u8; 16];
        lane.read(&mut buffer).await.unwrap();
        assert_eq!(clock.now_ms(), 0.0, "the first read is not timed");
        let stalled = lane.read(&mut buffer).await.expect_err("nothing came");
        assert!(stalled.to_string().contains("60"), "{stalled}");
        assert_eq!(clock.now_ms(), 60_000.0);
    }

    /// A frame already queued is not a stall, whatever the clock says.
    #[tokio::test]
    async fn a_queued_frame_beats_the_bound() {
        let (mux, lane, theirs) = lane_over(FakeClock::new());
        mux.begin_comparison();
        for payload in [b"f1", b"f2"] {
            theirs.write(engine(1, payload)).await.unwrap();
        }
        let mut buffer = [0u8; 16];
        for _ in 0..2 {
            assert_eq!(lane.read(&mut buffer).await.unwrap(), 2);
        }
    }

    /// The handshake waits for a person pressing Confirm: no bound there,
    /// however many frames have come.
    #[tokio::test]
    async fn the_handshake_is_never_bounded() {
        let (_mux, lane, theirs) = lane_over(FakeClock::new());
        theirs.write(engine(1, b"f1")).await.unwrap();
        let mut buffer = [0u8; 16];
        lane.read(&mut buffer).await.unwrap();
        let (read, ()) =
            futures_util::future::join(lane.read(&mut buffer), after_a_moment(&theirs, b"f2"))
                .await;
        assert_eq!(read.expect("not bounded"), 2);
    }

    /// A new attempt starts with another handshake, so the bound stops.
    #[tokio::test]
    async fn a_new_attempt_is_not_bounded() {
        let (mux, lane, theirs) = lane_over(FakeClock::new());
        mux.begin_comparison();
        theirs.write(engine(1, b"f1")).await.unwrap();
        let mut buffer = [0u8; 16];
        lane.read(&mut buffer).await.unwrap();
        mux.new_attempt();
        let (read, ()) =
            futures_util::future::join(lane.read(&mut buffer), after_a_moment(&theirs, b"f2"))
                .await;
        assert_eq!(read.expect("the handshake again"), 2);
    }

    /// Frames for an attempt nobody is reading yet are held, but not past
    /// the bound: a peer that floods a future attempt's lane would
    /// otherwise grow this tab's memory until it died.
    #[tokio::test]
    async fn frames_nobody_reads_are_held_only_up_to_the_bound() {
        let mux = Mux::new(FakeChannel::default());
        let chunk = 16 * 1024;
        for _ in 0..=(MAX_QUEUED_BYTES / chunk) {
            let mut message = vec![ENGINE];
            message.extend_from_slice(&u32::MAX.to_be_bytes());
            message.extend_from_slice(&vec![0u8; chunk]);
            mux.channel.feed(message);
        }
        mux.channel.feed(control(b"behind the flood"));
        assert_eq!(mux.read_control().await, None);
        assert!(
            mux.closed().unwrap().contains("queued"),
            "{:?}",
            mux.closed()
        );
    }

    #[tokio::test]
    async fn a_message_on_no_known_lane_closes_the_channel() {
        let mux = Mux::new(FakeChannel::default());
        mux.channel.feed(vec![7, 1, 2, 3]);
        mux.channel.feed(control(b"never read"));
        assert_eq!(mux.read_control().await, None);
        assert!(mux.closed().unwrap().contains("no known lane"));
    }

    #[tokio::test]
    async fn the_engine_transport_rides_its_lane_and_leaves_room_for_the_header() {
        let mux = Mux::new(FakeChannel::default());
        let transport = engine_transport(mux.clone(), 1, PatientClock, Party::Initiator, 64);
        // 64 B is the peer's limit: the envelope may use 59 of it.
        let fits = vec![0u8; 59 - ENVELOPE_HEADER_BYTES];
        transport.send(Party::Respondent, fits).await.unwrap();
        let over = vec![0u8; 60 - ENVELOPE_HEADER_BYTES];
        let refused = transport
            .send(Party::Respondent, over)
            .await
            .expect_err("one byte over once the lane header is counted");
        assert!(refused.to_string().contains("message limit"), "{refused}");
        let written = mux.channel.written();
        assert_eq!(written.len(), 1);
        assert_eq!(written[0].len(), 64, "the lane header filled the rest");
        assert_eq!(&written[0][..LANE_HEADER_BYTES], &[ENGINE, 0, 0, 0, 1]);
    }
}
