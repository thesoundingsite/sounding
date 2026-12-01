//! The free page's traffic view: paid's drawer, in free's words, with the
//! connection report above its log. Rendering only: the feeds are the
//! trace bus and `sounding_web_free::report`.
//!
//! The report holds this side's own addresses and never the other side's;
//! see that module for the rule.

use leptos::prelude::*;
use sounding_web_copy::free_trace as copy;
use sounding_web_driver::path::AddressFamily;
use sounding_web_free::report::{ExchangeKind, Flow, RelayState, ReportState};
use sounding_web_run::trace::TraceRecord;
use sounding_web_run_ui::drawer::{PipeWords, ProtocolTrace, TraceDrawerState};
use sounding_web_run_ui::format::fmt_bytes;

/// The drawer's words on a direct connection.
pub fn free_words() -> PipeWords {
    PipeWords {
        transport: copy::transport,
        dir_ctl_send: copy::dir_ctl_send,
        dir_ctl_recv: copy::dir_ctl_recv,
        control_note: copy::control_note,
        layer0: copy::layer0,
        layer1_tag: copy::layer1_tag,
        layer1: copy::layer1,
        tally_seen_title: copy::tally_seen_title,
        tally_seen: |frames, bytes| vec![copy::tally_seen_frames(frames, bytes)],
        tally_never_title: copy::tally_never_title,
    }
}

/// What kind of address a candidate type means, in the given words for
/// host, server-reflexive and peer-reflexive, or the type itself for one
/// with no plain name.
fn kind_word(kind: &str, [host, srflx, prflx]: [&str; 3]) -> String {
    match kind {
        "host" => host,
        "srflx" => srflx,
        "prflx" => prflx,
        other => other,
    }
    .to_string()
}

/// A candidate of this side's, described for the person reading it.
fn candidate_word(kind: &str) -> String {
    kind_word(
        kind,
        [
            copy::candidate_host(),
            copy::candidate_srflx(),
            copy::candidate_prflx(),
        ],
    )
}

/// A candidate of the other side's.
fn their_candidate_word(kind: &str) -> String {
    kind_word(
        kind,
        [
            copy::their_candidate_host(),
            copy::their_candidate_srflx(),
            copy::their_candidate_prflx(),
        ],
    )
}

fn family_word(family: Option<AddressFamily>) -> &'static str {
    match family {
        Some(AddressFamily::Ipv4) => copy::family_ipv4(),
        Some(AddressFamily::Ipv6) => copy::family_ipv6(),
        None => copy::not_reported(),
    }
}

fn relay_word(state: RelayState) -> &'static str {
    match state {
        RelayState::Connecting => copy::relay_connecting(),
        RelayState::Connected => copy::relay_connected(),
        RelayState::Refused => copy::relay_refused(),
        RelayState::Closed => copy::relay_closed(),
    }
}

fn message_word(kind: ExchangeKind) -> &'static str {
    match kind {
        ExchangeKind::Hello => copy::message_hello(),
        ExchangeKind::Offer => copy::message_offer(),
        ExchangeKind::Answer => copy::message_answer(),
    }
}

fn flow_word(flow: Flow) -> &'static str {
    match flow {
        Flow::Sent => copy::flow_sent(),
        Flow::Received => copy::flow_received(),
    }
}

/// The report's lines, one section at a time, as plain strings: a section
/// with nothing to say is left out.
pub fn report_sections(state: &ReportState) -> Vec<(&'static str, Vec<String>)> {
    let relays = state
        .relays
        .iter()
        .map(|relay| format!("{} · {}", relay.url, relay_word(relay.state)))
        .collect();
    let introductions = state
        .exchange
        .iter()
        .map(|row| {
            format!(
                "{} · {} · {}",
                message_word(row.kind),
                flow_word(row.flow),
                copy::sealed(&fmt_bytes(row.sealed_bytes), row.count.into())
            )
        })
        .collect();
    let addresses = state
        .shared
        .iter()
        .map(|shared| {
            let kind = if shared.address.ends_with(".local") {
                copy::candidate_hidden().to_string()
            } else {
                candidate_word(&shared.candidate_type)
            };
            copy::address_row(&shared.address, &kind)
        })
        .collect();
    let offered = state
        .theirs
        .iter()
        .map(|theirs| {
            copy::offered_row(
                &their_candidate_word(&theirs.candidate_type),
                family_word(theirs.family),
            )
        })
        .collect();
    let unknown = || {
        if state.connected {
            copy::not_reported_by_browser()
        } else {
            copy::not_connected_yet()
        }
        .to_string()
    };
    let answered = state
        .path
        .as_ref()
        .map(|path| path.stun_answered.join(", "))
        .filter(|servers| !servers.is_empty())
        .unwrap_or_else(unknown);
    let stun = vec![
        copy::stun_asked(&state.stun_asked.join(", ")),
        copy::stun_answered(&answered),
    ];
    let path = vec![match &state.path {
        Some(path) => copy::path(
            &candidate_word(&path.local_type),
            &their_candidate_word(&path.remote_type),
            family_word(path.family),
            &path
                .protocol
                .as_deref()
                .map_or_else(|| copy::not_reported().to_string(), str::to_uppercase),
        ),
        None => unknown(),
    }];
    [
        (copy::relays_heading(), relays),
        (copy::introductions_heading(), introductions),
        (copy::addresses_heading(), addresses),
        (copy::offered_heading(), offered),
        (copy::stun_heading(), stun),
        (copy::path_heading(), path),
    ]
    .into_iter()
    .filter(|(_, lines): &(&str, Vec<String>)| !lines.is_empty())
    .collect()
}

/// The connection report: how the two browsers met.
#[component]
pub fn ReportView(
    report: Signal<ReportState>,
    copied: RwSignal<bool>,
    on_copy: Callback<String>,
) -> impl IntoView {
    view! {
        <div class="trace-report">
            <h3>{copy::report_heading()}</h3>
            {move || {
                report_sections(&report.get())
                    .into_iter()
                    .map(|(heading, lines)| {
                        view! {
                            <h4>{heading}</h4>
                            <ul>
                                {lines
                                    .into_iter()
                                    .map(|line| view! { <li>{line}</li> })
                                    .collect::<Vec<_>>()}
                            </ul>
                        }
                    })
                    .collect::<Vec<_>>()
            }}
            <button
                type="button"
                class="button-quiet"
                on:click=move |_| on_copy.run(report.get_untracked().as_text())
            >
                {move || if copied.get() { copy::copied() } else { copy::copy() }}
            </button>
        </div>
    }
}

/// The whole drawer.
#[component]
pub fn TrafficDrawer(
    records: Signal<Vec<TraceRecord>>,
    report: Signal<ReportState>,
    state: TraceDrawerState,
    copied: RwSignal<bool>,
    on_copy: Callback<String>,
) -> impl IntoView {
    let above_log = ViewFn::from(move || {
        view! { <ReportView report=report copied=copied on_copy=on_copy /> }
    });
    view! {
        <ProtocolTrace
            records=records
            state=state
            words=free_words()
            above_log=above_log
        />
    }
}
