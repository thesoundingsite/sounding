//! Every translated catalog is current with English: each of its messages carries `# source-hash: <hash>` in
//! its comment, the hash of the English message it was translated from.
//! English moves, this names the entries to re-translate or re-approve —
//! with the hash to write once that is done. The currency test's pattern
//! (tests/currency.rs), applied to translations.

use sounding_web_copy::{source_hash, stale_in, stale_translations};

const EN: &str = "## greet\n\ngreet-hello = Hello\n\ngreet-bye = Bye\n";

fn xx(hello_hash: &str) -> String {
    format!(
        "## greet\n\n# source-hash: {hello_hash}\ngreet-hello = Hola\n\n# source-hash: {}\ngreet-bye = Adiós\n",
        source_hash(EN, "greet-bye")
    )
}

#[test]
fn a_catalog_translated_from_the_current_english_is_current() {
    assert_eq!(
        stale_in(EN, "xx", &xx(&source_hash(EN, "greet-hello"))),
        Vec::<String>::new()
    );
}

#[test]
fn a_moved_english_entry_is_named_with_the_hash_to_write() {
    let stale = stale_in(EN, "xx", &xx("0000000000000000"));
    assert_eq!(stale.len(), 1, "{stale:?}");
    assert!(stale[0].contains("xx: greet-hello"), "{stale:?}");
    assert!(
        stale[0].contains(&source_hash(EN, "greet-hello")),
        "{stale:?}"
    );
}

#[test]
fn a_message_without_a_source_hash_is_named_too() {
    let stale = stale_in(
        EN,
        "xx",
        "## greet\n\ngreet-hello = Hola\n\ngreet-bye = Adiós\n",
    );
    assert_eq!(stale.len(), 2, "{stale:?}");
    assert!(
        stale.iter().all(|line| line.contains("no source-hash")),
        "{stale:?}"
    );
}

#[test]
fn the_hash_covers_the_value_not_the_comment() {
    assert_eq!(
        source_hash(EN, "greet-hello"),
        source_hash("# a note\ngreet-hello = Hello\n", "greet-hello")
    );
    assert_ne!(source_hash(EN, "greet-hello"), source_hash(EN, "greet-bye"));
    assert_eq!(source_hash(EN, "greet-hello").len(), 16);
}

#[test]
fn every_translated_catalog_in_the_tree_is_current_with_english() {
    let stale = stale_translations();
    assert!(
        stale.is_empty(),
        "translations behind English:\n{}",
        stale.join("\n")
    );
}

/// The batch between fan-outs: an English entry that lands ahead of the
/// translations sweep is named as pending, and until
/// the sweep every translated catalog speaks English for it — the emitter
/// fills the gap from `en.ftl`, and the tree-wide staleness check tolerates
/// the gap for exactly the pending ids. The reviewer's sheet still says
/// **missing**: that is the truth a reviewer needs.
mod pending_fanout {
    use sounding_web_copy::{
        pending_fanout, source_hash, stale_in, stale_in_pending, with_english_fallback,
    };

    const EN: &str = super::EN;

    fn xx_without_bye() -> String {
        format!(
            "## greet\n\n# source-hash: {}\ngreet-hello = Hola\n",
            source_hash(EN, "greet-hello")
        )
    }

    #[test]
    fn a_pending_entry_is_filled_from_english_and_tolerated_by_the_gate() {
        let filled = with_english_fallback(EN, "xx", &xx_without_bye(), &["greet-bye"]);
        assert!(filled.contains("greet-hello = Hola"), "{filled}");
        assert!(filled.contains("greet-bye = Bye"), "{filled}");
        assert_eq!(
            stale_in_pending(EN, "xx", &xx_without_bye(), &["greet-bye"]),
            Vec::<String>::new()
        );
        let sheet_view = stale_in(EN, "xx", &xx_without_bye());
        assert_eq!(sheet_view.len(), 1, "{sheet_view:?}");
        assert!(
            sheet_view[0].contains("greet-bye — missing"),
            "{sheet_view:?}"
        );
    }

    #[test]
    fn a_pending_entry_the_catalog_does_carry_is_still_checked_for_staleness() {
        let stale = stale_in_pending(EN, "xx", &super::xx("0000000000000000"), &["greet-hello"]);
        assert_eq!(stale.len(), 1, "{stale:?}");
        assert!(stale[0].contains("greet-hello — stale"), "{stale:?}");
    }

    #[test]
    #[should_panic(expected = "i18n/xx.ftl lacks greet-bye, which is not pending the fan-out")]
    fn a_missing_entry_that_is_not_pending_is_refused() {
        with_english_fallback(EN, "xx", &xx_without_bye(), &[]);
    }

    #[test]
    #[should_panic(expected = "i18n/xx.ftl defines greet-extra, which en.ftl does not")]
    fn an_entry_english_lacks_is_refused() {
        let extra = format!("{}\ngreet-extra = Más\n", xx_without_bye());
        with_english_fallback(EN, "xx", &extra, &["greet-bye"]);
    }

    /// The list stays honest: every id on it is an English entry (a
    /// misspelling or a fanned-out id left behind would otherwise hide a
    /// real gap forever).
    #[test]
    fn every_pending_id_names_an_english_entry() {
        let english = sounding_web_copy::english_hashes();
        for id in pending_fanout() {
            assert!(
                english.iter().any(|(en_id, _)| en_id == id),
                "{id} is pending the fan-out but is not in en.ftl"
            );
        }
    }
}
