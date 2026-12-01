//! A paired in-memory data channel for tests: end A's writes are end B's
//! reads. Unlike the driver's `FakeChannel`, a read waits for the other
//! end instead of answering "gone" at once, so two parties can run
//! concurrently; it answers `Ok(0)` once the other end is dropped.

use std::cell::RefCell;

use sounding_web_driver::DriverError;
use sounding_web_driver::peer::Messages;
use tokio::sync::mpsc;

pub struct ChannelEnd {
    out: mpsc::UnboundedSender<Vec<u8>>,
    inbound: RefCell<mpsc::UnboundedReceiver<Vec<u8>>>,
}

/// Two connected ends.
pub fn channel_pair() -> (ChannelEnd, ChannelEnd) {
    let (a_out, b_in) = mpsc::unbounded_channel();
    let (b_out, a_in) = mpsc::unbounded_channel();
    (
        ChannelEnd {
            out: a_out,
            inbound: RefCell::new(a_in),
        },
        ChannelEnd {
            out: b_out,
            inbound: RefCell::new(b_in),
        },
    )
}

impl Messages for ChannelEnd {
    async fn write(&self, message: Vec<u8>) -> Result<(), DriverError> {
        self.out
            .send(message)
            .map_err(|_| DriverError("the paired end is gone".into()))
    }

    // Holding the borrow across the await is sound here: the mux's read
    // lock admits one reader at a time, so nothing else borrows `inbound`
    // while a read waits.
    #[allow(clippy::await_holding_refcell_ref)]
    async fn read(&self, buffer: &mut [u8]) -> Result<usize, DriverError> {
        match self.inbound.borrow_mut().recv().await {
            Some(message) => {
                buffer[..message.len()].copy_from_slice(&message);
                Ok(message.len())
            }
            None => Ok(0),
        }
    }
}
