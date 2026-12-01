//! The screen-reader flow, rendered: every screen under the ssr feature,
//! checked for the one heading a screen reader lands on, the one live region
//! the shell keeps, and the names and states the assistive tree needs. Same
//! posture as `render.rs`: no browser, the approved copy, the shipped markup.
//! The focus call itself and the clipboard are browser affordances the wasm
//! build alone performs; what is testable natively is that every screen renders
//! exactly one focus target and that the announcements land in the region's
//! signal.
#![cfg(feature = "ssr")]

use leptos::prelude::*;
use sounding_protocol::{Party, Role, Sas, SessionInfo, SoundingState, TranscriptHash};
use sounding_web_app::app::detached_session_view;
use sounding_web_app::consent::{ConsentScreen, ConsentState};
use sounding_web_app::initiator::detached_initiator_view;
use sounding_web_app::stage::Stage;
use sounding_web_session::screen::{RunScreen, Screen};

/// Leptos escapes text nodes; expected strings must be escaped the same
/// way before searching the rendered HTML.
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn session_html(screen: Screen, initial_code: &str, party: Party) -> String {
    session_html_with_invite(screen, initial_code, party, None)
}

fn session_html_with_invite(
    screen: Screen,
    initial_code: &str,
    party: Party,
    invite_url: Option<&str>,
) -> String {
    let code = initial_code.to_string();
    let invite_url = invite_url.map(str::to_string);
    (move || detached_session_view(screen.clone(), code.clone(), party, invite_url.clone()))
        .to_html()
}

fn stage_html(stage: Stage) -> String {
    (move || detached_initiator_view(stage.clone(), None, None)).to_html()
}

fn consent_html(state: ConsentState) -> String {
    (move || {
        view! {
            <ConsentScreen
                state=state.clone()
                declining=Signal::derive(|| false)
                on_accept=Callback::new(|()| {})
                on_decline=Callback::new(|()| {})
                on_retry=Callback::new(|()| {})
            />
        }
    })
    .to_html()
}

fn info(state: SoundingState) -> SessionInfo {
    SessionInfo {
        sounding_id: "snd_1".into(),
        state,
        party: Party::Respondent,
        role: Role::Ceiling,
        expires_at: "2026-08-29T12:00:00Z".into(),
        expires_in_seconds: 245,
        attempt: 1,
    }
}

fn response(state: SoundingState) -> sounding_protocol::CreateSoundingResponse {
    sounding_protocol::CreateSoundingResponse {
        sounding_id: "snd-1".into(),
        creator_key: "creator-key".into(),
        join_secret: "S3cretT0ken".into(),
        join_url: "https://example.test/s/snd-1".into(),
        state,
    }
}

fn sas() -> Sas {
    Sas::for_result(&TranscriptHash::from_bytes([7u8; 32]))
}

/// The join walk in the driver's order — connecting, the lobby before
/// and after the peer arrives, confirm-entry, confirm-waiting,
/// bound-entry, computing, result — as the session crate's
/// `the_full_walk_confirm_bound_result` pins it, followed by every other
/// screen kind.
fn every_session_screen() -> Vec<(&'static str, Screen)> {
    vec![
        ("connecting", Screen::Connecting),
        (
            "lobby, waiting",
            Screen::Lobby {
                peer_present: false,
                expires_in_seconds: Some(245),
            },
        ),
        (
            "lobby, both",
            Screen::Lobby {
                peer_present: true,
                expires_in_seconds: Some(245),
            },
        ),
        ("confirm-entry", Screen::Run(RunScreen::ConfirmEntry)),
        ("confirm-waiting", Screen::Run(RunScreen::ConfirmWaiting)),
        (
            "bound-entry",
            Screen::Run(RunScreen::BoundEntry {
                role: Role::Ceiling,
                retried: false,
            }),
        ),
        ("computing", Screen::Run(RunScreen::Computing)),
        (
            "result",
            Screen::Run(RunScreen::Result {
                deal_possible: true,
                sas: Some(sas()),
            }),
        ),
        ("reconnecting", Screen::Reconnecting),
        (
            "code-mismatch",
            Screen::Run(RunScreen::CodeMismatch { can_retry: true }),
        ),
        ("code-locked", Screen::Run(RunScreen::CodeLocked)),
        ("partial", Screen::Partial),
        ("withheld", Screen::Withheld),
        ("ended-after-release", Screen::EndedAfterRelease),
        ("expired", Screen::Expired),
        ("abandoned", Screen::Abandoned),
        ("cancelled", Screen::Cancelled),
        ("deviation", Screen::Run(RunScreen::Deviation)),
        ("out-of-date", Screen::Run(RunScreen::OutOfDate)),
        ("error", Screen::Error),
    ]
}

/// The opening tags of every `<h1>` in the HTML.
fn h1_tags(html: &str) -> Vec<String> {
    html.match_indices("<h1")
        .map(|(at, _)| {
            let tag = &html[at..];
            tag[..=tag.find('>').expect("a closed tag")].to_string()
        })
        .collect()
}

/// The rule: exactly one `h1` per screen, and it is the focus target
/// (`tabindex="-1"`, so `.focus()` can land on it).
fn assert_one_focus_target(html: &str, what: &str) {
    let tags = h1_tags(html);
    assert_eq!(tags.len(), 1, "{what}: exactly one h1 — {html}");
    assert!(
        tags[0].contains(r#"tabindex="-1""#),
        "{what}: the h1 is the focus target — {}",
        tags[0]
    );
}

// ---- focus management --------------------------------------------------

/// Every session screen renders one focusable `h1` — the status screens
/// included, whose line is the whole screen and therefore its heading.
#[test]
fn every_session_screen_has_one_focus_target() {
    for (what, screen) in every_session_screen() {
        assert_one_focus_target(
            &session_html(screen.clone(), "amber canyon", Party::Respondent),
            what,
        );
        assert_one_focus_target(&session_html(screen, "", Party::Initiator), what);
    }
}

/// The status screens' lines are their headings: the line stays the
/// `.status` line (the shipped CSS is the spec), now as the `h1`.
#[test]
fn the_status_lines_are_the_screens_headings() {
    for (screen, line) in [
        (
            Screen::Connecting,
            sounding_web_app::copy::status::connecting(),
        ),
        (
            Screen::Reconnecting,
            sounding_web_app::copy::status::reconnecting(),
        ),
        (
            Screen::Run(RunScreen::ConfirmWaiting),
            sounding_web_app::copy::status::confirm_waiting(),
        ),
        (
            Screen::Run(RunScreen::Computing),
            sounding_web_app::copy::status::computing(),
        ),
    ] {
        let html = session_html(screen.clone(), "", Party::Respondent);
        let tag = h1_tags(&html).remove(0);
        assert!(tag.contains(r#"class="status""#), "{screen:?}: {tag}");
        assert!(
            html.contains(&format!("{tag}{}</h1>", escape(line))),
            "{screen:?}: {html}"
        );
        assert!(
            !html.contains(r#"<p class="status""#),
            "{screen:?}: no second status line"
        );
    }
    let lobby = session_html(
        Screen::Lobby {
            peer_present: false,
            expires_in_seconds: Some(245),
        },
        "",
        Party::Respondent,
    );
    assert!(
        lobby.contains(&format!(
            "{}</h1>",
            escape(sounding_web_app::copy::lobby::waiting_for_peer())
        )),
        "{lobby}"
    );
}

/// Bound entry had no heading (it opened with the banner); it gets one,
/// role-interpolated like its label, above the form and under the banner.
#[test]
fn bound_entry_gets_the_heading_it_lacked() {
    for role in [Role::Ceiling, Role::Floor] {
        let html = session_html(
            Screen::Run(RunScreen::BoundEntry {
                role,
                retried: false,
            }),
            "",
            Party::Respondent,
        );
        let title = escape(&sounding_web_app::copy::bound_entry::title(role));
        assert!(html.contains(&format!("{title}</h1>")), "{role:?}: {html}");
        let banner = html.find(r#"class="banner""#).expect("the banner renders");
        let heading = html.find("<h1").expect("the heading renders");
        let form = html
            .find(r#"class="bound-form""#)
            .expect("the form renders");
        assert!(
            banner < heading && heading < form,
            "banner, heading, form — in that order"
        );
    }
}

/// The result's headline is the screen's `h1` (it was an `h2`), keeping
/// the hero class the stylesheet sizes.
#[test]
fn the_result_headline_is_the_heading() {
    let html = session_html(
        Screen::Run(RunScreen::Result {
            deal_possible: true,
            sas: Some(sas()),
        }),
        "",
        Party::Respondent,
    );
    let tag = h1_tags(&html).remove(0);
    assert!(tag.contains(r#"class="result-headline""#), "{tag}");
    assert!(html.contains(&format!(
        "{tag}{}</h1>",
        escape(sounding_web_app::copy::result::deal_possible())
    )));
}

/// Step 1's box heading is the screen's heading; the same box on the
/// create form is a section under the form's heading, and the mismatch
/// screen's box has none — the in-screen sub-headings are `h2`.
#[test]
fn the_code_box_heading_takes_the_level_its_screen_gives_it() {
    let heading = escape(sounding_web_app::copy::code_box::heading());
    let confirm = session_html(
        Screen::Run(RunScreen::ConfirmEntry),
        "amber canyon",
        Party::Respondent,
    );
    assert!(confirm.contains(&format!("{heading}</h1>")), "{confirm}");
    assert!(
        !confirm.contains("<h2"),
        "no sub-heading on step 1: {confirm}"
    );

    let create = stage_html(Stage::Create);
    assert!(create.contains(&format!("<h2>{heading}</h2>")), "{create}");

    let mismatch = session_html(
        Screen::Run(RunScreen::CodeMismatch { can_retry: true }),
        "amber canyon",
        Party::Respondent,
    );
    assert!(!mismatch.contains(&heading), "{mismatch}");
}

/// Every pre-session stage renders one focusable `h1`; the create stage,
/// which had none, gets its own heading above the form.
#[test]
fn every_initiator_stage_has_one_focus_target() {
    let mut stages = vec![
        ("landing", Stage::Landing),
        ("create", Stage::Create),
        ("payment-failed", Stage::PaymentFailed),
        (
            "link",
            Stage::Link {
                data: response(SoundingState::Ready),
                code: "amber canyon".into(),
                spoken_mode: false,
                role: Some(Role::Ceiling),
            },
        ),
    ];
    if cfg!(not(feature = "accounting")) {
        stages.push((
            "checkout",
            Stage::Checkout {
                data: response(SoundingState::Draft),
                code: "amber canyon".into(),
                spoken_mode: false,
                role: Some(Role::Ceiling),
            },
        ));
    }
    for (what, stage) in stages {
        assert_one_focus_target(&stage_html(stage), what);
    }
    let create = stage_html(Stage::Create);
    assert!(
        create.contains(&format!(
            "{}</h1>",
            escape(sounding_web_app::copy::create_form::heading())
        )),
        "{create}"
    );
    // The form's fold: the screen's heading stays outside it, the box's section
    // heading sits inside it (one `h2`, still under the `h1`), and the summary
    // is a disclosure control, not a heading.
    let (before, fold) = create.split_once("<details").expect("the fold renders");
    assert!(
        before.contains("<h1"),
        "the heading precedes the fold: {before}"
    );
    assert!(
        !before.contains("<h2"),
        "no sub-heading before the fold: {before}"
    );
    assert!(
        fold.contains(&format!(
            "<h2>{}</h2>",
            escape(sounding_web_app::copy::code_box::heading())
        )),
        "{fold}"
    );
    assert_eq!(
        create.matches("<h2").count(),
        1,
        "one sub-heading on the create stage: {create}"
    );
    assert!(
        fold.contains(&format!(
            "<summary>{}</summary>",
            escape(sounding_web_app::copy::create_form::more_options())
        )),
        "{fold}"
    );
    let landing = stage_html(Stage::Landing);
    assert!(
        landing.contains(&format!(
            "<h2>{}</h2>",
            escape(sounding_web_app::copy::landing::how_it_works_heading())
        )),
        "the how-it-works block stays a section: {landing}"
    );
}

/// Every consent state renders one focusable `h1`: the loading line,
/// both error hints, the declined outcome, each stopped state, the
/// not-ready screen, and the details.
#[test]
fn every_consent_state_has_one_focus_target() {
    let mut states = vec![
        ("loading", ConsentState::Loading),
        (
            "error, invalid",
            ConsentState::Error {
                message: sounding_web_app::copy::consent::error_invalid().to_string(),
                retryable: false,
            },
        ),
        (
            "error, network",
            ConsentState::Error {
                message: sounding_web_app::copy::consent::error_network().to_string(),
                retryable: true,
            },
        ),
        ("declined", ConsentState::Declined),
        ("details", ConsentState::Loaded(info(SoundingState::Ready))),
    ];
    for state in [
        SoundingState::Expired,
        SoundingState::Cancelled,
        SoundingState::Abandoned,
        SoundingState::Completed,
        SoundingState::Partial,
        SoundingState::Void,
        SoundingState::Draft,
    ] {
        states.push(("stopped", ConsentState::Loaded(info(state))));
    }
    for (what, state) in states {
        assert_one_focus_target(&consent_html(state), what);
    }
    let loading = consent_html(ConsentState::Loading);
    assert!(
        loading.contains(&format!(
            "{}</h1>",
            escape(sounding_web_app::copy::consent::loading())
        )),
        "{loading}"
    );
}
// ---- the one live region -----------------------------------------------

use sounding_web_run_ui::screens::{LiveRegion, LiveRegionView};

/// Render under a fresh region, and hand back what the screen said into
/// it — the shell provides the region once; the screens only speak.
fn announced(render: impl FnOnce() -> String) -> (String, String) {
    let owner = Owner::new();
    owner.set();
    let region = LiveRegion::provide();
    let html = render();
    (html, region.text())
}

/// The region is one element, polite, off-screen, and carries the
/// region's text — mounted once by the shell, never by a screen.
#[test]
fn the_live_region_renders_once_polite_and_hidden() {
    let owner = Owner::new();
    owner.set();
    let region = LiveRegion::provide();
    sounding_web_run_ui::screens::announce("said");
    let html = (|| view! { <LiveRegionView /> }).to_html();
    assert_eq!(
        html,
        r#"<div role="status" aria-live="polite" class="visually-hidden">said</div>"#
    );
    assert_eq!(region.text(), "said");
}

/// Per screen of the walk, what the region says: the status lines, the
/// lobby's presence line, the confirmed banner on bound entry, and the
/// result headline; the screens with their own title say nothing new.
#[test]
fn the_walk_announces_the_status_the_banner_and_the_headline() {
    let expected: Vec<(&str, Screen, Option<String>)> = vec![
        (
            "connecting",
            Screen::Connecting,
            Some(sounding_web_app::copy::status::connecting().into()),
        ),
        (
            "lobby, waiting",
            Screen::Lobby {
                peer_present: false,
                expires_in_seconds: Some(245),
            },
            Some(sounding_web_app::copy::lobby::waiting_for_peer().into()),
        ),
        (
            "lobby, both",
            Screen::Lobby {
                peer_present: true,
                expires_in_seconds: Some(245),
            },
            Some(sounding_web_app::copy::lobby::both_connected().into()),
        ),
        ("confirm-entry", Screen::Run(RunScreen::ConfirmEntry), None),
        (
            "confirm-waiting",
            Screen::Run(RunScreen::ConfirmWaiting),
            Some(sounding_web_app::copy::status::confirm_waiting().into()),
        ),
        (
            "bound-entry",
            Screen::Run(RunScreen::BoundEntry {
                role: Role::Ceiling,
                retried: false,
            }),
            Some(sounding_web_app::copy::banner::confirmed().into()),
        ),
        (
            "computing",
            Screen::Run(RunScreen::Computing),
            Some(sounding_web_app::copy::status::computing().into()),
        ),
        (
            "result, deal",
            Screen::Run(RunScreen::Result {
                deal_possible: true,
                sas: Some(sas()),
            }),
            Some(sounding_web_app::copy::result::deal_possible().into()),
        ),
        (
            "result, no deal",
            Screen::Run(RunScreen::Result {
                deal_possible: false,
                sas: None,
            }),
            Some(sounding_web_app::copy::result::no_deal().into()),
        ),
        (
            "reconnecting",
            Screen::Reconnecting,
            Some(sounding_web_app::copy::status::reconnecting().into()),
        ),
        ("expired", Screen::Expired, None),
    ];
    for (what, screen, text) in expected {
        let (html, said) = announced(|| session_html(screen, "amber canyon", Party::Respondent));
        assert_eq!(said, text.unwrap_or_default(), "{what}");
        assert!(
            !html.contains("aria-live"),
            "{what}: the region is the shell's, not the screen's"
        );
        assert!(
            !html.contains(r#"role="status""#),
            "{what}: no status role on inserted elements"
        );
    }
    let (_, said) = announced(|| consent_html(ConsentState::Loading));
    assert_eq!(said, sounding_web_app::copy::consent::loading());
}

/// Without a shell (the render tests, a detached view) speaking into the
/// region is a no-op, not a panic.
#[test]
fn announcing_without_a_region_is_harmless() {
    let owner = Owner::new();
    owner.set();
    sounding_web_run_ui::screens::announce("nobody listening");
    let html = session_html(Screen::Run(RunScreen::Computing), "", Party::Respondent);
    assert!(html.contains(&escape(sounding_web_app::copy::status::computing())));
}

// ---- the invite link's name and the copy button's outcome ---------------

use sounding_web_run_ui::invite_link::{CopyState, InviteLinkBox, report_copy, share_available};

fn link_stage() -> Stage {
    Stage::Link {
        data: response(SoundingState::Ready),
        code: "amber canyon".into(),
        spoken_mode: false,
        role: Some(Role::Ceiling),
    }
}

/// The read-only link box has no visible label; its accessible name is
/// the page's title.
#[test]
fn the_invite_link_input_is_named_by_the_page_title() {
    let html = stage_html(link_stage());
    let at = html
        .find(r#"class="invite-link""#)
        .expect("the link box renders");
    let tag = &html[html[..at].rfind("<input").expect("an input")..];
    let tag = &tag[..=tag.find('>').unwrap()];
    assert!(
        tag.contains(&format!(
            r#"aria-label="{}""#,
            escape(sounding_web_app::copy::link_page::title())
        )),
        "{tag}"
    );
}

/// A clipboard write's outcome lands in two places: the button's own
/// label (copied) or an error line under it (failed), and the shell's
/// region either way.
#[test]
fn the_copy_button_reports_through_the_button_and_the_region() {
    let owner = Owner::new();
    owner.set();
    let region = LiveRegion::provide();
    let state = RwSignal::new(CopyState::Idle);

    report_copy(state, Ok(()));
    assert_eq!(state.get_untracked(), CopyState::Copied);
    assert_eq!(region.text(), sounding_web_app::copy::link_page::copied());
    let html = (move || view! { <InviteLinkBox invite_url="https://example.test/s/snd-1#x".to_string() copy_state=state /> })
        .to_html();
    assert!(
        html.contains(&escape(sounding_web_app::copy::link_page::copied())),
        "{html}"
    );
    assert!(
        !html.contains(&escape(sounding_web_app::copy::link_page::copy_button())),
        "{html}"
    );
    assert!(!html.contains(r#"class="error""#), "{html}");

    report_copy(state, Err(()));
    assert_eq!(state.get_untracked(), CopyState::Failed);
    assert_eq!(
        region.text(),
        sounding_web_app::copy::link_page::copy_failed()
    );
    let html = (move || view! { <InviteLinkBox invite_url="https://example.test/s/snd-1#x".to_string() copy_state=state /> })
        .to_html();
    assert!(
        html.contains(&escape(sounding_web_app::copy::link_page::copy_button())),
        "{html}"
    );
    assert!(
        html.contains(&format!(
            r#"<p class="error">{}</p>"#,
            escape(sounding_web_app::copy::link_page::copy_failed())
        )),
        "{html}"
    );
}

/// At rest the link page offers the copy button and nothing about an
/// outcome — no error line, no live role.
#[test]
fn the_link_page_rests_on_the_copy_button() {
    let html = stage_html(link_stage());
    assert!(html.contains(&escape(sounding_web_app::copy::link_page::copy_button())));
    assert!(!html.contains(&escape(sounding_web_app::copy::link_page::copied())));
    assert!(!html.contains(r#"class="error""#));
    assert!(!html.contains(r#"role="status""#) && !html.contains("aria-live"));
}

// ---- the Initiator's lobby offers the link again -----------------------

const COMPOSED: &str = "https://example.test/s/snd-1#S3cretT0ken.amber-canyon";

/// The Initiator's lobby, waiting on the peer, renders the invite link
/// and its copy button under the presence line — the same box as the
/// link page's, named the same way; the Respondent's lobby does not,
/// and no other screen does.
#[test]
fn the_initiators_lobby_offers_the_invite_link_again() {
    let waiting = Screen::Lobby {
        peer_present: false,
        expires_in_seconds: Some(245),
    };
    let html = session_html_with_invite(
        waiting.clone(),
        "amber canyon",
        Party::Initiator,
        Some(COMPOSED),
    );
    assert_one_focus_target(&html, "the initiator's lobby");
    assert!(html.contains(r#"class="invite-link""#), "{html}");
    assert!(html.contains(&format!(r#"value="{COMPOSED}""#)), "{html}");
    assert!(html.contains(&format!(
        r#"aria-label="{}""#,
        escape(sounding_web_app::copy::link_page::title())
    )));
    assert!(html.contains(&escape(sounding_web_app::copy::link_page::copy_button())));
    let heading = html.find("<h1").unwrap();
    let link = html.find(r#"class="invite-link""#).unwrap();
    assert!(heading < link, "the presence line first, then the link");

    let respondent = session_html_with_invite(waiting, "amber canyon", Party::Respondent, None);
    assert!(
        !respondent.contains(r#"class="invite-link""#),
        "{respondent}"
    );
    for screen in [
        Screen::Connecting,
        Screen::Run(RunScreen::ConfirmEntry),
        Screen::Run(RunScreen::BoundEntry {
            role: Role::Floor,
            retried: false,
        }),
    ] {
        let html = session_html_with_invite(
            screen.clone(),
            "amber canyon",
            Party::Initiator,
            Some(COMPOSED),
        );
        assert!(
            !html.contains(r#"class="invite-link""#),
            "{screen:?}: only the lobby offers the link"
        );
    }
}

/// The session stage composes the lobby's link from what it carries —
/// `spoken_mode` rides past the link page now, so a spoken-mode session
/// composes the bare link exactly as the link page did.
#[test]
fn the_session_stage_composes_the_lobby_link() {
    let linked = stage_html(Stage::Session {
        data: response(SoundingState::Ready),
        code: "amber canyon".into(),
        spoken_mode: false,
        role: Some(Role::Ceiling),
    });
    assert!(
        linked.contains(&format!("session snd-1 amber canyon {COMPOSED}")),
        "{linked}"
    );
    let spoken = stage_html(Stage::Session {
        data: response(SoundingState::Ready),
        code: "amber canyon".into(),
        spoken_mode: true,
        role: Some(Role::Ceiling),
    });
    assert!(
        spoken.contains("session snd-1 amber canyon https://example.test/s/snd-1#S3cretT0ken"),
        "{spoken}"
    );
    assert!(
        !spoken.contains("S3cretT0ken.amber"),
        "the words never ride in spoken mode"
    );
}

/// `navigator.share` is offered only where it exists; natively it does
/// not, so neither the link page nor the lobby renders the share button.
#[test]
fn the_share_button_waits_on_navigator_share() {
    assert!(!share_available());
    let share = escape(sounding_web_app::copy::link_page::share_button());
    assert!(!stage_html(link_stage()).contains(&share));
    let lobby = session_html_with_invite(
        Screen::Lobby {
            peer_present: false,
            expires_in_seconds: None,
        },
        "amber canyon",
        Party::Initiator,
        Some(COMPOSED),
    );
    assert!(!lobby.contains(&share));
}

// ---- the bound input's description and invalid state -------------------

use sounding_web_run_ui::screens::BoundEntry;

fn bound_entry_html(error: Option<&str>) -> String {
    let error = RwSignal::new(error.map(str::to_string));
    (move || view! { <BoundEntry role=Role::Ceiling on_submit=Callback::new(|_: u64| {}) error=error /> })
        .to_html()
}

/// The opening tag of the bound input.
fn bound_input_tag(html: &str) -> String {
    let at = html
        .find(r#"id="bound-input""#)
        .expect("the bound input renders");
    let tag = &html[html[..at].rfind("<input").expect("an input")..];
    tag[..=tag.find('>').unwrap()].to_string()
}

/// The input is described by the privacy hint, the unit hint and the
/// error line, all by id, and no longer carries a placeholder that
/// repeats its label.
#[test]
fn the_bound_input_is_described_by_the_hint_and_the_error() {
    let html = bound_entry_html(None);
    let tag = bound_input_tag(&html);
    assert!(
        tag.contains(r#"aria-describedby="bound-privacy bound-hint bound-error""#),
        "{tag}"
    );
    assert!(!tag.contains("placeholder"), "{tag}");
    assert!(!tag.contains("aria-invalid"), "valid at rest: {tag}");
    assert!(
        html.contains(r#"id="bound-privacy""#)
            && html.contains(&escape(sounding_web_app::copy::bound_entry::privacy())),
        "{html}"
    );
    assert!(
        html.contains(r#"id="bound-hint""#)
            && html.contains(&escape(sounding_web_app::copy::bound_entry::hint())),
        "{html}"
    );
    assert!(html.contains(r#"id="bound-error""#), "{html}");
}

/// A validation failure marks the input invalid and fills the error
/// line the input is described by.
#[test]
fn a_rejected_bound_marks_the_input_invalid() {
    let html = bound_entry_html(Some(sounding_web_app::copy::bound::empty()));
    let tag = bound_input_tag(&html);
    assert!(tag.contains(r#"aria-invalid="true""#), "{tag}");
    let error_at = html.find(r#"id="bound-error""#).unwrap();
    assert!(
        html[error_at..].contains(&escape(sounding_web_app::copy::bound::empty())),
        "{html}"
    );
}

// ---- consent's network error offers a retry ----------------------------

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;

use sounding_web_app::api::{ApiError, JoinApi};
use sounding_web_app::consent::load_consent;

/// Only the network error is worth retrying: the invalid-link error
/// renders no control.
#[test]
fn the_network_error_offers_retry_and_the_invalid_link_does_not() {
    let retry = escape(sounding_web_app::copy::consent::retry());
    let network = consent_html(ConsentState::Error {
        message: sounding_web_app::copy::consent::error_network().to_string(),
        retryable: true,
    });
    assert!(
        network.contains(&format!(r#"<button type="button">{retry}</button>"#)),
        "{network}"
    );
    assert!(network.contains(&escape(sounding_web_app::copy::consent::error_network())));
    let invalid = consent_html(ConsentState::Error {
        message: sounding_web_app::copy::consent::error_invalid().to_string(),
        retryable: false,
    });
    assert!(!invalid.contains(&retry), "{invalid}");
    assert!(!invalid.contains("<button"), "{invalid}");
}

/// A scripted consent read: one answer per call, counted.
struct ScriptedApi {
    answers: RefCell<VecDeque<Result<SessionInfo, ApiError>>>,
    calls: Cell<usize>,
}

impl JoinApi for ScriptedApi {
    async fn info(&self, _sounding_id: &str, _token: &str) -> Result<SessionInfo, ApiError> {
        self.calls.set(self.calls.get() + 1);
        self.answers
            .borrow_mut()
            .pop_front()
            .expect("the script covers every call")
    }
    async fn decline(&self, _sounding_id: &str, _token: &str) {}
}

/// The consent read maps the seam's two failures to the two approved
/// hints — only the network one retryable — and a retry is the same
/// read again: the second call lands the loaded state.
#[tokio::test]
async fn the_consent_read_is_retryable_exactly_on_the_network_error() {
    let api = ScriptedApi {
        answers: RefCell::new(
            vec![
                Err(ApiError::Network),
                Ok(info(SoundingState::Ready)),
                Err(ApiError::Refused),
            ]
            .into(),
        ),
        calls: Cell::new(0),
    };
    assert_eq!(
        load_consent(&api, "snd_1", "join-secret").await,
        ConsentState::Error {
            message: sounding_web_app::copy::consent::error_network().to_string(),
            retryable: true,
        }
    );
    assert_eq!(
        load_consent(&api, "snd_1", "join-secret").await,
        ConsentState::Loaded(info(SoundingState::Ready)),
        "the retry is the same read, and it can succeed"
    );
    assert_eq!(
        load_consent(&api, "snd_1", "join-secret").await,
        ConsentState::Error {
            message: sounding_web_app::copy::consent::error_invalid().to_string(),
            retryable: false,
        }
    );
    assert_eq!(api.calls.get(), 3);
}

/// A rate-limited read says so, not "invalid invite", and offers the
/// retry: the invite is fine, the network has to wait.
#[tokio::test]
async fn a_rate_limited_consent_read_says_so_and_is_retryable() {
    let api = ScriptedApi {
        answers: RefCell::new(vec![Err(ApiError::RateLimited)].into()),
        calls: Cell::new(0),
    };
    assert_eq!(
        load_consent(&api, "snd_1", "join-secret").await,
        ConsentState::Error {
            message: sounding_web_app::copy::consent::error_rate_limited().to_string(),
            retryable: true,
        }
    );
}

// ---- the trace drawer's rows and log -----------------------------------

use sounding_web_run::trace::{TraceDir, TraceRecord};
use sounding_web_run_ui::drawer::{PipeWords, ProtocolTrace, TraceDrawerState};

/// A control frame and two handshake frames: one row that cannot open
/// and two that can.
fn small_run() -> Vec<TraceRecord> {
    vec![
        TraceRecord::Control {
            dir: TraceDir::Send,
            t_ms: 0.0,
            kind: "hello".into(),
        },
        TraceRecord::Wire {
            dir: TraceDir::Send,
            t_ms: 1.0,
            seq: 0,
            bytes: 33,
            prefix: vec![0xAB, 0xCD],
        },
        TraceRecord::Wire {
            dir: TraceDir::Recv,
            t_ms: 2.0,
            seq: 0,
            bytes: 33,
            prefix: vec![0xAB, 0xCD],
        },
    ]
}

fn drawer_html(state: TraceDrawerState) -> String {
    (move || {
        view! {
            <ProtocolTrace words=PipeWords::relay()
                records=Signal::derive(small_run)
                state=state
            />
        }
    })
    .to_html()
}

/// The opening tags of every element carrying `class`.
fn tags_with_class(html: &str, class: &str) -> Vec<String> {
    let needle = format!(r#"class="{class}""#);
    html.match_indices(&needle)
        .map(|(at, _)| {
            let open = html[..at].rfind('<').unwrap();
            let tag = &html[open..];
            tag[..=tag.find('>').unwrap()].to_string()
        })
        .collect()
}

/// A row that opens is a button, with its open state on it; a row that
/// does not (the control frame) stays a plain row.
#[test]
fn the_rows_that_open_are_buttons_with_their_state() {
    let html = drawer_html(TraceDrawerState::expanded_for_tests());
    let clickable = tags_with_class(&html, "trace-row trace-row-clickable");
    assert_eq!(clickable.len(), 2, "{html}");
    for tag in &clickable {
        assert!(tag.starts_with("<button"), "{tag}");
        assert!(tag.contains(r#"type="button""#), "{tag}");
        assert!(tag.contains(r#"aria-expanded="false""#), "{tag}");
    }
    let plain = tags_with_class(&html, "trace-row");
    assert_eq!(plain.len(), 1, "the control row: {html}");
    assert!(plain[0].starts_with("<div"), "{}", plain[0]);

    let opened = drawer_html(TraceDrawerState::expanded_for_tests().with_open_rows_for_tests([1]));
    let clickable = tags_with_class(&opened, "trace-row trace-row-clickable");
    assert!(
        clickable[0].contains(r#"aria-expanded="true""#),
        "{}",
        clickable[0]
    );
    assert!(
        clickable[1].contains(r#"aria-expanded="false""#),
        "{}",
        clickable[1]
    );
}

/// The log is a log that stays quiet: `role="log"` with `aria-live="off"`,
/// so Computing's frames are not read aloud one by one; nothing in the
/// drawer is polite.
#[test]
fn the_log_is_a_quiet_log() {
    let html = drawer_html(TraceDrawerState::expanded_for_tests());
    let log = tags_with_class(&html, "trace-log");
    assert_eq!(log.len(), 1, "{html}");
    assert!(log[0].contains(r#"role="log""#), "{}", log[0]);
    assert!(log[0].contains(r#"aria-live="off""#), "{}", log[0]);
    assert!(!html.contains(r#"aria-live="polite""#), "{html}");
}
