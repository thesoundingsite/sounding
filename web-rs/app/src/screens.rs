//! The relay's own session screen with no place on another pipe: the
//! lobby. The run's screens are `sounding-web-run-ui`'s.

use leptos::prelude::*;
use sounding_web_run_ui::invite_link::InviteLinkBox;
use sounding_web_run_ui::screens::StatusLine;

use crate::countdown::CountdownLine;

/// The waiting room: peer presence and the expiry countdown, and — for the
/// Initiator, who has a link to pass on — the invite link again, since the
/// link page is behind them and the person they are waiting on may not have
/// it.
#[component]
pub fn Lobby(
    peer_present: bool,
    expires_in_seconds: Signal<Option<u64>>,
    #[prop(optional_no_strip)] invite_url: Option<String>,
) -> impl IntoView {
    let line = if peer_present {
        crate::copy::lobby::both_connected()
    } else {
        crate::copy::lobby::waiting_for_peer()
    };
    view! {
        <StatusLine text=line />
        <CountdownLine anchor=expires_in_seconds line=|remaining| crate::copy::lobby::expires_in(remaining) />
        {invite_url.map(|invite_url| view! { <InviteLinkBox invite_url=invite_url /> })}
    }
}
