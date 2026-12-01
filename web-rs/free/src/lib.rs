//! The free tier's run (`docs/free-tier.md`): a Sounding between two browsers
//! with no server of ours. A public DERP server carries the sealed offer and
//! answer; a WebRTC data channel carries everything after; the confirm and run
//! steps are the same ones paid uses (`sounding-web-run`).
//!
//! What lives here, each natively tested: the [`mux`] that splits the one
//! data channel into the engine's lane and a control lane, and the
//! [`run`]: the control protocol, the joiner's guards and [`run::FreeLink`],
//! the free tier's `RunLink`; the [`signal`]ing seam, and its [`derp`] room
//! over one DERP server; [`pairing`], from a link to an open channel; and the [`session`] driver
//! a page renders.

pub mod derp;
pub mod derpmap;
mod hex;
pub mod mux;
pub mod pairing;
pub mod report;
pub mod run;
pub mod session;
pub mod signal;

#[cfg(test)]
mod test_channel;
