//! A frame pipe whose reads are bounded once the comparison is under way.
//!
//! A peer that goes quiet in the middle of the 2PC (a frozen tab, a dropped
//! process, or a relay holding frames back) would otherwise leave this side
//! on "Computing" for ever, and a native house client pinned. The wait for
//! the other side's *first* frame of the run stays unbounded, because it
//! arrives only once that person has typed their number; from then on the
//! exchange runs at machine speed, and a read that waits longer than
//! [`FRAME_STALL_BOUND_MS`] ends the attempt as a dead connection. The free
//! page's mux keeps the same rule with the same bound.

use std::cell::Cell;

use futures_util::future::{Either, select};
use sounding_core::Transport;
use sounding_protocol_core::Party;
use sounding_web_driver::clock::Clock;

use crate::ChannelError;

/// How long a comparison under way may go without a frame from the other
/// side. An estimate with room in it: a whole comparison takes well under a
/// second natively, and a slow phone's wasm has not been measured.
pub const FRAME_STALL_BOUND_MS: f64 = 60_000.0;

/// `inner`, with every receive after the first bounded by
/// [`FRAME_STALL_BOUND_MS`] of `clock`'s [`Clock::stall_ms`].
pub struct StallBounded<'a, T: Transport, C: Clock> {
    inner: &'a T,
    clock: &'a C,
    /// The other side's first frame has arrived: it has submitted.
    heard: Cell<bool>,
}

impl<'a, T: Transport, C: Clock> StallBounded<'a, T, C> {
    pub fn new(inner: &'a T, clock: &'a C) -> Self {
        StallBounded {
            inner,
            clock,
            heard: Cell::new(false),
        }
    }
}

impl<T: Transport, C: Clock> Transport for StallBounded<'_, T, C>
where
    T::Error: std::fmt::Display,
{
    type Error = ChannelError;

    async fn send(&self, to: Party, frame: Vec<u8>) -> Result<(), ChannelError> {
        self.inner
            .send(to, frame)
            .await
            .map_err(|e| ChannelError(e.to_string()))
    }

    async fn recv(&self, from: Party) -> Result<Vec<u8>, ChannelError> {
        if !self.heard.get() {
            let frame = self
                .inner
                .recv(from)
                .await
                .map_err(|e| ChannelError(e.to_string()))?;
            self.heard.set(true);
            return Ok(frame);
        }
        // `select` polls the read first: a frame already here is no stall.
        let next = std::pin::pin!(self.inner.recv(from));
        let stall = std::pin::pin!(self.clock.stall_ms(FRAME_STALL_BOUND_MS));
        match select(next, stall).await {
            Either::Left((frame, _)) => frame.map_err(|e| ChannelError(e.to_string())),
            Either::Right(((), _)) => Err(ChannelError(format!(
                "the other side sent nothing for {}s during the comparison",
                (FRAME_STALL_BOUND_MS / 1000.0) as u64
            ))),
        }
    }
}
