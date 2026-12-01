//! The DERP map: which DERP servers there are, by region, in Tailscale's
//! `DERPMap` JSON (`tailcfg.DERPMap`), as tailcat publishes it at
//! `https://tailcat.dev/derpmap.json`. Only the initiator's page fetches
//! one, on the create press, and only when the initiator chose a map.
//!
//! Each region's servers mesh with each other and with no other region, so
//! both sides of a link must use the same server: the initiator picks one
//! ([`crate::pairing::choose_server`]) and the link names its host, so the
//! joiner never needs the map.

use std::collections::BTreeMap;

use serde::Deserialize;

/// Where the initiator's candidate servers come from: a map URL, fetched,
/// in the page; a fixed list of hosts (one DERP server someone named, or a
/// test's).
#[allow(async_fn_in_trait)]
pub trait DerpMap {
    /// The servers' hosts (`name` or `name:port`), or `None` when the map
    /// could not be had.
    async fn hosts(&self) -> Option<Vec<String>>;
}

/// A fixed list of hosts is a map.
impl DerpMap for Vec<String> {
    async fn hosts(&self) -> Option<Vec<String>> {
        Some(self.clone())
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct MapJson {
    regions: BTreeMap<String, RegionJson>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RegionJson {
    #[serde(rename = "RegionID")]
    region_id: u32,
    #[serde(default)]
    avoid: bool,
    #[serde(default)]
    nodes: Vec<NodeJson>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct NodeJson {
    host_name: String,
    /// 0 means the scheme's own port.
    #[serde(default, rename = "DERPPort")]
    derp_port: u16,
    #[serde(default, rename = "STUNOnly")]
    stun_only: bool,
}

impl NodeJson {
    fn host(&self) -> String {
        match self.derp_port {
            0 => self.host_name.clone(),
            port => format!("{}:{port}", self.host_name),
        }
    }
}

/// The hosts in a `DERPMap`, in region order: each region's first node that
/// serves DERP under a host a link can carry
/// ([`crate::pairing::is_server_host`], what the joiner's parser accepts). A
/// region marked `Avoid`, or with no such node, is left out.
/// `None` for anything that is not a map. Whether to speak TLS is the
/// page's to say ([`crate::pairing::server_url`]), not the map's.
pub fn hosts(json: &str) -> Option<Vec<String>> {
    let map: MapJson = serde_json::from_str(json).ok()?;
    let mut regions: Vec<(u32, String)> = map
        .regions
        .into_values()
        .filter(|region| !region.avoid)
        .filter_map(|region| {
            let host = region
                .nodes
                .iter()
                .filter(|node| !node.stun_only)
                .map(NodeJson::host)
                .find(|host| crate::pairing::is_server_host(host))?;
            Some((region.region_id, host))
        })
        .collect();
    regions.sort_by_key(|(id, _)| *id);
    Some(regions.into_iter().map(|(_, host)| host).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// tailcat's map as fetched 2026-11-15, two regions of it.
    const TAILCAT: &str = r#"{
        "Regions": {
            "302": {
                "RegionID": 302, "RegionCode": "sfo", "RegionName": "San Francisco",
                "Nodes": [{"Name": "302a", "RegionID": 302, "HostName": "tc302a.ipn.dev",
                           "IPv4": "208.111.39.38", "CanPort80": true}]
            },
            "301": {
                "RegionID": 301, "RegionCode": "nyc", "RegionName": "New York City",
                "Nodes": [{"Name": "301a", "RegionID": 301, "HostName": "tc301a.ipn.dev",
                           "IPv4": "199.38.181.166", "CanPort80": true}]
            }
        }
    }"#;

    #[test]
    fn tailcats_map_gives_one_host_per_region_in_region_order() {
        assert_eq!(
            hosts(TAILCAT),
            Some(vec!["tc301a.ipn.dev".into(), "tc302a.ipn.dev".into()])
        );
    }

    /// A local test server names its own port.
    #[test]
    fn a_node_on_its_own_port_names_it() {
        let json = r#"{"Regions": {"900": {"RegionID": 900, "Nodes": [
            {"HostName": "127.0.0.1", "DERPPort": 7782, "InsecureForTests": true}]}}}"#;
        assert_eq!(hosts(json), Some(vec!["127.0.0.1:7782".into()]));
    }

    #[test]
    fn avoided_regions_and_stun_only_nodes_are_skipped() {
        let json = r#"{"Regions": {
            "1": {"RegionID": 1, "Avoid": true, "Nodes": [{"HostName": "a"}]},
            "2": {"RegionID": 2, "Nodes": [{"HostName": "stun", "STUNOnly": true},
                                          {"HostName": "derp"}]},
            "3": {"RegionID": 3, "Nodes": [{"HostName": "s", "STUNOnly": true}]},
            "4": {"RegionID": 4, "Nodes": []}
        }}"#;
        assert_eq!(hosts(json), Some(vec!["derp".into()]));
    }

    /// A host the joiner's link parser would refuse never goes into a link:
    /// the maker would wait for ever while every joiner saw "incomplete
    /// link". Such a node is passed over like a STUN-only one.
    #[test]
    fn a_host_no_link_could_carry_is_skipped() {
        let json = r#"{"Regions": {
            "1": {"RegionID": 1, "Nodes": [{"HostName": "bad_name.example"},
                                          {"HostName": "good.example"}]},
            "2": {"RegionID": 2, "Nodes": [{"HostName": "evil.example/path"}]},
            "3": {"RegionID": 3, "Nodes": [{"HostName": "[::1]"}]}
        }}"#;
        assert_eq!(hosts(json), Some(vec!["good.example".into()]));
    }

    #[test]
    fn what_is_not_a_map_is_none() {
        assert_eq!(hosts("not json"), None);
        assert_eq!(hosts(r#"{"regions": {}}"#), None);
        assert_eq!(hosts(r#"{"Regions": {}}"#), Some(vec![]));
    }
}
