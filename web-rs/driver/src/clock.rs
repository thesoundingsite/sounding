//! The driver's clock. A browser has no tokio reactor, so the browser
//! seams and the session above them read time through this trait.
//! Monotonic milliseconds — `Performance.now()`'s unit — never wall time:
//! only differences mean anything.
//!
//! Sleeping lives on the same trait as reading, because the driver's
//! deadlines need both halves from one source: a bounded wait is a sleep
//! raced against an event, and the fake that scripts the race must be the
//! clock that timed it.

/// Monotonic time source; milliseconds since an arbitrary origin.
#[allow(async_fn_in_trait)]
pub trait Clock {
    fn now_ms(&self) -> f64;

    /// Resolves after `ms` milliseconds of this clock's time — the
    /// primitive under every driver deadline. The wasm impl is a browser
    /// timer; the fake advances itself and resolves at once.
    async fn sleep_ms(&self, ms: f64);

    /// A stall bound: how long a read that should come at machine speed may
    /// wait. On a real clock exactly [`sleep_ms`](Clock::sleep_ms); kept
    /// apart so a test clock, whose sleeps resolve at once, can leave stall
    /// bounds out of tests that do not ask for them instead of failing every
    /// read that is not already queued.
    async fn stall_ms(&self, ms: f64) {
        self.sleep_ms(ms).await
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use super::Clock;

    /// `Performance.now()`, the browser's monotonic clock. `Clone` because
    /// callers hold their clocks by value — the session's `C: Clock + Clone`
    /// bound is met by this one, and the data-channel transport takes a
    /// copy for its write-stall bound.
    #[derive(Clone, Copy)]
    pub struct WebClock;

    impl Clock for WebClock {
        fn now_ms(&self) -> f64 {
            web_sys::window()
                .expect("the driver runs in a Window context")
                .performance()
                .expect("Performance is unconditionally available in one")
                .now()
        }

        async fn sleep_ms(&self, ms: f64) {
            // `setTimeout` takes whole milliseconds; rounding up keeps a
            // deadline a deadline (never early, a hair late at worst).
            gloo_timers::future::TimeoutFuture::new(ms.ceil() as u32).await;
        }
    }
}
#[cfg(target_arch = "wasm32")]
pub use web::WebClock;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fakes::FakeClock;

    #[test]
    fn fake_clock_measures_differences() {
        let clock = FakeClock::new();
        let start = clock.now_ms();
        clock.advance_ms(1500.0);
        assert_eq!(clock.now_ms() - start, 1500.0);
    }

    #[tokio::test]
    async fn fake_clock_sleep_advances_the_clock_it_reads() {
        let clock = FakeClock::new();
        clock.sleep_ms(250.0).await;
        assert_eq!(clock.now_ms(), 250.0);
    }
}
