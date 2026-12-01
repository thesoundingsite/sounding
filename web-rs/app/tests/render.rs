//! Server-side render tests (the pattern `web-rs/pages/tests/render.rs` also
//! uses): every screen the SC table calls static or parameterized, rendered to
//! HTML with the ssr feature and checked against the approved copy and the
//! shipped markup's class names — the render half of screen parity, no browser
//! involved. The interactive behavior behind the same components is the driver
//! tests' (`sounding-web-session`).
#![cfg(feature = "ssr")]

use leptos::prelude::*;
use sounding_protocol::{Party, Role, Sas, SessionInfo, SoundingState, TranscriptHash};
use sounding_web_app::app::{IncompleteInvite, detached_session_view};
use sounding_web_app::consent::{ConsentScreen, ConsentState};
use sounding_web_session::screen::{RunScreen, Screen};

/// Leptos escapes text nodes; expected strings must be escaped the same
/// way before searching the rendered HTML.
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// A screen's heading as it renders: the one `h1`, the focus target
/// (`tests/a11y.rs` is the rule's own suite).
fn h1(text: &str) -> String {
    format!(r#"<h1 tabindex="-1">{}</h1>"#, escape(text))
}

fn session_html(screen: Screen, initial_code: &str) -> String {
    session_html_as(screen, initial_code, Party::Respondent)
}

fn session_html_as(screen: Screen, initial_code: &str, party: Party) -> String {
    let code = initial_code.to_string();
    (move || detached_session_view(screen.clone(), code.clone(), party, None)).to_html()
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

/// The status-line screens: one `.status` line
/// each, the approved line verbatim — the screen's heading, since the
/// line is the whole screen.
#[test]
fn the_status_screens_render_their_lines() {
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
        let html = session_html(screen.clone(), "");
        assert!(
            html.contains(&format!(
                r#"<h1 tabindex="-1" class="status">{}</h1>"#,
                escape(line)
            )),
            "{screen:?}: {html}"
        );
    }
}

/// What the Initiator is told when the answer did not reach it depends on
/// how far it got. The session shows `PARTIAL` only before its release: its
/// `lambda` never went, and neither side has the answer. Withheld means its
/// `lambda` went (a `PARTIAL` after the release arrives as Withheld), so the
/// Respondent may have it. Neither is the
/// Respondent's text, which says the creator gets the answer first.
#[test]
fn the_initiator_is_told_its_own_partial_and_withheld() {
    use sounding_web_app::copy::outcomes;
    for (screen, title, hint) in [
        (
            Screen::Partial,
            outcomes::partial_initiator_title(),
            outcomes::partial_initiator_hint(),
        ),
        (
            Screen::Withheld,
            outcomes::withheld_initiator_title(),
            outcomes::withheld_initiator_hint(),
        ),
    ] {
        let html = session_html_as(screen.clone(), "", Party::Initiator);
        assert!(html.contains(&escape(title)), "{screen:?}: {html}");
        assert!(html.contains(&escape(hint)), "{screen:?}: {html}");
        assert!(
            !html.contains(&escape(outcomes::partial_hint())),
            "{screen:?}: the Respondent's text shown to the Initiator"
        );
    }
}

/// The terminal-outcome screens: heading, hint,
/// and the restart link, each from its own section of the catalog.
#[test]
fn the_outcome_screens_render_title_hint_and_restart() {
    for (screen, title, hint) in [
        (
            Screen::Run(RunScreen::CodeLocked),
            sounding_web_app::copy::outcomes::locked_title(),
            sounding_web_app::copy::outcomes::locked_hint(),
        ),
        (
            Screen::Expired,
            sounding_web_app::copy::outcomes::expired_title(),
            sounding_web_app::copy::outcomes::expired_hint(),
        ),
        (
            Screen::Abandoned,
            sounding_web_app::copy::outcomes::abandoned_title(),
            sounding_web_app::copy::outcomes::abandoned_hint(),
        ),
        (
            Screen::Partial,
            sounding_web_app::copy::outcomes::partial_title(),
            sounding_web_app::copy::outcomes::partial_hint(),
        ),
        (
            Screen::Withheld,
            sounding_web_app::copy::outcomes::partial_title(),
            sounding_web_app::copy::outcomes::partial_hint(),
        ),
        (
            Screen::Cancelled,
            sounding_web_app::copy::outcomes::cancelled_title(),
            sounding_web_app::copy::outcomes::cancelled_hint(),
        ),
        (
            Screen::Run(RunScreen::Deviation),
            sounding_web_app::copy::outcomes::deviation_title(),
            sounding_web_app::copy::outcomes::deviation_hint(),
        ),
        (
            Screen::Run(RunScreen::OutOfDate),
            sounding_web_app::copy::outcomes::out_of_date_title(),
            sounding_web_app::copy::outcomes::out_of_date_hint(),
        ),
        (
            Screen::Error,
            sounding_web_app::copy::outcomes::fatal_title(),
            sounding_web_app::copy::outcomes::fatal_hint(),
        ),
    ] {
        let html = session_html(screen.clone(), "");
        assert!(html.contains(&h1(title)), "{screen:?}");
        assert!(html.contains(&escape(hint)), "{screen:?}");
        assert!(
            html.contains(&format!(
                r#"<a href="/" class="restart">{}</a>"#,
                escape(sounding_web_app::copy::outcomes::restart())
            )),
            "{screen:?}"
        );
    }
}

/// A comparison that failed after this side's last frame went says the
/// other side may have the answer, in the same words for either party.
#[test]
fn a_failure_after_the_release_says_the_other_side_may_have_the_answer() {
    use sounding_web_app::copy::outcomes;
    for party in [Party::Respondent, Party::Initiator] {
        let html = session_html_as(Screen::EndedAfterRelease, "", party);
        assert!(
            html.contains(&h1(outcomes::ended_after_release_title())),
            "{party:?}: {html}"
        );
        assert!(
            html.contains(&escape(outcomes::ended_after_release_hint())),
            "{party:?}: {html}"
        );
        assert!(
            html.contains(&format!(
                r#"<a href="/" class="restart">{}</a>"#,
                escape(outcomes::restart())
            )),
            "{party:?}"
        );
    }
}

/// The lobby: both presence lines, and the countdown line at the
/// anchor with the unit named.
#[test]
fn the_lobby_renders_presence_and_countdown() {
    let waiting = session_html(
        Screen::Lobby {
            peer_present: false,
            expires_in_seconds: Some(245),
        },
        "",
    );
    assert!(waiting.contains(&escape(sounding_web_app::copy::lobby::waiting_for_peer())));
    assert!(
        waiting.contains("This Sounding expires in 4 min."),
        "{waiting}"
    );
    let both = session_html(
        Screen::Lobby {
            peer_present: true,
            expires_in_seconds: None,
        },
        "",
    );
    assert!(both.contains(&escape(sounding_web_app::copy::lobby::both_connected())));
    assert!(!both.contains("expires in"), "no anchor, no countdown line");
}

/// Step 1: the box under its heading, the gated confirm control,
/// and the mode hint — from-the-link when the box is pre-filled, ask
/// when it is the spoken-mode sentinel.
#[test]
fn confirm_entry_renders_the_box_and_the_right_hint() {
    let from_link = session_html(Screen::Run(RunScreen::ConfirmEntry), "amber canyon");
    assert!(from_link.contains(r#"<div class="code-box">"#));
    assert!(from_link.contains(&h1(sounding_web_app::copy::code_box::heading())));
    assert!(
        from_link.contains(&escape(
            sounding_web_app::copy::confirm_step::hint_from_link()
        )),
        "{from_link}"
    );
    assert!(from_link.contains(r#"class="confirm-button""#));
    assert!(from_link.contains(&escape(sounding_web_app::copy::confirm_step::confirm())));

    let spoken = session_html(Screen::Run(RunScreen::ConfirmEntry), "");
    assert!(spoken.contains(&escape(sounding_web_app::copy::confirm_step::hint_ask())));
    assert!(!spoken.contains(&escape(
        sounding_web_app::copy::confirm_step::hint_from_link()
    )));
}

/// Step 1, initiator leg: the mode hint is the Respondent's
/// alone — the Initiator chose the words, so no hint renders at all,
/// pre-filled or not; the box and the gated control are unchanged.
#[test]
fn confirm_entry_renders_no_hint_for_the_initiator() {
    for code in ["amber canyon", ""] {
        let html = session_html_as(Screen::Run(RunScreen::ConfirmEntry), code, Party::Initiator);
        assert!(html.contains(r#"<div class="code-box">"#));
        assert!(html.contains(r#"class="confirm-button""#));
        assert!(
            !html.contains(&escape(
                sounding_web_app::copy::confirm_step::hint_from_link()
            )),
            "{html}"
        );
        assert!(
            !html.contains(&escape(sounding_web_app::copy::confirm_step::hint_ask())),
            "{html}"
        );
        assert!(
            !html.contains(r#"class="hint""#),
            "no hint element, not an empty one: {html}"
        );
    }
}

/// Step 2: the persistent banner above the Bound form, with the
/// role-interpolated label and submit, the privacy hint, the unit hint
/// and the tie fine print.
#[test]
fn bound_entry_renders_the_banner_and_the_role_labels() {
    for role in [Role::Ceiling, Role::Floor] {
        let html = session_html(
            Screen::Run(RunScreen::BoundEntry {
                role,
                retried: false,
            }),
            "",
        );
        assert!(html.contains(r#"class="banner""#));
        assert!(
            html.contains(&escape(sounding_web_app::copy::banner::confirmed())),
            "the banner stays at the top of step 2: {html}"
        );
        assert!(html.contains(r#"class="bound-form""#));
        assert!(
            html.contains(&escape(&sounding_web_app::copy::bound_entry::label(role))),
            "{role:?}"
        );
        assert!(html.contains(&escape(sounding_web_app::copy::bound_entry::privacy())));
        assert!(html.contains(&escape(sounding_web_app::copy::bound_entry::hint())));
        assert!(html.contains(&escape(
            sounding_web_app::copy::bound_entry::tie_fine_print()
        )));
        assert!(html.contains(r#"inputmode="numeric""#));
        assert!(html.contains(r#"autocomplete="off""#));
        assert!(
            !html.contains(&escape(sounding_web_app::copy::bound_entry::retry_note())),
            "a first attempt says nothing about a retry"
        );
    }
}

/// A Bound screen after a lost attempt says the run is starting again.
#[test]
fn bound_entry_after_a_lost_attempt_says_it_is_starting_again() {
    let html = session_html(
        Screen::Run(RunScreen::BoundEntry {
            role: Role::Floor,
            retried: true,
        }),
        "",
    );
    assert!(html.contains(&escape(sounding_web_app::copy::bound_entry::retry_note())));
}

/// The result: both headlines; the SAS block only when the words
/// are in hand (`None` renders nothing), the receipts under it.
#[test]
fn the_result_renders_both_states_and_the_optional_sas() {
    let sas = Sas::for_result(&TranscriptHash::from_bytes([7u8; 32]));
    let with = session_html(
        Screen::Run(RunScreen::Result {
            deal_possible: true,
            sas: Some(sas),
        }),
        "",
    );
    assert!(with.contains(&format!(
        r#"<h1 tabindex="-1" class="result-headline">{}</h1>"#,
        escape(sounding_web_app::copy::result::deal_possible())
    )));
    assert!(with.contains(r#"<p class="sas-words">"#));
    assert!(with.contains(&escape(&sas.words().join(" · "))));
    assert!(with.contains(&escape(sounding_web_app::copy::result::retention())));
    assert!(with.contains(&escape(sounding_web_app::copy::result::rerun_cta())));
    assert!(with.contains(&escape(sounding_web_app::copy::result::next_yes())));
    assert!(!with.contains(&escape(sounding_web_app::copy::result::next_no())));

    let without = session_html(
        Screen::Run(RunScreen::Result {
            deal_possible: false,
            sas: None,
        }),
        "",
    );
    assert!(without.contains(&escape(sounding_web_app::copy::result::no_deal())));
    assert!(without.contains(&escape(sounding_web_app::copy::result::next_no())));
    assert!(!without.contains(&escape(sounding_web_app::copy::result::next_yes())));
    assert!(!without.contains(r#"class="sas""#), "no SAS, no block");
}

/// The mismatch: the box without its heading, retry offered —
/// and the budget-spent line on the unreachable-but-kept branch.
#[test]
fn the_mismatch_renders_retry_or_the_spent_budget() {
    let retry = session_html(
        Screen::Run(RunScreen::CodeMismatch { can_retry: true }),
        "amber canyon",
    );
    assert!(retry.contains(&h1(sounding_web_app::copy::outcomes::mismatch_title())));
    assert!(retry.contains(&escape(sounding_web_app::copy::outcomes::mismatch_retry())));
    assert!(
        !retry.contains(&h1(sounding_web_app::copy::code_box::heading())),
        "the nested box drops its heading"
    );

    let spent = session_html(
        Screen::Run(RunScreen::CodeMismatch { can_retry: false }),
        "",
    );
    assert!(spent.contains(&escape(
        sounding_web_app::copy::outcomes::mismatch_budget_spent()
    )));
    assert!(!spent.contains(&escape(sounding_web_app::copy::outcomes::mismatch_retry())));
}

/// The incomplete invite.
#[test]
fn the_incomplete_invite_renders() {
    let html = (|| view! { <IncompleteInvite /> }).to_html();
    assert!(html.contains(&h1(
        sounding_web_app::copy::respondent_app::incomplete_title()
    )));
    assert!(html.contains(&escape(
        sounding_web_app::copy::respondent_app::incomplete_hint()
    )));
}

mod initiator {
    //! The pre-session screens: every `Stage` kind rendered through the
    //! detached view — the screen-per-stage wiring — plus each screen's
    //! approved copy and the shipped markup's class names, the SC suite's
    //! posture.

    use super::{escape, h1};
    use leptos::prelude::*;
    use sounding_protocol::Role;
    #[cfg(not(feature = "accounting"))]
    use sounding_protocol::SettlementOutcome;
    use sounding_protocol::SoundingState;
    #[cfg(not(feature = "accounting"))]
    use sounding_web_app::initiator::StubCheckout;
    use sounding_web_app::initiator::detached_initiator_view;
    use sounding_web_app::stage::{Account, PendingCheckout, Stage};

    fn response(state: SoundingState) -> sounding_protocol::CreateSoundingResponse {
        sounding_protocol::CreateSoundingResponse {
            sounding_id: "snd-1".into(),
            creator_key: "creator-key".into(),
            join_secret: "S3cretT0ken".into(),
            join_url: "https://example.test/s/snd-1".into(),
            state,
        }
    }

    fn stage_html(stage: Stage) -> String {
        (move || detached_initiator_view(stage.clone(), None, None)).to_html()
    }

    fn landing_html(account: Option<Account>, pending: Option<PendingCheckout>) -> String {
        (move || detached_initiator_view(Stage::Landing, account.clone(), pending.clone()))
            .to_html()
    }

    fn account(credits: i64) -> Account {
        Account {
            email: "initiator@example.test".into(),
            credits,
            feedback_pending: false,
        }
    }

    fn pending() -> PendingCheckout {
        PendingCheckout {
            data: response(SoundingState::Draft),
            code: "amber canyon".into(),
            spoken_mode: false,
            role: Some(Role::Ceiling),
        }
    }

    /// The landing's hero, both CTAs bracketing the how-it-works
    /// block with its four lead-strong steps and the two page links. The
    /// tagline is the hero and the screen's heading: the header's lockup
    /// already names the product, so the "Sounding" title above it went.
    #[test]
    fn the_landing_renders_hero_ctas_and_how_it_works() {
        let html = stage_html(Stage::Landing);
        assert!(
            html.contains(&format!(
                r#"<h1 tabindex="-1" class="tagline">{}</h1>"#,
                escape(sounding_web_app::copy::create_form::tagline())
            )),
            "{html}"
        );
        assert!(
            !html.contains(&format!(
                ">{}</h1>",
                escape(sounding_web_app::copy::create_form::title())
            )),
            "{html}"
        );
        // The bare label also opens step 1's lead; count the buttons.
        assert_eq!(
            html.matches(&format!(
                r#"<button type="button">{}</button>"#,
                escape(sounding_web_app::copy::create_form::submit())
            ))
            .count(),
            2,
            "one CTA above the block, one below: {html}"
        );
        assert!(html.contains(r#"<section id="how-it-works">"#));
        assert!(html.contains(&format!(
            "<h2>{}</h2>",
            escape(sounding_web_app::copy::landing::how_it_works_heading())
        )));
        for lead in [
            sounding_web_app::copy::landing::step1_lead(),
            sounding_web_app::copy::landing::step2_lead(),
            sounding_web_app::copy::landing::step3_lead(),
            sounding_web_app::copy::landing::step4_lead(),
        ] {
            assert!(html.contains(&format!("<strong>{}</strong>", escape(lead))));
        }
        assert!(html.contains(&escape(
            sounding_web_app::copy::landing::how_it_works_footer()
        )));
        // The animated walk first, then the two pages that say it in words.
        let how = format!(
            r#"<a href="/about/how">{}</a>"#,
            escape(sounding_web_app::copy::how_page::title())
        );
        let security = format!(
            r#"<a href="/about/security">{}</a>"#,
            escape(sounding_web_app::copy::security::title())
        );
        let privacy = format!(
            r#"<a href="/about/privacy">{}</a>"#,
            escape(sounding_web_app::copy::privacy::title())
        );
        let at = |link: &str| {
            html.find(link)
                .unwrap_or_else(|| panic!("{link} is missing: {html}"))
        };
        assert!(at(&how) < at(&security) && at(&security) < at(&privacy));
        // No account, no record: neither the line nor a banner renders.
        assert!(!html.contains(r#"class="account-line""#));
        assert!(!html.contains(r#"class="banner""#));
    }

    /// The banners render from state — the resume banner
    /// from a pending record, the zero-credits banner from a broke
    /// account — and stack rather than replace each other.
    #[test]
    fn the_landing_banners_render_from_state() {
        let resume = landing_html(None, Some(pending()));
        assert!(resume.contains(r#"class="banner""#));
        assert!(resume.contains(&escape(
            sounding_web_app::copy::landing::resume_banner_line()
        )));
        assert!(resume.contains(&escape(
            sounding_web_app::copy::landing::resume_banner_finish()
        )));
        assert!(resume.contains(&escape(
            sounding_web_app::copy::landing::resume_banner_discard()
        )));

        let broke = landing_html(Some(account(0)), None);
        assert!(broke.contains(&escape(
            sounding_web_app::copy::accounting::out_of_credits_title()
        )));
        assert!(broke.contains(&escape(sounding_web_app::copy::landing::get_more())));

        let both = landing_html(Some(account(0)), Some(pending()));
        assert!(
            both.contains(&escape(
                sounding_web_app::copy::landing::resume_banner_line()
            )) && both.contains(&escape(
                sounding_web_app::copy::accounting::out_of_credits_title()
            )),
            "the banners stack: {both}"
        );

        let solvent = landing_html(Some(account(3)), None);
        assert!(!solvent.contains(&escape(
            sounding_web_app::copy::accounting::out_of_credits_title()
        )));
    }

    /// The account line renders from the signal — identity,
    /// balance (singular exactly at 1), and the sign-out control.
    #[test]
    fn the_account_line_renders_from_the_account() {
        let html = landing_html(Some(account(3)), None);
        assert!(html.contains(r#"class="account-line""#));
        assert!(
            html.contains(&escape(&sounding_web_app::copy::accounting::signed_in_as(
                "initiator@example.test"
            )))
        );
        assert!(html.contains(&escape(
            &sounding_web_app::copy::accounting::soundings_left(3)
        )));
        assert!(html.contains(&escape(sounding_web_app::copy::accounting::sign_out())));

        let one = landing_html(Some(account(1)), None);
        assert!(one.contains(&escape(
            &sounding_web_app::copy::accounting::soundings_left(1)
        )));
    }

    /// Account deletion sits on the landing, closed: one quiet control for a
    /// signed-in person, after the second Create, and nothing at all without
    /// an account. The confirmation opens on a click, which the browser walk
    /// covers. Accounting mode only: the stub build has no accounts.
    #[cfg(feature = "accounting")]
    #[test]
    fn the_landing_offers_account_deletion_only_to_an_account() {
        let open = escape(sounding_web_app::copy::accounting::delete_open());
        let html = landing_html(Some(account(3)), None);
        let control = html.find(&open).expect("the deletion control renders");
        let last_create = html
            .rfind(&escape(sounding_web_app::copy::create_form::submit()))
            .expect("the second Create");
        assert!(
            control > last_create,
            "the control sits after the second Create"
        );
        assert!(!html.contains(&escape(sounding_web_app::copy::accounting::delete_body())));
        assert!(!html.contains(&escape(sounding_web_app::copy::accounting::deleted())));

        let signed_out = landing_html(None, None);
        assert!(!signed_out.contains(&open), "{signed_out}");
    }

    /// After a deletion the account is gone and the notice says so, in a
    /// status region.
    #[cfg(feature = "accounting")]
    #[test]
    fn a_deleted_account_leaves_a_notice_and_no_control() {
        let html = (|| {
            let account = RwSignal::new(None::<Account>);
            let deleted = RwSignal::new(true);
            view! {
                <sounding_web_app::accounting::DeleteAccount
                    account=account
                    deleted=deleted
                    on_deleted=Callback::new(|()| {})
                />
            }
        })
        .to_html();
        assert!(html.contains(r#"role="status""#), "{html}");
        assert!(html.contains(&escape(sounding_web_app::copy::accounting::deleted())));
        assert!(!html.contains(&escape(sounding_web_app::copy::accounting::delete_open())));
    }

    /// The create stage — the quiet Back above the form; the form
    /// itself with role radios, the code box under its heading, the spoken
    /// toggle, the privacy hint and the submit, and no expiry control (the
    /// form sends one fixed expiry). Under the fold the role and the submit
    /// are the form; the other three sit under one native disclosure, closed
    /// by default, and the generated words are in the box whether or not
    /// anyone opens it.
    #[test]
    fn the_create_stage_renders_the_form() {
        let html = stage_html(Stage::Create);
        let (before, rest) = html.split_once("<details").expect("the fold renders");
        let (fold, after) = rest.split_once("</details>").expect("the fold closes");
        let details_tag = &fold[..fold.find('>').expect("a closed tag")];
        assert!(
            !details_tag.contains("open"),
            "closed by default: {details_tag}"
        );
        assert!(fold.contains(&format!(
            "<summary>{}</summary>",
            escape(sounding_web_app::copy::create_form::more_options())
        )));
        let outside = format!("{before}{after}");
        // Outside the fold: the heading, the role fieldset, the submit.
        assert!(before.contains(&h1(sounding_web_app::copy::create_form::heading())));
        assert!(before.contains("<fieldset>"));
        assert!(after.contains(&escape(sounding_web_app::copy::create_form::submit())));
        // Inside it, and only inside it: the box, the toggle, the note.
        for (what, needle) in [
            ("box", r#"<div class="code-box">"#.to_string()),
            (
                "toggle",
                escape(sounding_web_app::copy::create_form::spoken_toggle()),
            ),
            (
                "note",
                escape(sounding_web_app::copy::create_form::link_privacy()),
            ),
        ] {
            assert!(fold.contains(&needle), "{what} under the fold: {fold}");
            assert!(
                !outside.contains(&needle),
                "{what} only under the fold: {outside}"
            );
        }
        // The spoken toggle is the fold's one checkbox: every Sounding
        // runs on the relay, so there is no transport to choose.
        assert_eq!(
            fold.matches(r#"type="checkbox""#).count(),
            1,
            "one checkbox under the fold: {fold}"
        );
        // The words are generated at render, not on opening; the box's
        // value is a property the ssr render does not carry, so that the
        // untouched code rides the link is `initiator.rs`'s own test
        // (`a_generated_code_rides_the_link_unopened`).
        assert!(html.contains(r#"class="button-quiet""#));
        assert!(html.contains(&escape(sounding_web_app::copy::landing::back())));
        assert!(html.contains(r#"<form class="create-form""#));
        assert!(html.contains(&format!(
            "<legend>{}</legend>",
            escape(sounding_web_app::copy::create_form::role_prompt())
        )));
        assert!(html.contains(&escape(sounding_web_app::copy::create_form::role_ceiling())));
        assert!(html.contains(&escape(sounding_web_app::copy::create_form::role_floor())));
        assert!(html.contains(r#"value="ceiling""#) && html.contains(r#"value="floor""#));
        // No expiry control anywhere: no select, no options, no label.
        assert!(!html.contains(r#"id="expiry""#), "{html}");
        assert!(!html.contains("<select"), "{html}");
        assert!(!html.contains("<option"), "{html}");
        assert!(!html.contains("Expires in"), "{html}");
        assert!(html.contains(r#"<div class="code-box">"#));
        assert!(html.contains(&escape(sounding_web_app::copy::code_box::heading())));
        // Default mode: the linked hint, no suggest control.
        assert!(html.contains(&escape(
            sounding_web_app::copy::create_form::code_hint_linked()
        )));
        assert!(!html.contains(&escape(sounding_web_app::copy::create_form::suggest_words())));
        assert!(html.contains(&escape(sounding_web_app::copy::create_form::spoken_toggle())));
        assert!(html.contains(&escape(sounding_web_app::copy::create_form::link_privacy())));
        assert!(html.contains(&escape(sounding_web_app::copy::create_form::submit())));
        assert!(!html.contains(r#"class="error""#), "no error at rest");
    }

    /// The stub checkout — title, the one-knob price, the
    /// stub notice, exactly the two outcome buttons, no abandon
    /// control.
    #[cfg(not(feature = "accounting"))]
    #[test]
    fn the_stub_checkout_renders_two_buttons_and_no_abandon() {
        let html = stage_html(Stage::Checkout {
            data: response(SoundingState::Draft),
            code: "amber canyon".into(),
            spoken_mode: false,
            role: Some(Role::Ceiling),
        });
        assert!(html.contains(&h1(sounding_web_app::copy::checkout::title())));
        assert!(html.contains(&format!(
            r#"<p class="price">{}</p>"#,
            escape(sounding_web_app::copy::checkout::price())
        )));
        assert!(html.contains(r#"class="hint stub-notice""#));
        assert!(html.contains(&escape(sounding_web_app::copy::checkout::stub_notice())));
        assert!(html.contains(&escape(sounding_web_app::copy::checkout::succeed())));
        assert!(html.contains(&escape(sounding_web_app::copy::checkout::fail())));
        assert_eq!(
            html.matches("<button").count(),
            2,
            "two buttons, nothing else"
        );
    }

    /// The settle-error arm is honest — the inline line renders
    /// from the error signal, `role="alert"`.
    #[cfg(not(feature = "accounting"))]
    #[test]
    fn the_stub_checkout_renders_the_settle_error() {
        let html = (|| {
            view! {
                <StubCheckout
                    submitting=RwSignal::new(false)
                    error=RwSignal::new(Some(sounding_web_app::copy::checkout::error_settle().to_string()))
                    on_settle=Callback::new(|_: SettlementOutcome| {})
                />
            }
        })
        .to_html();
        assert!(html.contains(r#"class="error""#) && html.contains(r#"role="alert""#));
        assert!(html.contains(&escape(sounding_web_app::copy::checkout::error_settle())));
    }

    /// The payment-failed terminal — title, the honest VOID
    /// explanation, and the restart link.
    #[test]
    fn payment_failed_renders_the_honest_terminal() {
        let html = stage_html(Stage::PaymentFailed);
        assert!(html.contains(&h1(sounding_web_app::copy::payment_failed::title())));
        assert!(html.contains(&escape(
            sounding_web_app::copy::payment_failed::explanation()
        )));
        assert!(html.contains(&format!(
            r#"<a href="/" class="restart">{}</a>"#,
            escape(sounding_web_app::copy::outcomes::restart())
        )));
    }

    /// The link page — the composed URL in the read-only box,
    /// the copy button, the code-rides hint, the shown-once warning,
    /// continue.
    #[test]
    fn the_link_page_renders_the_composed_url() {
        let html = stage_html(Stage::Link {
            data: response(SoundingState::Ready),
            code: "amber canyon".into(),
            spoken_mode: false,
            role: Some(Role::Ceiling),
        });
        assert!(html.contains(&h1(sounding_web_app::copy::link_page::title())));
        assert!(
            html.contains(r#"value="https://example.test/s/snd-1#S3cretT0ken.amber-canyon""#),
            "{html}"
        );
        assert!(html.contains(r#"class="invite-link""#));
        assert!(html.contains("readonly"));
        assert!(html.contains(&escape(sounding_web_app::copy::link_page::copy_button())));
        assert!(html.contains(&escape(
            sounding_web_app::copy::create_form::code_hint_linked()
        )));
        assert!(!html.contains(&escape(sounding_web_app::copy::link_page::link_omits_code())));
        assert!(html.contains(&format!(
            r#"<p class="warning">{}</p>"#,
            escape(sounding_web_app::copy::link_page::refresh_warning())
        )));
        assert!(html.contains(&escape(sounding_web_app::copy::link_page::continue_button())));
    }

    /// Spoken mode composes the bare link and says so.
    #[test]
    fn the_link_page_omits_the_code_in_spoken_mode() {
        let html = stage_html(Stage::Link {
            data: response(SoundingState::Ready),
            code: "amber canyon".into(),
            spoken_mode: true,
            role: Some(Role::Ceiling),
        });
        assert!(
            html.contains(r#"value="https://example.test/s/snd-1#S3cretT0ken""#),
            "{html}"
        );
        assert!(!html.contains("S3cretT0ken.amber"), "the words never ride");
        assert!(html.contains(&escape(sounding_web_app::copy::link_page::link_omits_code())));
    }

    /// The session stage hands its payload — data, code and the chosen
    /// role, no spoken_mode — to the injected session mount.
    #[test]
    fn the_session_stage_hands_off_its_payload() {
        let html = stage_html(Stage::Session {
            data: response(SoundingState::Ready),
            code: "amber canyon".into(),
            spoken_mode: false,
            role: Some(Role::Floor),
        });
        assert!(html.contains("session snd-1 amber canyon"), "{html}");
        assert!(html.contains("role=floor"), "{html}");
    }

    /// The credits stage renders nothing in the stub variant (accounting
    /// off).
    #[cfg(not(feature = "accounting"))]
    #[test]
    fn the_credits_stage_renders_nothing_in_the_stub_variant() {
        let html = stage_html(Stage::Credits);
        assert!(
            !html.contains(&escape(sounding_web_app::copy::create_form::tagline())),
            "{html}"
        );
        assert!(!html.contains("<h1"));
    }

    /// The Account stage renders nothing in the stub variant either.
    #[cfg(not(feature = "accounting"))]
    #[test]
    fn the_account_stage_renders_nothing_in_the_stub_variant() {
        let html = stage_html(Stage::Account);
        assert!(!html.contains("<h1"), "{html}");
    }
}

#[cfg(feature = "accounting")]
mod accounting {
    //! The accounting flow's screens: every `Step` kind through the detached
    //! step view, the shared account forms in each of their settled states, and
    //! the accounting shape's checkout and credits stage arms — the stub tests'
    //! twins on the other side of the checkout split.

    use super::{escape, h1};
    use leptos::prelude::*;
    use sounding_protocol::{Role, SoundingState};
    use sounding_web_app::accounting::{
        CheckoutStepView, FeedbackForm, FormState, OutOfCreditsState, detached_checkout_view,
    };
    use sounding_web_app::checkout_step::{AuthorizeErrorMessage, Step};
    use sounding_web_app::initiator::detached_initiator_view;
    use sounding_web_app::stage::{Account, Stage};

    fn step_html(step: Step) -> String {
        (move || detached_checkout_view(step.clone())).to_html()
    }

    fn response() -> sounding_protocol::CreateSoundingResponse {
        sounding_protocol::CreateSoundingResponse {
            sounding_id: "snd-1".into(),
            creator_key: "creator-key".into(),
            join_secret: "S3cretT0ken".into(),
            join_url: "https://example.test/s/snd-1".into(),
            state: SoundingState::Draft,
        }
    }

    /// The three entry-action steps render their status
    /// lines and nothing pressable.
    #[test]
    fn the_entry_action_steps_render_their_status_lines() {
        for (step, line) in [
            (
                Step::Verifying {
                    token: "tok".into(),
                },
                sounding_web_app::copy::accounting::verifying(),
            ),
            (
                Step::LoadingAccount,
                sounding_web_app::copy::accounting::loading_account(),
            ),
            (
                Step::Authorizing,
                sounding_web_app::copy::accounting::authorizing(),
            ),
        ] {
            let html = step_html(step);
            assert!(
                html.contains(&format!(r#"<p class="status">{}</p>"#, escape(line))),
                "{html}"
            );
            assert!(!html.contains("<button"), "{html}");
        }
    }

    /// The confirmation — the account line, the balance line in
    /// both number cases, and the one spend button.
    #[test]
    fn the_confirmation_renders_the_balance_and_the_spend_button() {
        let html = step_html(Step::Confirm {
            email: Some("initiator@example.test".into()),
            credits: 1,
        });
        assert!(html.contains(r#"class="account-line""#), "{html}");
        assert!(
            html.contains(&escape(&sounding_web_app::copy::accounting::signed_in_as(
                "initiator@example.test"
            )))
        );
        assert!(html.contains(&escape(sounding_web_app::copy::accounting::sign_out())));
        assert!(html.contains(&h1(sounding_web_app::copy::accounting::confirm_title())));
        assert!(html.contains(&escape(
            &sounding_web_app::copy::accounting::confirm_balance(1)
        )));
        assert!(html.contains(&escape(sounding_web_app::copy::accounting::confirm_button())));
        let html = step_html(Step::Confirm {
            email: None,
            credits: 3,
        });
        assert!(html.contains(&escape(
            &sounding_web_app::copy::accounting::confirm_balance(3)
        )));
        // The confirmation's account line renders no identity without an
        // email.
        assert!(!html.contains("Signed in as"), "{html}");
    }

    /// The email step — title, hint, the labelled address box,
    /// the submit; and the inline error arm from the form state.
    #[test]
    fn the_email_step_renders_the_form_and_its_error_arm() {
        let html = step_html(Step::Email);
        assert!(html.contains(&h1(sounding_web_app::copy::accounting::email_title())));
        assert!(html.contains(&format!(
            r#"<p class="hint">{}</p>"#,
            escape(sounding_web_app::copy::accounting::email_hint())
        )));
        assert!(html.contains(r#"for="accounting-email""#));
        assert!(html.contains(r#"id="accounting-email""#) && html.contains(r#"type="email""#));
        // The optional signup-code field, always shown, labelled, and
        // described by its hint.
        assert!(html.contains(r#"for="accounting-signup-code""#), "{html}");
        assert!(html.contains(r#"id="accounting-signup-code""#));
        assert!(html.contains(r#"aria-describedby="accounting-signup-code-hint""#));
        assert!(html.contains(&escape(
            sounding_web_app::copy::accounting::signup_code_hint()
        )));
        // The sign-in form is laid out like the other two account forms.
        assert!(html.contains(r#"<form class="account-form""#), "{html}");
        assert!(html.contains(&escape(sounding_web_app::copy::accounting::email_submit())));
        assert!(!html.contains(r#"class="error""#));
        let html = (move || {
            let form = FormState::new();
            form.error.set(Some(
                sounding_web_app::copy::accounting::error_email().to_string(),
            ));
            view! {
                <sounding_web_app::accounting::EmailStep
                    form=form
                    on_submit=Callback::new(|_| {})
                />
            }
        })
        .to_html();
        assert!(html.contains(r#"class="error""#) && html.contains(r#"role="alert""#));
        assert!(html.contains(&escape(sounding_web_app::copy::accounting::error_email())));
    }

    /// Check-email renders title + hint and nothing else — the
    /// magic-link navigation is the only way forward.
    #[test]
    fn check_email_renders_the_hint_and_stops() {
        let html = step_html(Step::CheckEmail);
        assert!(html.contains(&h1(sounding_web_app::copy::accounting::check_email_title())));
        assert!(html.contains(&escape(
            sounding_web_app::copy::accounting::check_email_hint()
        )));
        assert!(html.contains(&escape(
            sounding_web_app::copy::accounting::check_email_junk()
        )));
        assert!(html.contains(&escape(
            sounding_web_app::copy::accounting::check_email_new_here()
        )));
        assert!(
            !html.contains("<button") && !html.contains("<form"),
            "{html}"
        );
    }

    /// The verify-error — the approved line and its one control,
    /// "Request a new link".
    #[test]
    fn the_verify_error_offers_a_new_link() {
        let html = step_html(Step::VerifyError);
        assert!(html.contains(r#"class="error""#) && html.contains(r#"role="alert""#));
        assert!(html.contains(&escape(sounding_web_app::copy::accounting::error_verify())));
        assert!(html.contains(&escape(
            sounding_web_app::copy::accounting::request_new_link()
        )));
    }

    /// The account-error — the network line and the retry.
    #[test]
    fn the_account_error_offers_retry() {
        let html = step_html(Step::AccountError);
        assert!(html.contains(&escape(sounding_web_app::copy::accounting::error_network())));
        assert!(html.contains(&escape(sounding_web_app::copy::accounting::retry())));
    }

    /// The authorize errors resolve their copy keys, and only the
    /// retryable one renders the retry control.
    #[test]
    fn only_the_retryable_authorize_error_renders_retry() {
        let html = step_html(Step::AuthorizeError {
            message: AuthorizeErrorMessage::SettleUnavailable,
            retryable: true,
        });
        assert!(html.contains(&escape(
            sounding_web_app::copy::accounting::error_settle_unavailable()
        )));
        assert!(
            html.contains(&escape(sounding_web_app::copy::accounting::retry())),
            "{html}"
        );
        let html = step_html(Step::AuthorizeError {
            message: AuthorizeErrorMessage::WrongState,
            retryable: false,
        });
        assert!(html.contains(&escape(
            sounding_web_app::copy::accounting::error_wrong_state()
        )));
        assert!(!html.contains("<button"), "nothing to press — {html}");
        let html = step_html(Step::AuthorizeError {
            message: AuthorizeErrorMessage::Other,
            retryable: false,
        });
        assert!(html.contains(&escape(
            sounding_web_app::copy::accounting::error_authorize()
        )));
    }

    /// The out-of-credits screen — the approved block
    /// and both shared forms, one implementation each.
    #[test]
    fn out_of_credits_composes_the_approved_block_and_both_forms() {
        let html = step_html(Step::OutOfCredits);
        assert!(html.contains(&h1(
            sounding_web_app::copy::accounting::out_of_credits_title()
        )));
        assert!(html.contains(&escape(
            sounding_web_app::copy::accounting::out_of_credits_body()
        )));
        assert!(html.contains(&escape(sounding_web_app::copy::accounting::redeem_heading())));
        assert!(html.contains(r#"id="signup-code""#) && html.contains(r#"for="signup-code""#));
        assert!(html.contains(&escape(sounding_web_app::copy::accounting::redeem_button())));
        assert!(html.contains(&escape(
            sounding_web_app::copy::accounting::request_more_heading()
        )));
        assert!(html.contains(r#"id="requested-credits""#));
        assert!(html.contains(r#"id="feedback-message""#) && html.contains(r#"maxlength="1000""#));
        assert_eq!(html.matches(r#"class="account-form""#).count(), 2);
        // The identity line waits on the entry fetch.
        assert!(!html.contains("Signed in as"), "{html}");
    }

    /// The entry fetch's yield — the identity line, and an
    /// already-open ask replacing the whole feedback form with the
    /// arrived-later line.
    #[test]
    fn the_out_of_credits_identity_and_open_ask_render_from_state() {
        let html = (move || {
            let oc = OutOfCreditsState::new();
            oc.email.set(Some("initiator@example.test".into()));
            oc.ask_open.set(true);
            view! {
                <CheckoutStepView
                    step=RwSignal::new(Step::OutOfCredits)
                    on_event=Callback::new(|_| {})
                    on_sign_out=Callback::new(|()| {})
                    email_form=FormState::new()
                    on_request_link=Callback::new(|_| {})
                    code_not_applied=RwSignal::new(false)
                    redeem_form=FormState::new()
                    on_redeem=Callback::new(|_| {})
                    feedback_form=FormState::new()
                    feedback_sent=RwSignal::new(false)
                    on_feedback=Callback::new(|_| {})
                    oc=oc
                />
            }
        })
        .to_html();
        assert!(
            html.contains(&escape(&sounding_web_app::copy::accounting::signed_in_as(
                "initiator@example.test"
            )))
        );
        assert!(html.contains(&escape(sounding_web_app::copy::accounting::feedback_open())));
        assert!(
            !html.contains(&escape(
                sounding_web_app::copy::accounting::request_more_heading()
            )),
            "{html}"
        );
    }

    /// The feedback form's two settled lines — just-submitted
    /// beats arrived-later.
    #[test]
    fn the_feedback_form_settles_to_its_two_lines() {
        let sent_html = (move || {
            view! {
                <FeedbackForm
                    already_asked=Signal::derive(|| true)
                    sent=RwSignal::new(true)
                    form=FormState::new()
                    on_submit=Callback::new(|_| {})
                />
            }
        })
        .to_html();
        assert!(sent_html.contains(&escape(sounding_web_app::copy::accounting::feedback_sent())));
        assert!(!sent_html.contains(&escape(sounding_web_app::copy::accounting::feedback_open())));
        let open_html = (move || {
            view! {
                <FeedbackForm
                    already_asked=Signal::derive(|| true)
                    sent=RwSignal::new(false)
                    form=FormState::new()
                    on_submit=Callback::new(|_| {})
                />
            }
        })
        .to_html();
        assert!(open_html.contains(&escape(sounding_web_app::copy::accounting::feedback_open())));
        assert!(!open_html.contains("<form"), "{open_html}");
    }

    /// Accounting shape: the checkout stage mounts the accounting flow —
    /// with no verify token and no stored session (native builds read
    /// neither), that is the email step — and the stub never renders.
    #[test]
    fn the_checkout_stage_boots_the_accounting_flow() {
        let html = (move || {
            detached_initiator_view(
                Stage::Checkout {
                    data: response(),
                    code: "amber canyon".into(),
                    spoken_mode: false,
                    role: Some(Role::Ceiling),
                },
                None,
                None,
            )
        })
        .to_html();
        assert!(
            html.contains(&h1(sounding_web_app::copy::accounting::email_title())),
            "{html}"
        );
        assert!(
            !html.contains(&escape(sounding_web_app::copy::checkout::stub_notice())),
            "{html}"
        );
    }

    /// Accounting shape: the credits stage renders the shared
    /// screen over the lifted account — back control, the approved
    /// block, both forms, and the identity line.
    #[test]
    fn the_credits_stage_renders_the_shared_screen() {
        let html = (move || {
            detached_initiator_view(
                Stage::Credits,
                Some(Account {
                    email: "initiator@example.test".into(),
                    credits: 0,
                    feedback_pending: false,
                }),
                None,
            )
        })
        .to_html();
        assert!(
            html.contains(&escape(sounding_web_app::copy::landing::back())),
            "{html}"
        );
        assert!(html.contains(&h1(
            sounding_web_app::copy::accounting::out_of_credits_title()
        )));
        assert!(html.contains(&escape(
            sounding_web_app::copy::accounting::out_of_credits_body()
        )));
        assert!(
            html.contains(&escape(&sounding_web_app::copy::accounting::signed_in_as(
                "initiator@example.test"
            )))
        );
        assert!(html.contains(&escape(sounding_web_app::copy::accounting::redeem_heading())));
        assert!(html.contains(&escape(
            sounding_web_app::copy::accounting::request_more_heading()
        )));
    }
}

/// The consent gate's load states: loading, and both approved
/// error hints under the one error title.
#[test]
fn consent_load_states_render() {
    let loading = consent_html(ConsentState::Loading);
    assert!(loading.contains(&escape(sounding_web_app::copy::consent::loading())));

    let error = consent_html(ConsentState::Error {
        message: sounding_web_app::copy::consent::error_invalid().to_string(),
        retryable: false,
    });
    assert!(error.contains(&h1(sounding_web_app::copy::consent::error_title())));
    assert!(error.contains(&escape(sounding_web_app::copy::consent::error_invalid())));

    let declined = consent_html(ConsentState::Declined);
    assert!(declined.contains(&escape(sounding_web_app::copy::outcomes::abandoned_title())));
}

/// The stopped-before-join screening: each state to its own
/// honest screen, DRAFT to keep-the-link, VOID to never-live.
#[test]
fn consent_screens_stopped_soundings() {
    for (state, needle) in [
        (
            SoundingState::Expired,
            sounding_web_app::copy::outcomes::expired_title(),
        ),
        (
            SoundingState::Cancelled,
            sounding_web_app::copy::outcomes::cancelled_title(),
        ),
        (
            SoundingState::Abandoned,
            sounding_web_app::copy::outcomes::abandoned_title(),
        ),
        (
            SoundingState::Completed,
            sounding_web_app::copy::outcomes::completed_title(),
        ),
        (
            SoundingState::Partial,
            sounding_web_app::copy::outcomes::partial_ended_title(),
        ),
        (
            SoundingState::Void,
            sounding_web_app::copy::outcomes::void_title(),
        ),
        (
            SoundingState::Draft,
            sounding_web_app::copy::consent::not_ready_title(),
        ),
    ] {
        let html = consent_html(ConsentState::Loaded(info(state)));
        assert!(html.contains(&escape(needle)), "{state:?}: {html}");
    }
}

/// The consent details: action first — title, the role-flipped
/// lede, both controls, the three link-outs, the countdown, the
/// no-vouch fine print.
#[test]
fn consent_details_render_action_first() {
    let html = consent_html(ConsentState::Loaded(info(SoundingState::Ready)));
    assert!(html.contains(&h1(sounding_web_app::copy::consent::title())));
    assert!(
        html.contains(&escape(&sounding_web_app::copy::consent::intro(
            Role::Ceiling,
            Role::Floor
        )))
    );
    assert!(html.contains(&escape(sounding_web_app::copy::consent::join())));
    assert!(html.contains(&escape(sounding_web_app::copy::consent::decline())));
    assert!(html.contains(r#"class="button-quiet""#));
    assert!(html.contains(&escape(sounding_web_app::copy::consent::retention())));
    assert!(html.contains(&format!(
        r#"<a href="/about/privacy">{}</a>"#,
        escape(sounding_web_app::copy::links::what_we_store())
    )));
    assert!(html.contains(&format!(
        r#"<a href="/about/security">{}</a>"#,
        escape(sounding_web_app::copy::links::how_this_works())
    )));
    assert!(html.contains(r#"target="_blank""#));
    assert!(html.contains("This Sounding expires in 4 min."), "{html}");
    assert!(html.contains(&escape(sounding_web_app::copy::consent::no_vouch())));
    assert!(html.contains(&escape(sounding_web_app::copy::consent::repeat_caution())));
}

// ---- the trace drawer -------------------------------------------------

use sounding_web_app::app::trace_visible;
use sounding_web_run::trace::{TraceDir, TraceRecord};
use sounding_web_run_ui::drawer::{PipeWords, ProtocolTrace, TraceDrawerState};
use sounding_web_run_ui::trace_view::{narration_input, narration_output, narration_sealed};

fn drawer_html(records: Vec<TraceRecord>, state: TraceDrawerState) -> String {
    (move || {
        let records = records.clone();
        view! {
            <ProtocolTrace words=PipeWords::relay()
                records=Signal::derive(move || records.clone())
                state=state
            />
        }
    })
    .to_html()
}

fn wire(dir: TraceDir, t_ms: f64, seq: u64, bytes: usize) -> TraceRecord {
    TraceRecord::Wire {
        dir,
        t_ms,
        seq,
        bytes,
        prefix: vec![0xAB, 0xCD],
    }
}

fn engine_ev(dir: TraceDir, phase: &str, plain_len: usize) -> TraceRecord {
    TraceRecord::Engine {
        dir,
        t_ms: 0.0,
        phase: phase.to_string(),
        plain_len,
        prefix: vec![0x01, 0x02, 0x03],
    }
}

/// A small scripted run: two handshake frames, one preprocessing
/// stretch, the input/output tail, and a control frame — enough to
/// exercise every row kind and all four section headers.
fn scripted_run() -> Vec<TraceRecord> {
    let mut records = vec![
        TraceRecord::Control {
            dir: TraceDir::Send,
            t_ms: 0.0,
            kind: "hello".into(),
        },
        wire(TraceDir::Send, 1.0, 0, 33),
        wire(TraceDir::Recv, 2.0, 0, 33),
        wire(TraceDir::Send, 3.0, 1, 32),
        wire(TraceDir::Recv, 4.0, 1, 32),
    ];
    for i in 0..4u64 {
        records.push(engine_ev(TraceDir::Send, "fabitn", 1_000));
        records.push(wire(TraceDir::Send, 5.0 + i as f64, 2 + i, 1_016));
    }
    records.push(engine_ev(TraceDir::Send, "masked inputs", 50));
    records.push(wire(TraceDir::Send, 10.0, 6, 66));
    records.push(engine_ev(TraceDir::Send, "lambda", 20));
    records.push(wire(TraceDir::Send, 11.0, 7, 36));
    records
}

/// The drawer rides exactly the four screens where the
/// interesting frames flow, and no other.
#[test]
fn the_drawer_is_visible_on_exactly_the_four_screens() {
    let visible = [
        Screen::Run(RunScreen::ConfirmWaiting),
        Screen::Run(RunScreen::BoundEntry {
            role: Role::Ceiling,
            retried: false,
        }),
        Screen::Run(RunScreen::Computing),
        Screen::Run(RunScreen::Result {
            deal_possible: true,
            sas: None,
        }),
    ];
    for screen in &visible {
        assert!(trace_visible(screen), "{screen:?}");
    }
    let hidden = [
        Screen::Connecting,
        Screen::Reconnecting,
        Screen::Lobby {
            peer_present: false,
            expires_in_seconds: None,
        },
        Screen::Run(RunScreen::ConfirmEntry),
        Screen::Run(RunScreen::CodeMismatch { can_retry: true }),
        Screen::Run(RunScreen::CodeLocked),
        Screen::Partial,
        Screen::Withheld,
        Screen::EndedAfterRelease,
        Screen::Expired,
        Screen::Abandoned,
        Screen::Cancelled,
        Screen::Run(RunScreen::Deviation),
        Screen::Run(RunScreen::OutOfDate),
        Screen::Error,
    ];
    for screen in &hidden {
        assert!(!trace_visible(screen), "{screen:?}");
    }
}

/// Collapsed by default: the drawer's whole DOM is the one quiet
/// toggle, however much the bus already holds — arriving records never
/// open it (the "never auto-expands" pin's static half).
#[test]
fn the_drawer_collapses_to_a_single_toggle() {
    let html = drawer_html(scripted_run(), TraceDrawerState::new());
    assert!(html.contains(r#"aria-expanded="false""#), "{html}");
    assert!(html.contains(&escape(sounding_web_app::copy::trace::show())));
    assert!(html.contains("▸"));
    assert!(!html.contains("trace-log"), "no log while collapsed");
    assert!(!html.contains("trace-tally"), "no tallies while collapsed");
    assert!(!html.contains(&escape(sounding_web_app::copy::trace::hint())));
}

/// Expanded over the scripted run: the four section headers in order,
/// the coalesced burst with its bar, all three narration lines, the
/// control row with its courtesy note, and both tally panels — with
/// the honest-copy rule pinned: "this is what our server sees" is the
/// claim, "nobody can intercept" appears nowhere.
#[test]
fn the_expanded_drawer_tells_the_whole_story() {
    let html = drawer_html(scripted_run(), TraceDrawerState::expanded_for_tests());
    assert!(html.contains(r#"aria-expanded="true""#));
    assert!(html.contains(&escape(sounding_web_app::copy::trace::hide())));
    assert!(html.contains(&escape(sounding_web_app::copy::trace::hint())));
    assert!(html.contains(&escape(sounding_web_app::copy::trace::transport_relay())));

    let headers = [
        sounding_web_app::copy::trace::phase_handshake(),
        sounding_web_app::copy::trace::phase_fpre(),
        sounding_web_app::copy::trace::phase_input(),
        sounding_web_app::copy::trace::phase_output(),
    ];
    let mut at = 0;
    for header in headers {
        let needle = format!(r#"<div class="trace-phase">{}</div>"#, escape(header));
        let found = html[at..].find(&needle).unwrap_or_else(|| {
            panic!("missing or out of order: {header}");
        });
        at += found + needle.len();
    }

    assert!(
        html.contains(&escape(&sounding_web_app::copy::trace::burst_label(
            4, "4 KB"
        )))
    );
    assert!(html.contains("▰▰▰▰"), "one bar cell per coalesced frame");
    for line in [narration_sealed(), narration_input(), narration_output()] {
        assert!(html.contains(&escape(line)), "{line}");
    }
    assert!(html.contains("hello"));
    assert!(html.contains(&escape(sounding_web_app::copy::trace::control_note())));
    assert!(html.contains(&escape(sounding_web_app::copy::trace::tally_seen_title())));
    assert!(html.contains(&escape(sounding_web_app::copy::trace::tally_never_title())));
    assert!(
        html.contains(&escape(&sounding_web_app::copy::trace::tally_seen_frames(
            10, "4 KB"
        )))
    );
    assert!(html.contains(&escape(sounding_web_app::copy::trace::tally_never_bound())));

    let lower = html.to_lowercase();
    assert!(
        !lower.contains("nobody can intercept"),
        "the honest-copy rule: no claim the product cannot make"
    );
    assert!(!html.contains("<input"), "no conduit for a code or a Bound");
}

/// The two-layer peel on a pre-opened sealed row: envelope, ciphertext
/// and plaintext layers with the byte arithmetic from the pushed
/// numbers — and the handshake detail on a pre-opened seq-0 row.
#[test]
fn the_peel_renders_the_arithmetic_from_the_pushed_numbers() {
    // Row indexes over the derived display rows: 0 control, 1..=4 the
    // handshake frames, 5 the sealed narration line, 6 the burst, 7 the
    // input narration, 8 the input frame, 9 the output frame, 10 the
    // output narration. Open the seq-0 frame and the input frame.
    let html = drawer_html(
        scripted_run(),
        TraceDrawerState::expanded_for_tests().with_open_rows_for_tests([1, 8]),
    );
    assert!(
        html.contains(&escape(&sounding_web_app::copy::trace::handshake_detail(
            0, "33 B", 2
        ))),
        "the one-layer handshake story: {html}"
    );
    assert!(html.contains(&escape(sounding_web_app::copy::trace::layer0_tag())));
    assert!(html.contains(&escape(&sounding_web_app::copy::trace::layer0(6, 0, 9))));
    assert!(html.contains(&escape(&sounding_web_app::copy::trace::layer1("66 B"))));
    assert!(
        html.contains(&escape(&sounding_web_app::copy::trace::layer2(
            "masked inputs",
            "50",
            16
        )))
    );
    assert!(html.contains("ab cd"), "the prefix is hex and nothing else");
    assert!(html.contains("01 02 03"));
}

/// A signup code that did not apply is said, once, as a status line — and
/// nothing is said when it did, or when there was none.
#[cfg(feature = "accounting")]
#[test]
fn a_signup_code_that_did_not_apply_is_said_plainly() {
    let said = (|| {
        view! { <sounding_web_app::accounting::CodeNotApplied flag=RwSignal::new(true) /> }
    })
    .to_html();
    assert!(said.contains(r#"role="status""#), "{said}");
    assert!(said.contains(&escape(
        sounding_web_app::copy::accounting::signup_code_not_applied()
    )));
    let silent = (|| {
        view! { <sounding_web_app::accounting::CodeNotApplied flag=RwSignal::new(false) /> }
    })
    .to_html();
    assert!(!silent.contains(&escape(
        sounding_web_app::copy::accounting::signup_code_not_applied()
    )));
}

#[cfg(feature = "accounting")]
mod account_screen {
    //! The Account screen (`docs/api-keys.md`): identity,
    //! balance and the API keys panel in each of its states, through the
    //! detached screen and through the initiator's stage switch.

    use super::{escape, h1};
    use leptos::prelude::*;
    use sounding_web_app::account::{KeyRow, KeysState, MintedKey, detached_account_view};
    use sounding_web_app::copy::accounting as copy;
    use sounding_web_app::initiator::detached_initiator_view;
    use sounding_web_app::stage::{Account, Stage};

    fn account() -> Account {
        Account {
            email: "keys@example.test".into(),
            credits: 4,
            feedback_pending: false,
        }
    }

    fn live() -> KeyRow {
        KeyRow {
            id: "key_LIVE000000000000".into(),
            label: "laptop <script>".into(),
            created_on: "2026-11-20".into(),
            last_used_on: Some("2026-11-24".into()),
            revoked_on: None,
        }
    }

    fn unused() -> KeyRow {
        KeyRow {
            id: "key_UNUSED0000000000".into(),
            label: "spare".into(),
            created_on: "2026-11-21".into(),
            last_used_on: None,
            revoked_on: None,
        }
    }

    fn gone() -> KeyRow {
        KeyRow {
            id: "key_GONE000000000000".into(),
            label: "old house".into(),
            created_on: "2026-11-01".into(),
            last_used_on: Some("2026-11-02".into()),
            revoked_on: Some("2026-11-03".into()),
        }
    }

    fn screen(keys: KeysState, minted: Option<MintedKey>, confirming: Option<String>) -> String {
        (move || {
            detached_account_view(
                Some(account()),
                keys.clone(),
                minted.clone(),
                confirming.clone(),
            )
        })
        .to_html()
    }

    /// The account line on the landing offers the Account screen.
    #[test]
    fn the_account_line_offers_the_account_screen() {
        let html =
            (move || detached_initiator_view(Stage::Landing, Some(account()), None)).to_html();
        assert!(html.contains(&escape(copy::account_open())), "{html}");
    }

    /// The screen: identity, back, heading, balance, and the keys — each with
    /// its dates, a Revoke on the live ones only, and the form to make one.
    /// No secret anywhere, and a name is text, not markup.
    #[test]
    fn the_account_screen_lists_keys_with_their_state() {
        let html = screen(
            KeysState::Loaded(vec![live(), unused(), gone()]),
            None,
            None,
        );
        assert!(
            html.contains(&escape(&copy::signed_in_as("keys@example.test"))),
            "{html}"
        );
        assert!(html.contains(&escape(sounding_web_app::copy::landing::back())));
        assert!(html.contains(&h1(copy::account_title())), "{html}");
        assert!(html.contains(&escape(&copy::soundings_left(4))), "{html}");
        assert!(html.contains(&escape(copy::keys_title())));
        assert!(html.contains(&escape(copy::keys_intro())));
        assert!(html.contains(&escape("laptop <script>")), "{html}");
        assert!(
            !html.contains("laptop <script>"),
            "a name rendered as markup"
        );
        assert!(html.contains(&escape(&copy::key_made("2026-11-20"))));
        assert!(html.contains(&escape(&copy::key_last_used("2026-11-24"))));
        assert!(html.contains(&escape(copy::key_never_used())));
        assert!(html.contains(&escape(&copy::key_revoked("2026-11-03"))));
        assert_eq!(
            html.matches(&format!(">{}<", escape(copy::key_revoke())))
                .count(),
            2,
            "a Revoke on each live key and none on the revoked one: {html}"
        );
        assert!(html.contains(&escape(copy::key_name_label())));
        assert!(html.contains(&escape(copy::key_mint())));
        assert!(!html.contains("sndk_"), "a secret on the list: {html}");
    }

    /// While loading, failed, or empty, the panel says which.
    #[test]
    fn the_keys_panel_says_loading_failed_or_none() {
        assert!(screen(KeysState::Loading, None, None).contains(&escape(copy::keys_loading())));
        assert!(screen(KeysState::Failed, None, None).contains(&escape(copy::error_keys_load())));
        assert!(screen(KeysState::Loaded(vec![]), None, None).contains(&escape(copy::keys_none())));
    }

    /// A key just made: its name, the warning, the secret, and the button that
    /// puts it away.
    #[test]
    fn a_new_key_shows_its_secret_once_with_the_warning() {
        let html = screen(
            KeysState::Loaded(vec![unused()]),
            Some(MintedKey {
                label: "spare".into(),
                secret: "sndk_THE-SECRET".into(),
            }),
            None,
        );
        assert!(
            html.contains(&escape(&copy::key_secret_title("spare"))),
            "{html}"
        );
        assert!(html.contains(&escape(copy::key_secret_warning())));
        assert!(html.contains("<code>sndk_THE-SECRET</code>"), "{html}");
        assert!(html.contains(&escape(copy::key_secret_done())));
    }

    /// Revoke asks first: the key awaiting a yes shows the question and both
    /// answers instead of its Revoke button; the others keep theirs.
    #[test]
    fn revoke_asks_before_it_revokes() {
        let html = screen(
            KeysState::Loaded(vec![live(), unused()]),
            None,
            Some("key_UNUSED0000000000".into()),
        );
        assert!(
            html.contains(&escape(&copy::key_revoke_confirm("spare"))),
            "{html}"
        );
        assert!(html.contains(&escape(copy::key_revoke_yes())));
        assert!(html.contains(&escape(copy::key_revoke_no())));
        assert_eq!(
            html.matches(&format!(">{}<", escape(copy::key_revoke())))
                .count(),
            1,
            "only the other key still offers Revoke: {html}"
        );
    }

    /// The initiator's stage switch mounts the screen for the Account stage.
    #[test]
    fn the_account_stage_renders_the_screen() {
        let html =
            (move || detached_initiator_view(Stage::Account, Some(account()), None)).to_html();
        assert!(html.contains(&h1(copy::account_title())), "{html}");
        assert!(html.contains(&escape(copy::keys_loading())), "{html}");
    }
}

// ---- the logo while the result is computed (decided 2026-11-27) ----------

/// Under the status line, the Computing screen plays the logo's ping
/// (styles.css), hidden from a screen reader, which hears the status line;
/// the echo is not yet playing, since no result is in.
#[test]
fn the_computing_screen_plays_the_logo_under_its_status_line() {
    let html = session_html(Screen::Run(RunScreen::Computing), "");
    let heading = html.find(r#"class="status""#).expect("the status line");
    let logo = html
        .find(r#"<div class="computing-logo">"#)
        .unwrap_or_else(|| panic!("no logo: {html}"));
    assert!(heading < logo, "{html}");
    assert!(
        html[logo..].contains(r#"aria-hidden="true" class="logo logo-hero">"#),
        "{html}"
    );
    let result = session_html(
        Screen::Run(RunScreen::Result {
            deal_possible: true,
            sas: None,
        }),
        "",
    );
    assert!(!result.contains("logo-hero"), "{result}");
}
