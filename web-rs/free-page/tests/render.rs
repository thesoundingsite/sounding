//! The free page's screens, rendered. Under the `ssr` feature.
#![cfg(feature = "ssr")]

use leptos::prelude::*;
use sounding_protocol_core::Party;
use sounding_web_copy::en::free as copy;
use sounding_web_driver::peer::IceServers;
use sounding_web_free::pairing::Deployment;
use sounding_web_free::report::{ConnectionReport, ExchangeKind, Flow};
use sounding_web_free::session::{Failure, FreeScreen, PairingScreen, free_inputs};
use sounding_web_free_page::{
    CreateView, DisclosureView, Entry, FailureView, PrivacyView, SecurityView, SessionView,
    compose_fragment, entry_for,
};

fn html(render: impl FnOnce() -> AnyView + 'static) -> String {
    let owner = Owner::new();
    owner.set();
    render().to_html()
}

// Rendered markup escapes apostrophes; these compare on the words around them.
fn contains(html: &str, text: &str) -> bool {
    html.replace("&#x27;", "'").contains(text)
}

const PAID: &str = "https://example.test/";

/// The STUN choice's legend and options, on both screens.
const STUN_LABELS: [&str; 4] = [
    copy::CREATE_STUN_LEGEND,
    copy::CREATE_STUN_CLOUDFLARE,
    copy::CREATE_STUN_NEXTCLOUD,
    copy::CREATE_STUN_STUNPROTOCOL,
];

#[test]
fn the_entry_comes_from_the_path_and_the_hash() {
    assert_eq!(entry_for("/free/", ""), Entry::Create);
    assert_eq!(entry_for("/free/", "#"), Entry::Create);
    // The about pages are directories, with or without their index.html.
    assert_eq!(entry_for("/free/about/privacy/", ""), Entry::Privacy);
    assert_eq!(
        entry_for("/free/about/privacy/index.html", ""),
        Entry::Privacy
    );
    assert_eq!(entry_for("/free/about/security/", ""), Entry::Security);
    assert_eq!(entry_for("/about/security/index.html", ""), Entry::Security);
    // The retired address is not a page any more.
    assert_eq!(entry_for("/free/privacy.html", ""), Entry::Create);
    assert_eq!(entry_for("/free/", "#!!!"), Entry::BadLink);
    let Entry::Join { host, fragment } = entry_for("/free/", "#tc301a.ipn.dev/abc123.amber-canyon")
    else {
        panic!("a joiner");
    };
    assert_eq!(host, "tc301a.ipn.dev");
    assert_eq!(fragment.join_secret, "abc123");
    assert_eq!(fragment.code.as_deref(), Some("amber canyon"));
    assert!(matches!(
        entry_for("/free/", "#127.0.0.1:7782/abc123"),
        Entry::Join { host, fragment } if host == "127.0.0.1:7782" && fragment.code.is_none()
    ));
    // A link without its server is not one this page made.
    assert_eq!(entry_for("/free/", "#abc123.amber-canyon"), Entry::BadLink);
}

#[test]
fn the_words_ride_the_link_only_when_they_should() {
    assert_eq!(
        compose_fragment("h.example", "abc", "amber canyon", false),
        ("h.example/abc.amber-canyon".to_string(), true)
    );
    assert_eq!(
        compose_fragment("h.example", "abc", "amber canyon", true),
        ("h.example/abc".to_string(), false)
    );
    assert_eq!(
        compose_fragment("h.example", "abc", "hunter2!", false),
        ("h.example/abc".to_string(), false)
    );
    assert_eq!(
        compose_fragment("h.example", "abc", "", false),
        ("h.example/abc".to_string(), false)
    );
}

#[test]
fn the_joiner_sees_the_whole_disclosure_and_one_button() {
    let page = html(|| {
        view! {
            <DisclosureView
                on_consent=Callback::new(|_| {})
                host="derp.example.org".to_string()
                paid_url=Some(PAID.to_string())
            />
        }
        .into_any()
    });
    assert!(contains(&page, copy::DISCLOSURE_BODY), "{page}");
    assert!(
        page.contains("derp.example.org"),
        "the server it will meet at: {page}"
    );
    assert!(contains(&page, copy::DISCLOSURE_SUBMIT));
    assert!(contains(&page, copy::DISCLOSURE_PAID));
    assert!(page.contains(PAID), "the paid line links out");
    assert_eq!(page.matches("<button").count(), 1);
    // The joiner picks their own STUN server, tucked under More options.
    assert!(contains(
        &page,
        sounding_web_copy::en::create_form::MORE_OPTIONS
    ));
    for label in STUN_LABELS {
        assert!(contains(&page, label), "missing {label}: {page}");
    }
    assert_eq!(page.matches(r#"name="stun""#).count(), 3, "{page}");
}

#[test]
fn the_create_screen_says_what_the_press_shares_and_offers_spoken_words() {
    let page =
        html(|| view! { <CreateView on_create=Callback::new(|_| {}) paid_url=None /> }.into_any());
    assert!(contains(&page, copy::CREATE_DISCLOSURE), "{page}");
    assert!(contains(&page, copy::CREATE_SUBMIT));
    assert!(contains(
        &page,
        sounding_web_copy::en::create_form::SPOKEN_TOGGLE
    ));
    assert!(contains(&page, copy::CREATE_SERVERS_PUBLIC), "{page}");
    assert!(contains(&page, copy::CREATE_SERVERS_MAP));
    assert!(contains(&page, copy::CREATE_SERVERS_HOST));
    assert!(contains(&page, copy::CREATE_PAID));
    for label in STUN_LABELS {
        assert!(contains(&page, label), "missing {label}: {page}");
    }
    assert_eq!(page.matches(r#"name="stun""#).count(), 3, "{page}");
    // Without a deployment there is no link to the paid site: the only
    // anchors are the about pages, by relative path.
    assert!(!page.contains(r#"href="http"#), "{page}");
    let at = |link: String| {
        page.find(&link)
            .unwrap_or_else(|| panic!("{link} is missing: {page}"))
    };
    let how = at(format!(
        r#"<a href="./about/how/">{}</a>"#,
        sounding_web_copy::en::how_page::TITLE
    ));
    let security = at(format!(
        r#"<a href="./about/security/">{}</a>"#,
        copy::SECURITY_TITLE
    ));
    let privacy = at(format!(
        r#"<a href="./about/privacy/">{}</a>"#,
        copy::PRIVACY_TITLE
    ));
    assert!(how < security && security < privacy, "{page}");
}

#[test]
fn the_link_screen_shows_the_link_and_says_when_the_words_are_not_in_it() {
    let (inputs, _queue) = free_inputs();
    let page = html(move || {
        view! {
            <SessionView
                screen=RwSignal::new(FreeScreen::Pairing(PairingScreen::WaitingForJoiner))
                initial_code=String::new()
                party=Party::Initiator
                from_link=false
                inputs=inputs
                link=Some(("https://x/#abc".to_string(), false))
                paid_url=None
            />
        }
        .into_any()
    });
    assert!(page.contains("https://x/#abc"), "{page}");
    assert!(contains(&page, copy::WAITING_FOR_JOINER));
    assert!(contains(
        &page,
        sounding_web_copy::en::link_page::LINK_OMITS_CODE
    ));
}

#[test]
fn each_failure_says_what_the_approved_copy_says() {
    for (failure, title, hint, linked) in [
        (
            Failure::NoPath,
            copy::NO_PATH_TITLE,
            copy::NO_PATH_HINT,
            true,
        ),
        (
            Failure::NoRelay,
            copy::NO_RELAY_TITLE,
            copy::NO_RELAY_HINT,
            true,
        ),
        (Failure::Left, copy::LEFT_TITLE, copy::LEFT_HINT, false),
        (
            Failure::Dropped,
            copy::DROPPED_TITLE,
            copy::DROPPED_HINT,
            false,
        ),
        (
            Failure::EndedComparing,
            copy::ENDED_COMPARING_TITLE,
            sounding_web_copy::en::outcomes::PARTIAL_HINT,
            false,
        ),
    ] {
        let page = html(move || {
            view! { <FailureView failure=failure party=Party::Respondent paid_url=Some(PAID.to_string()) /> }.into_any()
        });
        assert!(contains(&page, title), "{page}");
        assert!(contains(&page, hint), "{page}");
        assert_eq!(page.contains(PAID), linked, "{failure:?}: {page}");
    }
}

#[test]
fn a_comparing_failure_never_claims_nothing_was_compared() {
    for party in [Party::Initiator, Party::Respondent] {
        let page = html(move || {
            view! { <FailureView failure=Failure::EndedComparing party=party paid_url=None /> }
                .into_any()
        });
        assert!(!page.contains("No numbers were compared"), "{page}");
    }
}

/// The creator learns first, so a comparison that ended mid-way never left
/// it without an answer the joiner has: its screen says no answer was made,
/// and never the joiner's "they may have seen the answer".
#[test]
fn a_comparing_failure_reads_differently_for_the_creator() {
    let creator = html(|| {
        view! { <FailureView failure=Failure::EndedComparing party=Party::Initiator paid_url=None /> }
            .into_any()
    });
    assert!(
        contains(&creator, copy::ENDED_COMPARING_HINT_CREATOR),
        "{creator}"
    );
    assert!(
        !contains(&creator, sounding_web_copy::en::outcomes::PARTIAL_HINT),
        "{creator}"
    );
}

#[test]
fn the_privacy_page_names_every_recipient() {
    let deployment = Deployment {
        derpmap: "https://map.test/derpmap.json".into(),
        ice: IceServers {
            stun_urls: vec!["stun:stun.test:3478".into()],
            ..IceServers::default()
        },
        ..Deployment::default()
    };
    let page = html(move || view! { <PrivacyView deployment=Some(deployment) /> }.into_any());
    assert!(page.contains("https://map.test/derpmap.json"), "{page}");
    // The map is a list of servers, not one: its own heading, not the
    // traffic view's.
    assert!(
        page.contains(sounding_web_copy::en::free_trace::PRIVACY_DERPMAP),
        "{page}"
    );
    assert!(
        !page.contains(&format!(
            "<h3>{}</h3>",
            sounding_web_copy::en::free_trace::RELAYS_HEADING
        )),
        "{page}"
    );
    assert!(page.contains("stun:stun.test:3478"), "{page}");
    for line in [
        copy::PRIVACY_ONE_LINER,
        copy::PRIVACY_OTHER_PARTY,
        copy::PRIVACY_RELAYS,
        copy::PRIVACY_STUN,
        copy::PRIVACY_HOST,
        copy::PRIVACY_FORWARDED,
        copy::PRIVACY_NO_SERVER,
        copy::PRIVACY_REPEAT,
    ] {
        assert!(contains(&page, line), "missing {line}: {page}");
    }
}

/// The about pages sit two directories down (about/privacy/,
/// about/security/), so their way back to the create form climbs out.
#[test]
fn the_about_pages_lead_back_to_the_create_form() {
    let back = format!(
        r#"<a href="../../" class="restart">{}</a>"#,
        copy::CREATE_TITLE
    );
    let privacy = html(|| view! { <PrivacyView deployment=None /> }.into_any());
    assert!(privacy.contains(&back), "{privacy}");
    let security = html(|| view! { <SecurityView /> }.into_any());
    assert!(security.contains(&back), "{security}");
}

/// The free security page: the hosted page's entries where they hold for
/// free too, and free's own where it differs.
#[test]
fn the_security_page_says_what_the_free_design_guarantees() {
    use sounding_web_copy::en::security as hosted;
    let page = html(|| view! { <SecurityView /> }.into_any());
    for line in [
        copy::SECURITY_TITLE,
        copy::SECURITY_INTRO,
        hosted::THREAT_TITLE,
        hosted::THREAT_COUNTERPARTY,
        copy::SECURITY_THREAT_INTRODUCERS,
        copy::SECURITY_THREAT_NETWORK,
        hosted::THREAT_ADDRESS,
        hosted::THREAT_REPEAT,
        copy::SECURITY_WORDS_TITLE,
        hosted::WORDS_EXPLAINER,
        copy::SECURITY_HONEST_LIMITATION,
        hosted::FAIRNESS_TITLE,
        copy::SECURITY_FAIRNESS_EXPLAINER,
        hosted::CLAIMS_TITLE,
        copy::SECURITY_CLAIMS_NO_INTERCEPTION,
        hosted::CLAIMS_NO_SIMULTANEOUS,
        copy::SECURITY_CLAIMS_FINGERPRINT,
    ] {
        assert!(contains(&page, line), "missing {line}: {page}");
    }
    // The hosted page's server-specific lines have no place here.
    for hosted_only in [
        hosted::THREAT_RELAY_HONEST,
        hosted::THREAT_RELAY_MALICIOUS,
        hosted::HONEST_LIMITATION,
        hosted::FAIRNESS_EXPLAINER,
    ] {
        assert!(!contains(&page, hosted_only), "{hosted_only}: {page}");
    }
}

mod traffic {
    use sounding_peer::SignalPayload;
    use sounding_web_driver::path::PathDetail;
    use sounding_web_free_page::traffic::{ReportView, report_sections};

    use super::*;

    const THEIR_ADDRESS: &str = "203.0.113.99";

    fn candidate(address: &str, kind: &str) -> SignalPayload {
        SignalPayload::Candidate {
            candidate: format!("candidate:1 1 udp 1 {address} 5 typ {kind}"),
            sdp_mid: None,
            sdp_m_line_index: None,
        }
    }

    fn report() -> ConnectionReport {
        let report = ConnectionReport::for_deployment(&Deployment {
            ice: IceServers {
                stun_urls: vec!["stun:a".into(), "stun:b".into()],
                ..IceServers::default()
            },
            ..Deployment::default()
        });
        report.relay_opening("wss://derp.test/derp");
        report.relay_opened(0);
        report.exchanged(ExchangeKind::Offer, Flow::Sent, 2048);
        report.shared(&[candidate("192.0.2.1", "srflx")]);
        report.received(&[candidate(THEIR_ADDRESS, "host")]);
        report
    }

    #[test]
    fn the_report_shows_your_address_and_never_theirs() {
        let state = report().snapshot();
        let rendered = format!("{:?}", report_sections(&state));
        assert!(
            rendered.contains("192.0.2.1 · your public address"),
            "{rendered}"
        );
        assert!(
            rendered.contains("their device on its network, IPv4"),
            "{rendered}"
        );
        assert!(!rendered.contains(THEIR_ADDRESS), "{rendered}");
    }

    #[test]
    fn the_other_sides_rows_describe_them_not_you() {
        let report = report();
        report.received(&[candidate("198.51.100.7", "srflx")]);
        report.path(Some(PathDetail {
            local_type: "host".into(),
            remote_type: "srflx".into(),
            family: None,
            protocol: None,
            stun_answered: vec![],
        }));
        let rendered = format!("{:?}", report_sections(&report.snapshot()));
        assert!(
            rendered.contains("their public address, IPv4"),
            "{rendered}"
        );
        assert!(
            rendered.contains("you: this device on its network · them: their public address"),
            "{rendered}"
        );
    }

    #[test]
    fn asked_and_answered_stay_apart() {
        let report = report();
        let rendered = format!("{:?}", report_sections(&report.snapshot()));
        assert!(
            rendered.contains("Asked (each may see your address): stun:a, stun:b"),
            "{rendered}"
        );
        assert!(
            rendered.contains("Answered, as this browser reports it: not connected yet"),
            "{rendered}"
        );
        report.path(Some(PathDetail {
            local_type: "srflx".into(),
            remote_type: "prflx".into(),
            family: None,
            protocol: Some("udp".into()),
            stun_answered: vec!["stun:b".into()],
        }));
        let rendered = format!("{:?}", report_sections(&report.snapshot()));
        assert!(
            rendered.contains("Answered, as this browser reports it: stun:b"),
            "{rendered}"
        );
        assert!(
            rendered.contains(
                "you: your public address · them: an address you saw them from · not reported · UDP"
            ),
            "{rendered}"
        );
    }

    #[test]
    fn not_connected_is_not_the_same_as_not_reported() {
        let report = report();
        let rendered = format!("{:?}", report_sections(&report.snapshot()));
        assert!(
            rendered.contains("(\"The connection in use\", [\"not connected yet\"])"),
            "{rendered}"
        );
        assert!(
            !rendered.contains("not reported by this browser"),
            "{rendered}"
        );
        report.connected();
        let rendered = format!("{:?}", report_sections(&report.snapshot()));
        assert!(
            rendered.contains("(\"The connection in use\", [\"not reported by this browser\"])"),
            "{rendered}"
        );
        assert!(
            rendered.contains("Answered, as this browser reports it: not reported by this browser"),
            "{rendered}"
        );
        assert!(!rendered.contains("not connected yet"), "{rendered}");
    }

    #[test]
    fn the_rendered_report_has_its_heading_and_copy_button() {
        let state = report().snapshot();
        let page = html(move || {
            view! {
                <ReportView
                    report=Signal::stored(state)
                    copied=RwSignal::new(false)
                    on_copy=Callback::new(|_| {})
                />
            }
            .into_any()
        });
        assert!(page.contains("How your browsers met"), "{page}");
        assert!(page.contains("Copy this report (no addresses)"), "{page}");
        assert!(page.contains("wss://derp.test/derp"), "{page}");
        assert!(!page.contains(THEIR_ADDRESS), "{page}");
    }
}

/// Once the creator has released (its `lambda` went, so the joiner can open
/// the result), an ending must not tell it that no answer was produced: the
/// joiner may have it. It reads as the hosted page's after-release ending.
#[test]
fn a_creator_that_released_is_never_told_no_answer_was_produced() {
    let creator = html(|| {
        view! { <FailureView failure=Failure::EndedAfterRelease party=Party::Initiator paid_url=None /> }
            .into_any()
    });
    assert!(
        contains(
            &creator,
            sounding_web_copy::en::outcomes::ENDED_AFTER_RELEASE_HINT
        ),
        "{creator}"
    );
    assert!(
        !contains(&creator, copy::ENDED_COMPARING_HINT_CREATOR),
        "{creator}"
    );
    let joiner = html(|| {
        view! { <FailureView failure=Failure::EndedAfterRelease party=Party::Respondent paid_url=None /> }
            .into_any()
    });
    assert!(
        contains(&joiner, sounding_web_copy::en::outcomes::PARTIAL_HINT),
        "{joiner}"
    );
}
