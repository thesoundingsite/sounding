//! The pseudo-locale round-trip: a mechanically-derived
//! second catalog generates, compiles, and renders through the same typed
//! API. `i18n/xa.ftl` is `en.ftl` under the emitter's accent map; its module
//! is generated into `src/generated.rs` beside English, behind the
//! `preview-locales` feature this test requires (selectable
//! in dev builds, never in the nix dist) — compiling it IS the "compiles"
//! half of the proof.
//!
//! The render half leans on the map's shape: accents touch text only, so
//! for any entry `xa(args) == accent(en(args))` whenever the arguments
//! themselves carry no mappable letters. That equality holds only if no
//! user-visible text is hardcoded in the emitter's codegen — hardcoded
//! English would come out unaccented on the xa side and fail.

use sounding_protocol_core::Role::{Ceiling, Floor};
use sounding_web_copy::{Locale, accent, create_form, en, lobby, set_current, xa};

#[test]
fn every_plain_entry_is_the_accented_english() {
    assert_eq!(
        en::STRINGS.len(),
        xa::STRINGS.len(),
        "the two locales' catalogs diverged"
    );
    for ((en_sec, en_ent, en_val), (xa_sec, xa_ent, xa_val)) in
        en::STRINGS.iter().zip(xa::STRINGS.iter())
    {
        assert_eq!((en_sec, en_ent), (xa_sec, xa_ent), "entry order diverged");
        assert_eq!(
            *xa_val,
            accent(en_val),
            "{en_sec}.{en_ent}: the pseudo-locale is not the accented English"
        );
    }
}

#[test]
fn every_interpolated_entry_renders_the_accented_english() {
    // Arguments are vowel-free so the accent map commutes with rendering.
    let pairs: &[(String, String)] = &[
        (
            xa::consent::intro(Ceiling, Floor),
            en::consent::intro(Ceiling, Floor),
        ),
        (
            xa::consent::intro(Floor, Ceiling),
            en::consent::intro(Floor, Ceiling),
        ),
        (xa::consent::expires_in("42"), en::consent::expires_in("42")),
        (xa::lobby::expires_in("42"), en::lobby::expires_in("42")),
        (
            xa::bound::out_of_range("1", "9"),
            en::bound::out_of_range("1", "9"),
        ),
        (
            xa::bound_entry::label(Ceiling),
            en::bound_entry::label(Ceiling),
        ),
        (xa::bound_entry::label(Floor), en::bound_entry::label(Floor)),
        (
            xa::bound_entry::submit(Floor),
            en::bound_entry::submit(Floor),
        ),
        (
            xa::trace::handshake_detail(3, "42", 4),
            en::trace::handshake_detail(3, "42", 4),
        ),
        (xa::trace::layer0(3, 1, 2), en::trace::layer0(3, 1, 2)),
        (xa::trace::layer1("42"), en::trace::layer1("42")),
        (
            xa::trace::layer2("42", "7", 16),
            en::trace::layer2("42", "7", 16),
        ),
        (
            xa::trace::burst_row_label("42"),
            en::trace::burst_row_label("42"),
        ),
        (
            xa::trace::burst_label(2, "42"),
            en::trace::burst_label(2, "42"),
        ),
        (
            xa::trace::burst_detail(2, "42"),
            en::trace::burst_detail(2, "42"),
        ),
        (
            xa::trace::tally_seen_frames(2, "42"),
            en::trace::tally_seen_frames(2, "42"),
        ),
        (
            xa::accounting::soundings_left(1),
            en::accounting::soundings_left(1),
        ),
        (
            xa::accounting::soundings_left(2),
            en::accounting::soundings_left(2),
        ),
        (
            xa::accounting::confirm_balance(1),
            en::accounting::confirm_balance(1),
        ),
        (
            xa::accounting::confirm_balance(2),
            en::accounting::confirm_balance(2),
        ),
        (
            xa::accounting::signed_in_as("42@42"),
            en::accounting::signed_in_as("42@42"),
        ),
        (
            xa::format::countdown_days(2, "23"),
            en::format::countdown_days(2, "23"),
        ),
        (
            xa::format::countdown_hours(4, "05"),
            en::format::countdown_hours(4, "05"),
        ),
        (
            xa::format::countdown_minutes(57),
            en::format::countdown_minutes(57),
        ),
        (
            xa::format::countdown_seconds(45),
            en::format::countdown_seconds(45),
        ),
        (xa::format::bytes("42"), en::format::bytes("42")),
        (xa::format::kilobytes("42"), en::format::kilobytes("42")),
        (xa::format::megabytes("4.2"), en::format::megabytes("4.2")),
        (
            xa::role_label(Ceiling).to_string(),
            en::role_label(Ceiling).to_string(),
        ),
        (
            xa::role_label(Floor).to_string(),
            en::role_label(Floor).to_string(),
        ),
    ];
    for (xa_out, en_out) in pairs {
        assert_eq!(
            *xa_out,
            accent(en_out),
            "an interpolated entry's pseudo-locale render is not the accented English"
        );
    }
}

#[test]
fn the_dispatching_surface_speaks_the_pseudo_locale_once_set() {
    set_current(Locale::Xa);
    assert_eq!(create_form::title(), accent(en::create_form::TITLE));
    assert_eq!(
        lobby::expires_in("42"),
        accent(&en::lobby::expires_in("42"))
    );
}
