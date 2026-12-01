//! The countdown line and its two render sites. The anchor — remaining
//! seconds as of a moment — always comes from the server; this component only
//! interpolates locally between anchors so the number doesn't sit frozen, and
//! it re-anchors whenever a fresh server value arrives. Nothing here ever
//! computes the deadline from the client clock.

use leptos::prelude::*;

use sounding_web_run_ui::format::format_countdown;

/// Client milliseconds, for elapsed-time interpolation only (never the
/// deadline). On the server-rendered test path there is no clock and no
/// interval; the anchor renders as-is.
fn now_ms() -> f64 {
    #[cfg(target_arch = "wasm32")]
    {
        js_sys::Date::now()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        0.0
    }
}

/// One countdown line (`p.hint.countdown`), or nothing while no anchor
/// is known. `line` wraps the formatted remainder in its site's copy
/// (consent vs lobby).
#[component]
pub fn CountdownLine(
    /// The latest server-reported remaining seconds.
    anchor: Signal<Option<u64>>,
    /// The copy line around the formatted countdown.
    line: fn(&str) -> String,
) -> impl IntoView {
    // Re-anchor on every fresh server value: remember when this
    // anchor arrived, tick once a second, and render the difference.
    let anchored_at = Memo::new(move |_| {
        anchor.track();
        now_ms()
    });
    let elapsed = RwSignal::new(0u64);
    // A fresh anchor restarts the interpolation at once — not at the
    // next tick: re-anchoring and re-rendering happen in the same update.
    Effect::new(move |_| {
        anchor.track();
        elapsed.set(0);
    });
    #[cfg(target_arch = "wasm32")]
    {
        // The interval reads the memo plainly: on_cleanup below clears it
        // before the owner disposes its nodes, so no tick outlives them.
        let handle = leptos::leptos_dom::helpers::set_interval_with_handle(
            move || {
                elapsed.set(((now_ms() - anchored_at.get_untracked()) / 1000.0).max(0.0) as u64);
            },
            std::time::Duration::from_secs(1),
        )
        .ok();
        on_cleanup(move || {
            if let Some(handle) = handle {
                handle.clear();
            }
        });
    }
    view! {
        {move || {
            anchor.get().map(|remaining_at_anchor| {
                // A fresh anchor resets the interpolation (the Memo's
                // track), clamped at zero.
                anchored_at.track();
                let remaining = remaining_at_anchor.saturating_sub(elapsed.get());
                view! { <p class="hint countdown">{line(&format_countdown(remaining))}</p> }
            })
        }}
    }
}
