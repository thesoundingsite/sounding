//! The browser transport driver: every browser API a client needs is fronted by
//! a narrow trait — web-sys implements it on wasm32, fakes implement it in
//! native tests — so every decision path is tested without a browser, and only
//! the thin impl layer needs a real one.
//!
//! Surface: the clock, the WebSocket the relay channel runs on, and the
//! WebRTC building blocks — the peer link with its data channel, and the
//! engine `Transport` over it — which no paid client drives; they are kept
//! for the free tier. The channel *semantics* (hello-first, the router,
//! reconnect) live above these seams, in the session crate.
//!
//! ## The Closure convention (frozen with the traits)
//!
//! Every web-sys event callback is a `wasm_bindgen::closure::Closure`, and
//! every impl in this crate handles them one way:
//!
//! 1. The impl struct **owns** each `Closure` in a named field for as long
//!    as its handler is registered; registering the handler and storing the
//!    closure happen together, in the constructor.
//! 2. `Closure::forget` is banned. A forgotten closure is a leak per call
//!    site, and a negotiation attempt builds a fresh peer connection every
//!    time (`docs/signaling.md` §5 rule 7), so the leak compounds for as long
//!    as a Sounding runs.
//! 3. Drop clears every handler slot (`set_on*(None)` /
//!    `remove_event_listener`) before the closures fall, so the browser can
//!    never call into a freed one.
//! 4. A callback body does exactly one thing: build the owned event and
//!    push it down the impl's `tokio::sync::mpsc` unbounded sender. No
//!    borrowing of driver state, no awaiting, no calling back into the
//!    trait surface — re-entrancy is how a callback meets a RefCell it
//!    already holds.

pub mod clock;
pub mod path;
pub mod peer;
pub mod socket;
pub mod transport;

// Also compiled, opt-in, for consumers' native tests: the session layer tests
// over these same doubles rather than growing twins of them. The feature gates
// test support only — no trait, no impl, nothing frozen moves with it.
#[cfg(any(test, feature = "fakes"))]
pub mod fakes;

/// What a driver-level failure says: a sentence for the caller, never a
/// structure to match on. The twin of the engine's `ChannelError`, and like
/// it, never fatal to anything — every failure here ends as an ordinary
/// relay verdict, which is where a client with no working WebRTC already is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriverError(pub String);

impl DriverError {
    pub fn of(context: &str, error: impl std::fmt::Display) -> DriverError {
        DriverError(format!("{context}: {error}"))
    }
}

impl std::fmt::Display for DriverError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}
