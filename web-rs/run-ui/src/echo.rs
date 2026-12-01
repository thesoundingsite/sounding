//! The echo before the result (decided 2026-11-27): the Computing screen
//! plays the logo's ping (styles.css), and when the result is in, the page
//! holds it back while the echo comes home — the rest of the introduction,
//! then [`ECHO_MS`] — before showing it. The result itself is never
//! changed or delayed in the run; only its showing waits. Nobody who asks
//! for reduced motion waits: their logo is still, so the result shows at
//! once.

use leptos::prelude::*;
use sounding_web_run::screen::RunScreen;

/// How long the Computing logo's introduction runs (styles.css: the lower
/// bowl draws, the ping leaves, the upper bowl swings up). The echo waits
/// for it to finish.
pub const INTRO_MS: u64 = 1150;

/// How long the echo runs (styles.css, `logo-arrived`): the top arcs light,
/// the top dot pulses and its waves spread.
pub const ECHO_MS: u64 = 1000;

/// Whether moving from what is shown to what the run now says waits for the
/// echo: only a result arriving on the Computing screen does.
pub fn holds_for_echo(shown: &RunScreen, next: &RunScreen) -> bool {
    matches!(shown, RunScreen::Computing) && matches!(next, RunScreen::Result { .. })
}

/// How long the echo waits once the result is in, given how long the
/// Computing screen has been showing: whatever is left of the introduction.
pub fn wait_before_echo(computing_for_ms: f64) -> u64 {
    let shown = if computing_for_ms > 0.0 {
        computing_for_ms as u64
    } else {
        0
    };
    INTRO_MS.saturating_sub(shown)
}

/// The screen to show, and whether the echo is playing, over the screen the
/// run last emitted. `run_of` finds the run's own screen inside the page's
/// (the paid session's `Screen::Run`, the free page's `FreeScreen::Run`).
/// When a result arrives on the Computing screen, the shown screen stays
/// on Computing for [`wait_before_echo`], then plays the echo for
/// [`ECHO_MS`], then takes whatever the run says by then; anything else
/// shows at once. Outside a browser (the render tests) it is the run's
/// screen unchanged.
pub fn hold_for_echo<S>(
    source: RwSignal<S>,
    run_of: fn(&S) -> Option<&RunScreen>,
) -> (Signal<S>, Signal<bool>)
where
    S: Clone + Send + Sync + 'static,
{
    #[cfg(target_arch = "wasm32")]
    {
        browser::hold(source, run_of)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = run_of;
        (source.into(), Signal::stored(false))
    }
}

#[cfg(target_arch = "wasm32")]
mod browser {
    use super::{ECHO_MS, holds_for_echo, wait_before_echo};
    use leptos::prelude::*;
    use sounding_web_run::screen::RunScreen;
    use std::time::Duration;

    fn motion_allowed() -> bool {
        window()
            .match_media("(prefers-reduced-motion: reduce)")
            .ok()
            .flatten()
            .is_none_or(|query| !query.matches())
    }

    pub(super) fn hold<S>(
        source: RwSignal<S>,
        run_of: fn(&S) -> Option<&RunScreen>,
    ) -> (Signal<S>, Signal<bool>)
    where
        S: Clone + Send + Sync + 'static,
    {
        let shown = RwSignal::new(source.get_untracked());
        let arrived = RwSignal::new(false);
        // when the Computing screen first showed, and whether a result is
        // being held back now
        let since = StoredValue::new(None::<f64>);
        let holding = StoredValue::new(false);
        Effect::new(move |_| {
            let next = source.get();
            let now = js_sys::Date::now();
            let next_run = run_of(&next);
            if holding.get_value()
                && next_run.is_some_and(|r| matches!(r, RunScreen::Result { .. }))
            {
                // already holding a result: the hold's end shows the latest
                return;
            }
            let hold = motion_allowed()
                && shown.with_untracked(|current| {
                    run_of(current)
                        .zip(next_run)
                        .is_some_and(|(current, next)| holds_for_echo(current, next))
                });
            if hold {
                holding.set_value(true);
                let computing_for = since.get_value().map_or(0.0, |start| now - start);
                let before = wait_before_echo(computing_for);
                // try_*: the page may have moved on (and disposed these)
                // before the timers fire
                set_timeout(
                    move || {
                        arrived.try_set(true);
                    },
                    Duration::from_millis(before),
                );
                set_timeout(
                    move || {
                        holding.try_set_value(false);
                        arrived.try_set(false);
                        if let Some(latest) = source.try_get_untracked() {
                            shown.try_set(latest);
                        }
                    },
                    Duration::from_millis(before + ECHO_MS),
                );
                return;
            }
            holding.set_value(false);
            arrived.set(false);
            if next_run.is_some_and(|r| matches!(r, RunScreen::Computing)) {
                if since.get_value().is_none() {
                    since.set_value(Some(now));
                }
            } else {
                since.set_value(None);
            }
            shown.set(next);
        });
        (shown.into(), arrived.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sounding_protocol_core::Role;

    #[test]
    fn only_a_result_arriving_on_the_computing_screen_waits_for_the_echo() {
        let result = RunScreen::Result {
            deal_possible: false,
            sas: None,
        };
        assert!(holds_for_echo(&RunScreen::Computing, &result));
        for next in [
            RunScreen::Deviation,
            RunScreen::CodeLocked,
            RunScreen::OutOfDate,
            RunScreen::Computing,
        ] {
            assert!(!holds_for_echo(&RunScreen::Computing, &next), "{next:?}");
        }
        for shown in [
            RunScreen::ConfirmEntry,
            RunScreen::BoundEntry {
                role: Role::Ceiling,
                retried: false,
            },
            result.clone(),
        ] {
            assert!(!holds_for_echo(&shown, &result), "{shown:?}");
        }
    }

    #[test]
    fn the_echo_waits_out_whatever_is_left_of_the_introduction() {
        assert_eq!(wait_before_echo(0.0), INTRO_MS);
        assert_eq!(wait_before_echo(-5.0), INTRO_MS);
        assert_eq!(wait_before_echo(400.0), INTRO_MS - 400);
        assert_eq!(wait_before_echo(INTRO_MS as f64), 0);
        assert_eq!(wait_before_echo(60_000.0), 0);
    }

    /// styles.css times the logo to these constants; its comments name them
    /// so a change to one side finds the other.
    #[test]
    fn the_stylesheet_names_the_same_timings() {
        let css = include_str!("../../../web/src/styles.css");
        for needle in [
            format!("INTRO_MS ({INTRO_MS} ms)"),
            format!("ECHO_MS ({ECHO_MS} ms)"),
        ] {
            assert!(css.contains(&needle), "styles.css lacks {needle}");
        }
    }
}
