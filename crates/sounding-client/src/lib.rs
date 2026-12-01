//! The reusable non-browser Sounding client: software holding one side of a
//! real Sounding.
//!
//! Two surfaces live here, kept distinguishable on purpose:
//!
//! - **The client surface** — everything at the crate root: [`Config`], the
//!   TLS stack, [`create_and_settle`], [`play`], the URL builders, the error
//!   vocabulary. This is what any operator-run party programs against. Under
//!   it, [`native_client`] is the headless relay-channel client the e2e
//!   suites drive too — the engine over a WebSocket, no browser.
//! - **Demo glue** — the [`demo`] module: the exit-code contract the
//!   `house-demo` binary reports outcomes with. Nothing in it is needed to
//!   *be* a client; it is how the one-shot demo run talks to a shell.
//!
//! The binary stays named `house-demo` and the narrative below keeps saying
//! "house": the house — an operator-run counterparty — is the product
//! concept; the *library* is where that name would be too narrow.
//!
//! **There is no mint endpoint.** The house is an ordinary Initiator: it
//! creates a Sounding through the public API, settles the order with the
//! operator token, composes its invite URL with `sounding_protocol::fragment`
//! exactly as a creator's browser would, prints that URL to stdout, and then
//! plays its side — `confirm(code)`, `run(bound)` — like any party. relayd
//! gains no house-specific surface.
//!
//! **Its Bound and its code are a Bound and a code.** They exist in this
//! process's own configuration and memory, in the URL it prints, and nowhere
//! else: never logged, never stored, never transmitted outside the process
//! (the code rides the printed URL's fragment, which browsers never send to
//! any server; the Bound rides only the 2PC). [`Config`]'s `Debug` redacts
//! both. House URLs are distributed only out-of-product — stdout to the
//! operator, who shares them from non-product domains with trust-this-URL
//! instructions.
//!
//! One-shot per run: one Sounding, one URL, wait for the
//! counterparty, report the outcome, exit — nonzero on expiry or abandonment.
//! [`create_and_settle`] is the first half; [`play`] is the second.
//!
//! **The wasm32 fence.** With `--no-default-features` this crate compiles
//! for `wasm32-unknown-unknown`: the default-on `native` feature carries the
//! transports, the TLS stack, and everything else with I/O in it, and the
//! shared remainder, [`peer`], stays inside tokio's wasm-supported
//! subset (`sync`, `macros`; no `net`, no `time`, no clock). The canary line in
//! `nix/ci.sh` enforces this.

// The I/O half needs the native transports; `peer` — the peer vocabulary,
// no I/O and no clock in it — is the shared layer every target gets,
// wasm32 included (kept honest by nix/ci.sh's wasm canary).
#[cfg(feature = "native")]
pub mod native_client;
pub use sounding_peer as peer;
#[cfg(feature = "native")]
pub mod rtc;

// The native client surface, one fence for all of it; the glob re-export is
// what keeps every `crate::…` path the bin, the e2e suites, and consumers
// use resolving at the root.
#[cfg(feature = "native")]
mod client;
#[cfg(feature = "native")]
pub use client::*;
