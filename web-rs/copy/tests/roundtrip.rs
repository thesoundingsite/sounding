//! The crude independent check on a drafted catalog: the catalog flattened to one line per message or select arm
//! for a machine translator, and the review sheet carrying that machine's
//! English back beside the draft. Never a gate — a translator's output is
//! not a pass/fail oracle — but a sheet someone who reads only English can
//! skim for dropped negations, wrong senses, and mangled placeables.

use sounding_web_copy::{plain_lines, review_sheet_from, source_hash};

const EN: &str = "## greet\n\ngreet-hello = Hello\n\ngreet-left =\n    { $n ->\n        [one] One left\n       *[other] { $n } left\n    }\n";

fn xx() -> String {
    format!(
        "## greet\n\n# source-hash: {}\ngreet-hello = Hola\n\n# source-hash: {}\ngreet-left =\n    {{ $n ->\n        [one] Queda una\n       *[other] Quedan {{ $n }}\n    }}\n",
        source_hash(EN, "greet-hello"),
        source_hash(EN, "greet-left")
    )
}

#[test]
fn a_catalog_flattens_to_one_line_per_message_or_arm_placeables_as_written() {
    let lines: Vec<(String, String, String)> = plain_lines(&xx(), "fixture")
        .into_iter()
        .map(|line| (line.id, line.key, line.text))
        .collect();
    assert_eq!(
        lines,
        [
            ("greet-hello", "-", "Hola"),
            ("greet-left", "one", "Queda una"),
            ("greet-left", "other", "Quedan { $n }"),
        ]
        .map(|(id, key, text)| (id.to_string(), key.to_string(), text.to_string()))
    );
}

#[test]
fn the_review_sheet_carries_the_machines_english_back_beside_each_line() {
    let back = "# fixture-mt, tiny\ngreet-hello\t-\tHi\ngreet-left\tone\tOne remains\ngreet-left\tother\t$n remain\n";
    let sheet = review_sheet_from(EN, "xx", &xx(), Some(back));
    assert!(
        sheet.contains("fixture-mt, tiny"),
        "the provenance line reaches the header: {sheet}"
    );
    assert!(
        sheet.contains("- xx: Hola\n- xx→en (machine): Hi\n"),
        "{sheet}"
    );
    assert!(
        sheet.contains("- xx→en (machine) [one]: One remains\n"),
        "{sheet}"
    );
    assert!(
        sheet.contains("- xx→en (machine) [other]: $n remain\n"),
        "{sheet}"
    );
}

#[test]
fn a_line_the_machine_did_not_return_is_marked_not_skipped() {
    let sheet = review_sheet_from(EN, "xx", &xx(), Some("greet-hello\t-\tHi\n"));
    assert!(
        sheet.contains("- xx→en (machine) [one]: (missing)\n"),
        "{sheet}"
    );
}

#[test]
fn without_a_round_trip_the_sheet_is_the_reviewers_plain_one() {
    let sheet = review_sheet_from(EN, "xx", &xx(), None);
    assert!(!sheet.contains("machine"), "{sheet}");
    assert!(sheet.contains("- en: Hello\n- xx: Hola\n"), "{sheet}");
}
