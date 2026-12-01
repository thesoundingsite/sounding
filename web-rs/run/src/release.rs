//! Each side's guard against a second comparison, as the sessions use
//! it: the guard itself is the core's ([`sounding_core::release`]), shared
//! with the native client. Every session checks [`ReleaseGuard::released`]
//! before it lets an attempt start, beside the lockout's hard lock, and
//! passes the guard to the run step, which hands it to the engine. The paid
//! browser session persists it through its lockout store
//! ([`crate::lockout_store::seeded_release`]).

pub use sounding_core::ReleaseGuard;
