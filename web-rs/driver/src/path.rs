//! What a browser's stats say about the connection in use: the selected
//! candidate pair, and which STUN servers' answers survived gathering.
//! Pure, over rows the wasm side reads out of `getStats`, so every rule
//! here is natively tested.
//!
//! `url` on a local candidate names the server whose answer produced it.
//! A browser keeps one candidate per mapped address, so servers that gave
//! the same answer go unnamed: this is who *answered*, never who was
//! asked. It is an optional field, and absent means "not reported".

/// Which address family the path runs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddressFamily {
    Ipv4,
    Ipv6,
}

impl AddressFamily {
    /// The family of an address, or `None` for a hidden (mDNS) name or
    /// anything else unreadable.
    pub fn of(address: &str) -> Option<AddressFamily> {
        if address.contains(':') {
            Some(AddressFamily::Ipv6)
        } else if address.ends_with(".local") || !address.contains('.') {
            None
        } else {
            Some(AddressFamily::Ipv4)
        }
    }
}

/// The connection in use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathDetail {
    pub local_type: String,
    pub remote_type: String,
    /// `None` when the browser reports no address for either end.
    pub family: Option<AddressFamily>,
    pub protocol: Option<String>,
    /// The STUN servers named on this side's local candidates, in order,
    /// without repeats.
    pub stun_answered: Vec<String>,
}

/// One entry of a stats report: its id, its `type`, and the fields of
/// interest as strings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StatRow {
    pub id: String,
    pub kind: String,
    pub fields: Vec<(String, String)>,
}

impl StatRow {
    fn get(&self, name: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|(field, _)| field == name)
            .map(|(_, value)| value.as_str())
    }
}

/// The fields [`path_detail_of`] reads, for the wasm side to copy out.
pub const STAT_FIELDS: &[&str] = &[
    "selectedCandidatePairId",
    "localCandidateId",
    "remoteCandidateId",
    "nominated",
    "state",
    "candidateType",
    "address",
    "protocol",
    "url",
];

/// The selected pair: the transport's own `selectedCandidatePairId` if it
/// gives one, else a nominated pair that succeeded.
pub fn path_detail_of(rows: &[StatRow]) -> Option<PathDetail> {
    let by_id = |id: &str| rows.iter().find(|row| row.id == id);
    let pair = rows
        .iter()
        .filter(|row| row.kind == "transport")
        .find_map(|row| by_id(row.get("selectedCandidatePairId")?))
        .or_else(|| {
            rows.iter().find(|row| {
                row.kind == "candidate-pair"
                    && row.get("nominated") == Some("true")
                    && row.get("state") == Some("succeeded")
            })
        })?;
    let local = by_id(pair.get("localCandidateId")?)?;
    let remote = by_id(pair.get("remoteCandidateId")?)?;
    let mut stun_answered: Vec<String> = Vec::new();
    for url in rows
        .iter()
        .filter(|row| row.kind == "local-candidate")
        .filter_map(|row| row.get("url"))
    {
        if !stun_answered.iter().any(|known| known == url) {
            stun_answered.push(url.to_string());
        }
    }
    Some(PathDetail {
        local_type: local.get("candidateType")?.to_string(),
        remote_type: remote.get("candidateType")?.to_string(),
        family: local
            .get("address")
            .and_then(AddressFamily::of)
            .or_else(|| remote.get("address").and_then(AddressFamily::of)),
        protocol: local.get("protocol").map(str::to_string),
        stun_answered,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str, kind: &str, fields: &[(&str, &str)]) -> StatRow {
        StatRow {
            id: id.into(),
            kind: kind.into(),
            fields: fields
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        }
    }

    fn candidates() -> Vec<StatRow> {
        vec![
            row(
                "l1",
                "local-candidate",
                &[("candidateType", "host"), ("protocol", "udp")],
            ),
            row(
                "l2",
                "local-candidate",
                &[
                    ("candidateType", "srflx"),
                    ("protocol", "udp"),
                    ("address", "2001:db8::1"),
                    ("url", "stun:a:3478"),
                ],
            ),
            row(
                "l3",
                "local-candidate",
                &[
                    ("candidateType", "srflx"),
                    ("protocol", "udp"),
                    ("address", "203.0.113.7"),
                    ("url", "stun:a:3478"),
                ],
            ),
            row("r1", "remote-candidate", &[("candidateType", "prflx")]),
        ]
    }

    fn pair(id: &str, local: &str, nominated: &str) -> StatRow {
        row(
            id,
            "candidate-pair",
            &[
                ("localCandidateId", local),
                ("remoteCandidateId", "r1"),
                ("nominated", nominated),
                ("state", "succeeded"),
            ],
        )
    }

    #[test]
    fn the_transports_selected_pair_wins_over_a_nominated_one() {
        let mut rows = candidates();
        rows.push(pair("p1", "l1", "true"));
        rows.push(pair("p2", "l2", "false"));
        rows.push(row("t", "transport", &[("selectedCandidatePairId", "p2")]));
        let detail = path_detail_of(&rows).unwrap();
        assert_eq!(detail.local_type, "srflx");
        assert_eq!(detail.remote_type, "prflx");
        assert_eq!(detail.family, Some(AddressFamily::Ipv6));
        assert_eq!(detail.protocol.as_deref(), Some("udp"));
    }

    #[test]
    fn without_a_selected_id_a_nominated_succeeded_pair_is_read() {
        let mut rows = candidates();
        rows.push(pair("p1", "l3", "true"));
        let detail = path_detail_of(&rows).unwrap();
        assert_eq!(detail.family, Some(AddressFamily::Ipv4));
    }

    #[test]
    fn stun_servers_are_named_once_each_and_only_if_reported() {
        let mut rows = candidates();
        rows.push(pair("p1", "l1", "true"));
        let detail = path_detail_of(&rows).unwrap();
        assert_eq!(detail.stun_answered, vec!["stun:a:3478"]);
        assert_eq!(detail.family, None, "the host end reports no address");
        rows.retain(|r| r.id != "l2" && r.id != "l3");
        assert!(path_detail_of(&rows).unwrap().stun_answered.is_empty());
    }

    #[test]
    fn no_selected_pair_is_no_detail() {
        assert_eq!(path_detail_of(&candidates()), None);
    }

    #[test]
    fn address_families() {
        assert_eq!(AddressFamily::of("10.0.0.1"), Some(AddressFamily::Ipv4));
        assert_eq!(AddressFamily::of("::1"), Some(AddressFamily::Ipv6));
        assert_eq!(AddressFamily::of("abc-def.local"), None);
    }
}
