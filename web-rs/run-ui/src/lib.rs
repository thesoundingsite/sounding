//! The run's screens as Leptos components, whoever carries the pipe. The paid
//! session and the free page both render [`run_view`](screens::run_view) over
//! the run crate's `RunScreen`; each wraps it with its own pipe's screens.
//!
//! [`format`](mod@format) and [`bound`] are the pure display and validation
//! helpers; [`invite_link`] is the link as a thing a person passes on.

pub mod bound;
pub mod create;
pub mod drawer;
pub mod echo;
pub mod format;
pub mod invite_link;
pub mod screens;
pub mod trace_view;
