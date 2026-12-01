//! The connection report (`docs/free-tier.md`, "The traffic view"): which DERP
//! server and STUN servers introduced the two browsers, what the introduction
//! carried, and the path they ended up on. Observational and in memory, like
//! the trace bus, and kept apart from it so paid's drawer is untouched.
//!
//! What it may hold is the rule that matters. **This side's own addresses** are
//! shown to this side, because they are what the disclosure said would be
//! shared. **The other side's addresses are never stored**: only each
//! candidate's type and family. Sealed content, the token, the key and the
//! topic are never in here, and [`ReportState::as_text`], which is made to be
//! pasted elsewhere, leaves out this side's addresses as well.

use std::cell::RefCell;
use std::rc::Rc;

use sounding_peer::SignalPayload;
use sounding_web_driver::path::{AddressFamily, PathDetail};

use crate::pairing::Deployment;

/// Where one DERP server's socket stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelayState {
    Connecting,
    Connected,
    Refused,
    Closed,
}

/// One DERP server's row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelayRow {
    pub url: String,
    pub state: RelayState,
}

/// One kind of introduction message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExchangeKind {
    Hello,
    Offer,
    Answer,
}

/// Which way a message went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    Sent,
    Received,
}

/// One message kind, one direction: its sealed size and how often.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExchangeRow {
    pub kind: ExchangeKind,
    pub flow: Flow,
    pub sealed_bytes: usize,
    pub count: u32,
}

/// One of this side's own addresses, as handed to the other side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedAddress {
    pub address: String,
    pub candidate_type: String,
    pub protocol: String,
}

/// One of the other side's candidates: deliberately no address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TheirCandidate {
    pub candidate_type: String,
    pub family: Option<AddressFamily>,
}

/// Everything the drawer renders.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReportState {
    pub relays: Vec<RelayRow>,
    pub exchange: Vec<ExchangeRow>,
    pub shared: Vec<SharedAddress>,
    pub theirs: Vec<TheirCandidate>,
    /// Every STUN server this deployment asks: each may see the address.
    pub stun_asked: Vec<String>,
    /// Whether the browsers have connected; the path can still be unknown
    /// after that, when the browser does not report it.
    pub connected: bool,
    pub path: Option<PathDetail>,
}

/// A candidate line's address, type and protocol.
fn parse_candidate(line: &str) -> Option<SharedAddress> {
    let fields: Vec<&str> = line.split_whitespace().collect();
    let typ = fields.iter().position(|field| *field == "typ")?;
    Some(SharedAddress {
        address: (*fields.get(4)?).to_string(),
        candidate_type: (*fields.get(typ + 1)?).to_string(),
        protocol: fields.get(2)?.to_ascii_lowercase(),
    })
}

fn family_word(family: Option<AddressFamily>) -> &'static str {
    match family {
        Some(AddressFamily::Ipv4) => "ipv4",
        Some(AddressFamily::Ipv6) => "ipv6",
        None => "unreported",
    }
}

impl ReportState {
    /// The report as plain lines, for a field report. No address of
    /// either side. Diagnostic, so its keywords are not translated.
    pub fn as_text(&self) -> String {
        let mut lines = Vec::new();
        for relay in &self.relays {
            lines.push(format!("relay {} {:?}", relay.url, relay.state));
        }
        for row in &self.exchange {
            lines.push(format!(
                "exchange {:?} {:?} {}B x{}",
                row.flow, row.kind, row.sealed_bytes, row.count
            ));
        }
        for shared in &self.shared {
            let family = family_word(AddressFamily::of(&shared.address));
            lines.push(format!(
                "ours {} {} {family}",
                shared.candidate_type, shared.protocol
            ));
        }
        for theirs in &self.theirs {
            lines.push(format!(
                "theirs {} {}",
                theirs.candidate_type,
                family_word(theirs.family)
            ));
        }
        for url in &self.stun_asked {
            lines.push(format!("stun asked {url}"));
        }
        match &self.path {
            Some(path) => {
                for url in &path.stun_answered {
                    lines.push(format!("stun answered {url}"));
                }
                lines.push(format!(
                    "path local={} remote={} family={} protocol={}",
                    path.local_type,
                    path.remote_type,
                    family_word(path.family),
                    path.protocol.as_deref().unwrap_or("unreported")
                ));
            }
            None if self.connected => lines.push("path unreported".to_string()),
            None => lines.push("path not connected".to_string()),
        }
        lines.join("\n")
    }
}

/// The report, with one listener to nudge the page on every change.
#[derive(Default)]
pub struct ConnectionReport {
    state: RefCell<ReportState>,
    listener: RefCell<Option<Rc<dyn Fn()>>>,
}

impl ConnectionReport {
    /// A report over this deployment's STUN servers; a DERP server's row
    /// arrives when its socket is opened ([`relay_opening`](Self::relay_opening)).
    pub fn for_deployment(deployment: &Deployment) -> ConnectionReport {
        ConnectionReport {
            state: RefCell::new(ReportState {
                stun_asked: deployment.ice.stun_urls.clone(),
                ..ReportState::default()
            }),
            listener: RefCell::new(None),
        }
    }

    pub fn snapshot(&self) -> ReportState {
        self.state.borrow().clone()
    }

    pub fn set_listener(&self, listener: impl Fn() + 'static) {
        *self.listener.borrow_mut() = Some(Rc::new(listener));
    }

    fn update(&self, change: impl FnOnce(&mut ReportState)) {
        change(&mut self.state.borrow_mut());
        let listener = self.listener.borrow().clone();
        if let Some(listener) = listener {
            listener();
        }
    }

    fn relay(&self, index: usize, change: impl FnOnce(&mut RelayRow)) {
        self.update(|state| {
            if let Some(row) = state.relays.get_mut(index) {
                change(row);
            }
        });
    }

    /// The STUN servers this run will ask, when the person chose them from
    /// the deployment's list.
    pub fn asking(&self, stun: &[String]) {
        self.update(|state| state.stun_asked = stun.to_vec());
    }

    /// A socket to `url` is being opened: its row, connecting, and the
    /// index the other calls name it by.
    pub fn relay_opening(&self, url: &str) -> usize {
        let mut index = 0;
        self.update(|state| {
            index = state.relays.len();
            state.relays.push(RelayRow {
                url: url.to_string(),
                state: RelayState::Connecting,
            });
        });
        index
    }

    pub fn relay_opened(&self, index: usize) {
        self.relay(index, |row| row.state = RelayState::Connected);
    }

    /// The socket is gone. Connected before means it closed; never
    /// connected means this server refused.
    pub fn relay_gone(&self, index: usize) {
        self.relay(index, |row| {
            row.state = match row.state {
                RelayState::Connected | RelayState::Closed => RelayState::Closed,
                RelayState::Connecting | RelayState::Refused => RelayState::Refused,
            }
        });
    }

    /// This side closed a socket it no longer needs: a probe's loser.
    /// One that already refused stays refused.
    pub fn relay_abandoned(&self, index: usize) {
        self.relay(index, |row| {
            if row.state != RelayState::Refused {
                row.state = RelayState::Closed;
            }
        });
    }

    pub fn exchanged(&self, kind: ExchangeKind, flow: Flow, sealed_bytes: usize) {
        self.update(|state| {
            match state
                .exchange
                .iter_mut()
                .find(|row| row.kind == kind && row.flow == flow)
            {
                Some(row) => row.count += 1,
                None => state.exchange.push(ExchangeRow {
                    kind,
                    flow,
                    sealed_bytes,
                    count: 1,
                }),
            }
        });
    }

    /// This side's candidates, as handed to the other side.
    pub fn shared(&self, candidates: &[SignalPayload]) {
        self.update(|state| {
            for parsed in lines_of(candidates).filter_map(parse_candidate) {
                if !state.shared.contains(&parsed) {
                    state.shared.push(parsed);
                }
            }
        });
    }

    /// The other side's candidates: reduced to type and family here, so
    /// their addresses never enter the report.
    pub fn received(&self, candidates: &[SignalPayload]) {
        self.update(|state| {
            for parsed in lines_of(candidates).filter_map(parse_candidate) {
                let theirs = TheirCandidate {
                    candidate_type: parsed.candidate_type,
                    family: AddressFamily::of(&parsed.address),
                };
                if !state.theirs.contains(&theirs) {
                    state.theirs.push(theirs);
                }
            }
        });
    }

    pub fn connected(&self) {
        self.update(|state| state.connected = true);
    }

    pub fn path(&self, detail: Option<PathDetail>) {
        self.update(|state| state.path = detail);
    }
}

fn lines_of(candidates: &[SignalPayload]) -> impl Iterator<Item = &str> {
    candidates.iter().filter_map(|payload| match payload {
        SignalPayload::Candidate { candidate, .. } => Some(candidate.as_str()),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use sounding_web_driver::peer::IceServers;

    use super::*;

    const OURS: &str = "candidate:1 1 udp 2122 192.0.2.10 5000 typ host generation 0";
    const THEIRS: &str =
        "candidate:2 1 UDP 1677 203.0.113.99 6000 typ srflx raddr 10.9.8.7 rport 1";

    fn payload(line: &str) -> SignalPayload {
        SignalPayload::Candidate {
            candidate: line.into(),
            sdp_mid: None,
            sdp_m_line_index: None,
        }
    }

    fn report() -> ConnectionReport {
        ConnectionReport::for_deployment(&Deployment {
            ice: IceServers {
                stun_urls: vec!["stun:s:1".into()],
                ..IceServers::default()
            },
            ..Deployment::default()
        })
    }

    /// A report with two server rows, `wss://a` and `wss://b`.
    fn report_with_servers() -> ConnectionReport {
        let report = report();
        assert_eq!(report.relay_opening("wss://a"), 0);
        assert_eq!(report.relay_opening("wss://b"), 1);
        report
    }

    /// The STUN servers a run will ask replace the deployment's, and the
    /// listener hears it.
    #[test]
    fn asking_names_the_stun_servers_this_run_uses() {
        let report = report();
        let heard = Rc::new(Cell::new(0));
        let counter = heard.clone();
        report.set_listener(move || counter.set(counter.get() + 1));
        report.asking(&["stun:chosen:3478".to_string()]);
        assert_eq!(report.snapshot().stun_asked, vec!["stun:chosen:3478"]);
        assert_eq!(heard.get(), 1);
    }

    #[test]
    fn a_relay_that_never_opened_refused_and_one_that_did_closed() {
        let report = report_with_servers();
        report.relay_opened(0);
        report.relay_gone(0);
        report.relay_gone(1);
        let state = report.snapshot();
        assert_eq!(state.relays[0].state, RelayState::Closed);
        assert_eq!(state.relays[1].state, RelayState::Refused);
    }

    #[test]
    fn repeats_of_one_message_collapse_into_a_count() {
        let report = report();
        report.exchanged(ExchangeKind::Hello, Flow::Sent, 90);
        report.exchanged(ExchangeKind::Hello, Flow::Sent, 90);
        report.exchanged(ExchangeKind::Hello, Flow::Received, 90);
        let state = report.snapshot();
        assert_eq!(state.exchange.len(), 2);
        assert_eq!(state.exchange[0].count, 2);
    }

    #[test]
    fn our_addresses_are_kept_and_theirs_never_enter() {
        let report = report();
        report.shared(&[payload(OURS), payload(OURS), SignalPayload::EndOfCandidates]);
        report.received(&[payload(THEIRS)]);
        let state = report.snapshot();
        assert_eq!(
            state.shared,
            vec![SharedAddress {
                address: "192.0.2.10".into(),
                candidate_type: "host".into(),
                protocol: "udp".into(),
            }]
        );
        assert_eq!(
            state.theirs,
            vec![TheirCandidate {
                candidate_type: "srflx".into(),
                family: Some(AddressFamily::Ipv4),
            }]
        );
        let debug = format!("{state:?}");
        assert!(!debug.contains("203.0.113.99"), "{debug}");
        assert!(!debug.contains("10.9.8.7"), "{debug}");
    }

    #[test]
    fn the_text_form_carries_no_address_of_either_side() {
        let report = report_with_servers();
        report.shared(&[payload(OURS)]);
        report.received(&[payload(THEIRS)]);
        let text = report.snapshot().as_text();
        assert!(text.contains("relay wss://a Connecting"), "{text}");
        assert!(text.contains("ours host udp ipv4"), "{text}");
        assert!(text.contains("theirs srflx ipv4"), "{text}");
        assert!(text.contains("stun asked stun:s:1"), "{text}");
        assert!(text.contains("path not connected"), "{text}");
        assert!(!text.contains("192.0.2.10"), "{text}");
        assert!(!text.contains("203.0.113.99"), "{text}");
    }

    #[test]
    fn the_text_form_tells_not_connected_from_unreported() {
        let report = report();
        report.connected();
        let text = report.snapshot().as_text();
        assert!(text.contains("path unreported"), "{text}");
        assert!(!text.contains("path not connected"), "{text}");
    }

    #[test]
    fn every_change_nudges_the_listener() {
        let report = report();
        let nudges = Rc::new(Cell::new(0));
        let counted = Rc::clone(&nudges);
        report.set_listener(move || counted.set(counted.get() + 1));
        report.relay_opening("wss://a");
        report.relay_opened(0);
        assert_eq!(nudges.get(), 2);
    }

    #[test]
    fn a_line_that_is_not_a_candidate_is_skipped() {
        assert_eq!(parse_candidate("not a candidate"), None);
    }
}
