//! The app shell: the stage machine (consent → session), the Screen-stream
//! rendering, and — on wasm only — the wiring that starts the interactive
//! driver against the real browser seams. Components stay I/O-free; the
//! render tests drive [`SessionView`] and the consent components with
//! scripted states.

use crate::screens::Lobby;
use leptos::prelude::*;
use sounding_protocol::{PRIVACY_PATH, Party, SECURITY_PATH};
use sounding_web_run_ui::echo::hold_for_echo;
use sounding_web_run_ui::screens::{
    OutcomeScreen, RunContext, ScreenHeading, StatusLine, run_view,
};
use sounding_web_session::interactive::InputSender;
use sounding_web_session::screen::{RunScreen, Screen};

/// The incomplete-invite screen — no invite, nothing else to do.
#[component]
pub fn IncompleteInvite() -> impl IntoView {
    view! {
        <ScreenHeading>{crate::copy::respondent_app::incomplete_title()}</ScreenHeading>
        <p class="hint">{crate::copy::respondent_app::incomplete_hint()}</p>
    }
}

/// Renders whichever [`Screen`] the interactive driver last emitted, kind for
/// kind. The check-words box lives here (the code is input, not state — the
/// driver receives its contents with each press), pre-filled from the invite
/// or empty in spoken mode.
#[component]
pub fn SessionView(
    screen: RwSignal<Screen>,
    /// The box's starting contents; non-empty means the link carried the
    /// code.
    initial_code: String,
    /// Which party this side is: it forks the confirm-entry hint and the
    /// words of the PARTIAL and withheld screens; every other screen is
    /// party-blind.
    party: Party,
    sender: InputSender,
    /// The composed invite link, the Initiator's alone: the lobby
    /// offers it again.
    #[prop(optional_no_strip)]
    invite_url: Option<String>,
) -> impl IntoView {
    let code = RwSignal::new(initial_code.clone());
    // A result arriving on the Computing screen waits for the logo's echo.
    let (shown, echo) = hold_for_echo(screen, |screen| match screen {
        Screen::Run(run) => Some(run),
        _ => None,
    });
    let from_link = !initial_code.is_empty();
    // The lobby's countdown anchor tracks every fresh Welcome.
    let lobby_expiry = Signal::derive(move || match screen.get() {
        Screen::Lobby {
            expires_in_seconds, ..
        } => expires_in_seconds,
        _ => None,
    });
    let confirm = {
        let sender = sender.clone();
        Callback::new(move |contents: String| sender.confirm_code(&contents))
    };
    let retry = {
        let sender = sender.clone();
        Callback::new(move |contents: String| sender.retry_code(&contents))
    };
    let submit = Callback::new(move |bound: u64| sender.submit_bound(bound));
    let run_context = RunContext {
        code,
        from_link,
        party,
        on_confirm: confirm,
        on_retry: retry,
        on_submit: submit,
        restart_href: "/",
        receipt: paid_receipt,
        echo,
    };

    view! {
        {move || match shown.get() {
            Screen::Connecting => {
                view! { <StatusLine text=crate::copy::status::connecting() /> }.into_any()
            }
            Screen::Reconnecting => {
                view! { <StatusLine text=crate::copy::status::reconnecting() /> }.into_any()
            }
            Screen::Lobby { peer_present, .. } => view! {
                <Lobby
                    peer_present=peer_present
                    expires_in_seconds=lobby_expiry
                    invite_url=invite_url.clone()
                />
            }
            .into_any(),
            Screen::Run(run) => run_view(run, run_context),
            // PARTIAL, or this side refused a second comparison after
            // releasing (`sounding_web_run::release`). For the Respondent the
            // same words: the creator may have the answer. The Initiator's
            // depend on whether its last frame went, which the session has
            // already decided: PARTIAL after a release arrives as Withheld
            // (`compute_screen`, `docs/protocol.md` §7).
            shown_now @ (Screen::Partial | Screen::Withheld) => {
                let (title, hint) = match (party, &shown_now) {
                    (Party::Initiator, Screen::Partial) => (
                        crate::copy::outcomes::partial_initiator_title(),
                        crate::copy::outcomes::partial_initiator_hint(),
                    ),
                    (Party::Initiator, _) => (
                        crate::copy::outcomes::withheld_initiator_title(),
                        crate::copy::outcomes::withheld_initiator_hint(),
                    ),
                    (Party::Respondent, _) => (
                        crate::copy::outcomes::partial_title(),
                        crate::copy::outcomes::partial_hint(),
                    ),
                };
                view! { <OutcomeScreen title=title hint=hint /> }.into_any()
            }
            Screen::EndedAfterRelease => view! {
                <OutcomeScreen
                    title=crate::copy::outcomes::ended_after_release_title()
                    hint=crate::copy::outcomes::ended_after_release_hint()
                />
            }
            .into_any(),
            Screen::Expired => view! {
                <OutcomeScreen
                    title=crate::copy::outcomes::expired_title()
                    hint=crate::copy::outcomes::expired_hint()
                />
            }
            .into_any(),
            Screen::Abandoned => view! {
                <OutcomeScreen
                    title=crate::copy::outcomes::abandoned_title()
                    hint=crate::copy::outcomes::abandoned_hint()
                />
            }
            .into_any(),
            Screen::Cancelled => view! {
                <OutcomeScreen
                    title=crate::copy::outcomes::cancelled_title()
                    hint=crate::copy::outcomes::cancelled_hint()
                />
            }
            .into_any(),
            Screen::Error => view! {
                <OutcomeScreen
                    title=crate::copy::outcomes::fatal_title()
                    hint=crate::copy::outcomes::fatal_hint()
                />
            }
            .into_any(),
        }}
    }
}

/// The receipts under a paid result: what the server keeps, and the
/// links that explain it.
fn paid_receipt() -> AnyView {
    view! {
        {crate::copy::result::retention()} " " <a href=PRIVACY_PATH>{crate::copy::links::what_we_store()}</a>
        {crate::copy::format::list_separator()}
        <a href=SECURITY_PATH>{crate::copy::links::how_this_works()}</a>
    }
    .into_any()
}

/// The drawer is visible on exactly the screens where the
/// interesting frames flow — `confirm-waiting`, `bound-entry` (which
/// carries the Role by construction), `computing`, `result`.
pub fn trace_visible(screen: &Screen) -> bool {
    matches!(
        screen,
        Screen::Run(RunScreen::ConfirmWaiting)
            | Screen::Run(RunScreen::BoundEntry { .. })
            | Screen::Run(RunScreen::Computing)
            | Screen::Run(RunScreen::Result { .. })
    )
}

/// A [`SessionView`] over a driver that will never emit: the render
/// tests' entry, and nothing else. The sender's receiver is dropped, so
/// gate presses go nowhere.
pub fn detached_session_view(
    screen: Screen,
    initial_code: String,
    party: Party,
    invite_url: Option<String>,
) -> impl IntoView {
    let (sender, _receiver) = sounding_web_session::interactive::session_inputs();
    view! {
        <SessionView
            screen=RwSignal::new(screen)
            initial_code=initial_code
            party=party
            sender=sender
            invite_url=invite_url
        />
    }
}

#[cfg(target_arch = "wasm32")]
pub use web::{App, SessionMount};

#[cfg(target_arch = "wasm32")]
mod web {
    //! The wasm-only wiring: location → invite, the consent fetch, and
    //! the interactive driver over the real seams — the relay socket,
    //! the sessionStorage lockout store, and the REST seam.

    use std::rc::Rc;

    use leptos::prelude::*;
    use leptos::task::spawn_local;
    use sounding_protocol::{Party, Role, ws_path};
    use sounding_web_driver::clock::WebClock;
    use sounding_web_driver::socket::WebWsSocket;
    use sounding_web_run::ChannelError;
    use sounding_web_run::trace::TraceBus;
    use sounding_web_session::interactive::{InteractiveParams, run_session, session_inputs};
    use sounding_web_session::screen::Screen;
    use sounding_web_session::trace::TracedSocket;

    use super::{IncompleteInvite, SessionView, trace_visible};
    use crate::api::{HttpApi, JoinApi};
    use crate::consent::{ConsentScreen, ConsentState, load_consent};
    use crate::invite::{Invite, parse_invite};
    use crate::lockout_store::SessionLockoutStore;
    use sounding_web_run_ui::drawer::{PipeWords, ProtocolTrace, TraceDrawerState};
    use sounding_web_run_ui::screens::{LiveRegion, LiveRegionView};

    /// The invite from the real location: `/s/<id>` + the fragment,
    /// which never reaches a server.
    fn invite_from_location() -> Option<Invite> {
        let location = window().location();
        let pathname = location.pathname().unwrap_or_default();
        let hash = location.hash().unwrap_or_default();
        parse_invite(&pathname, hash.strip_prefix('#').unwrap_or(&hash))
    }

    /// The WebSocket origin the relay channel rides.
    fn ws_base() -> String {
        let location = window().location();
        let proto = if location.protocol().as_deref() == Ok("https:") {
            "wss:"
        } else {
            "ws:"
        };
        let host = location.host().unwrap_or_default();
        // The dev story's one seam: trunk (:8081) proxies REST but cannot
        // also proxy WebSockets on the same prefix, so the sockets go to
        // relayd directly. The packaged product is served by relayd itself
        // and stays same-origin.
        let host = if host.ends_with(":8081") {
            "127.0.0.1:8080".to_string()
        } else {
            host
        };
        format!("{proto}//{host}")
    }

    fn websocket_url(sounding_id: &str) -> String {
        format!("{}{}", ws_base(), ws_path(sounding_id))
    }

    /// Start the interactive driver against the browser seams; the returned
    /// sender is the page's half of the gates. The bus is the drawer's feed:
    /// the relay socket is wrapped for the control tap, and the driver carries
    /// the bus to the pipe decorator and the engine observer. Party-agnostic,
    /// like `run_session` itself: the Respondent hands the join secret, the
    /// Initiator the creator key (the same parameter, different
    /// capability).
    fn start_session(
        sounding_id: &str,
        token: &str,
        party: Party,
        expected_role: Option<Role>,
        screen: RwSignal<Screen>,
        bus: Rc<TraceBus>,
    ) -> sounding_web_session::interactive::InputSender {
        let (sender, mut inputs) = session_inputs();
        let params = InteractiveParams {
            sounding_id: sounding_id.to_string(),
            token: token.to_string(),
            party,
            expected_role,
        };
        spawn_local(async move {
            let url = websocket_url(&params.sounding_id);
            let factory = {
                let bus = Rc::clone(&bus);
                move || {
                    WebWsSocket::open(&url)
                        .map(|socket| TracedSocket::new(socket, Rc::clone(&bus)))
                        .map_err(|e| ChannelError::of("relay socket", e))
                }
            };
            // The driver runs until the session is over; the final screen
            // stays up.
            let _outcome = run_session(
                factory,
                WebClock,
                &SessionLockoutStore,
                &params,
                &mut inputs,
                &|s| screen.set(s),
                Some(Rc::clone(&bus)),
            )
            .await;
        });
        sender
    }

    /// One live session over the browser seams, either party: screen
    /// signal, trace bus and drawer state assembled
    /// around the interactive driver — the accepted-Respondent branch
    /// and the Initiator's session stage share this mount whole.
    #[component]
    pub fn SessionMount(
        sounding_id: String,
        token: String,
        party: Party,
        /// The box's starting contents: the fragment's code
        /// for the Respondent, the created code for the Initiator;
        /// spoken-mode typing happens at step 1 either way.
        initial_code: String,
        /// The composed invite link — the Initiator's, for the lobby.
        #[prop(optional_no_strip)]
        invite_url: Option<String>,
        /// The role the Initiator chose on the create form, which the
        /// session holds the relay to; absent for the Respondent, who
        /// learns its role from the relay.
        #[prop(optional_no_strip)]
        expected_role: Option<Role>,
    ) -> impl IntoView {
        let screen = RwSignal::new(Screen::Connecting);
        // One bus per session. The listener mirrors each push into a
        // signal — the shell's render nudge. Weak, so the bus does not
        // hold itself alive through its own listener.
        let bus = Rc::new(TraceBus::new(|| {
            window().performance().map(|p| p.now()).unwrap_or(0.0)
        }));
        let records = RwSignal::new(Vec::new());
        {
            let weak = Rc::downgrade(&bus);
            bus.set_listener(move || {
                if let Some(bus) = weak.upgrade() {
                    records.set(bus.snapshot());
                }
            });
        }
        // The drawer's state lives here, beside the screen
        // switch, so opening it on bound-entry keeps it open through
        // computing and result.
        let drawer = TraceDrawerState::new();
        let sender = start_session(
            &sounding_id,
            &token,
            party,
            expected_role,
            screen,
            Rc::clone(&bus),
        );
        view! {
            <SessionView
                screen=screen
                initial_code=initial_code
                party=party
                sender=sender
                invite_url=invite_url
            />
            {move || {
                trace_visible(&screen.get()).then(|| view! {
                    <ProtocolTrace words=PipeWords::relay()
                        records=records.into()
                        state=drawer
                    />
                })
            }}
        }
    }

    /// The whole Respondent flow: the incomplete
    /// screen, or consent → session — under the shell's one live region.
    #[component]
    pub fn App() -> impl IntoView {
        let Some(invite) = invite_from_location() else {
            return view! { <IncompleteInvite /> }.into_any();
        };
        LiveRegion::provide();

        let consent = RwSignal::new(ConsentState::Loading);
        let declining = RwSignal::new(false);
        let accepted = RwSignal::new(false);

        // The consent read binds no slot; its two failure hints
        // are the approved ones. Once at mount, and again from
        // the network error's retry.
        let load = {
            let invite = invite.clone();
            move || {
                let invite = invite.clone();
                consent.set(ConsentState::Loading);
                spawn_local(async move {
                    consent.set(
                        load_consent(&HttpApi, &invite.sounding_id, &invite.join_secret).await,
                    );
                });
            }
        };
        load();
        let on_retry = Callback::new(move |()| load());

        let on_accept = Callback::new(move |()| accepted.set(true));
        let on_decline = {
            let invite = invite.clone();
            Callback::new(move |()| {
                if declining.get_untracked() {
                    return;
                }
                declining.set(true);
                let invite = invite.clone();
                // The Abandoned screen lands whatever the call
                // returned — declining must not strand the human.
                spawn_local(async move {
                    HttpApi
                        .decline(&invite.sounding_id, &invite.join_secret)
                        .await;
                    consent.set(ConsentState::Declined);
                });
            })
        };

        let session_invite = invite.clone();
        (view! {
            {move || {
                if accepted.get() {
                    view! {
                        <SessionMount
                            sounding_id=session_invite.sounding_id.clone()
                            token=session_invite.join_secret.clone()
                            party=Party::Respondent
                            initial_code=session_invite.code.clone()
                        />
                    }
                    .into_any()
                } else {
                    view! {
                        <ConsentScreen
                            state=consent.get()
                            declining=declining.into()
                            on_accept=on_accept
                            on_decline=on_decline
                            on_retry=on_retry
                        />
                    }
                    .into_any()
                }
            }}
            <LiveRegionView />
        })
        .into_any()
    }
}
