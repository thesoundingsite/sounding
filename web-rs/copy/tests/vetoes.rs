//! The standing vetoes as executable rules, over the whole catalog: no
//! user-facing "lobby", the number is the Bound (never "Bounding"), no copy
//! may claim interception is impossible (docs/protocol.md §6's honest
//! limitation), and the "even we can't sit in the middle" formulation stays
//! embargoed until the external review (docs/protocol.md §6, §8).

use sounding_protocol_core::Role::{Ceiling, Floor};
use sounding_web_copy::en as copy;

/// Every string the catalog can produce: the generated consts, plus
/// interpolated entries probed with representative arguments covering both
/// roles and both select arms. Not every entry in the emitter's SIGNATURES
/// manifest has a probe here; a new interpolated entry should add one.
fn all_catalog_strings() -> Vec<String> {
    let mut out: Vec<String> = copy::STRINGS
        .iter()
        .map(|(_, _, v)| v.to_string())
        .collect();
    out.extend([
        copy::consent::intro(Ceiling, Floor),
        copy::consent::intro(Floor, Ceiling),
        copy::consent::expires_in("2 hours"),
        copy::lobby::expires_in("2 hours"),
        copy::bound::out_of_range("1", "9"),
        copy::bound_entry::label(Ceiling),
        copy::bound_entry::label(Floor),
        copy::bound_entry::submit(Ceiling),
        copy::bound_entry::submit(Floor),
        copy::trace::handshake_detail(0, "1 B", 1),
        copy::trace::layer0(0, 1, 2),
        copy::trace::layer1("1 B"),
        copy::trace::layer2("engine", "1", 16),
        copy::trace::burst_row_label("engine"),
        copy::trace::burst_label(2, "1 B"),
        copy::trace::burst_detail(2, "1 B"),
        copy::trace::tally_seen_frames(2, "1 B"),
        copy::accounting::soundings_left(1),
        copy::accounting::soundings_left(2),
        copy::accounting::confirm_balance(1),
        copy::accounting::confirm_balance(2),
        copy::accounting::signed_in_as("a@b.example"),
        copy::format::countdown_days(2, "23"),
        copy::format::countdown_hours(4, "05"),
        copy::format::countdown_minutes(57),
        copy::format::countdown_seconds(45),
        copy::format::bytes("999"),
        copy::format::kilobytes("49"),
        copy::format::megabytes("1.1"),
        // The "How it works" page's interpolated entries.
        copy::how_page::step_of(2, 2),
        copy::how_overview::their_pieces("x"),
        copy::how_detailed::box_stun_sub("x"),
        copy::how_detailed::check_words("x"),
        copy::how_detailed::relay_draft("x"),
        copy::how_detailed::link("x"),
        copy::how_detailed::pay_text_settle("x"),
        copy::how_detailed::pkt_settle("x"),
        copy::how_detailed::relay_paid("x"),
        copy::how_detailed::send_text_open("x"),
        copy::how_detailed::pkt_invite("x"),
        copy::how_detailed::opened("x"),
        copy::how_detailed::pkt_get_join("x"),
        copy::how_detailed::stun("x"),
        copy::how_detailed::free_link("x"),
        copy::how_detailed::introducer("x"),
        copy::how_detailed::relay_running("x"),
        copy::how_detailed::meter_relay(2, 2),
        copy::how_detailed::meter_direct(2, 2),
        copy::how_detailed::your_ceiling("x"),
        copy::how_detailed::your_floor("x"),
        copy::how_detailed::fingerprint("x"),
        copy::how_detailed::relay_completed("x"),
        copy::role_label(Ceiling).to_string(),
        copy::role_label(Floor).to_string(),
    ]);
    out
}

#[test]
fn never_says_lobby_to_a_user() {
    // docs/product.md §2.6 naming rule.
    for s in all_catalog_strings() {
        assert!(!s.to_lowercase().contains("lobby"), "veto tripped: {s:?}");
    }
}

#[test]
fn the_number_is_the_bound_never_bounding() {
    for s in all_catalog_strings() {
        assert!(
            !s.to_lowercase().contains("bounding"),
            "veto tripped: {s:?}"
        );
    }
}

#[test]
fn never_claims_interception_is_impossible() {
    // docs/protocol.md §6: the honest limitation.
    for s in all_catalog_strings() {
        let lower = s.to_lowercase();
        for banned in ["intercept", "nobody can", "impossible"] {
            assert!(!lower.contains(banned), "veto tripped ({banned:?}): {s:?}");
        }
    }
}

#[test]
fn never_claims_even_we_cant_sit_in_the_middle() {
    // The embargoed claim, or its shape (docs/protocol.md §6). The embargoed formulation is
    // forbidden. Apostrophes are normalized away
    // so "can't"/"can’t"/"cant" all match, the `/can.?t sit/` net.
    for s in all_catalog_strings() {
        let normalized = s.to_lowercase().replace(['\u{2019}', '\''], "");
        for banned in [
            "even we",
            "cant sit in the middle",
            "no one can read",
            "no one can see",
            "no one can sit",
        ] {
            assert!(
                !normalized.contains(banned),
                "veto tripped ({banned:?}): {s:?}"
            );
        }
    }
}

#[test]
fn the_catalog_counts_hold() {
    // The counts stay pinned so the catalog cannot shrink silently; the
    // interpolated side is covered by the emitter's SIGNATURES coverage
    // check plus the currency test.
    assert_eq!(
        copy::STRINGS.len(),
        633,
        "the catalog's plain-string count moved"
    );
}
