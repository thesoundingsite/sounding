//! CLDR plural categories per locale:
//! hand-written rules for the closed set of locales this product carries,
//! each tested against CLDR's own integer samples (CLDR 44 `plurals.xml`),
//! and the select-coverage rule the emitter enforces — every category the
//! rule produces must be met by an arm (a category arm, or exact arms for
//! every integer that produces it), and no arm may name a category the rule
//! never produces. A missing `[two]` in a Hebrew catalog is a refusal at
//! emit time, never a silent fall-through to `*[other]`.

use sounding_web_copy::PluralCategory::{Few, Many, One, Other, Two, Zero};
use sounding_web_copy::{PluralRule, select_coverage};

#[test]
fn english_is_one_and_other() {
    assert_eq!(PluralRule::English.category(1), One);
    for n in [0, 2, 3, 16, 100, 1000, 10_000, 100_000, 1_000_000] {
        assert_eq!(PluralRule::English.category(n), Other, "{n}");
    }
}

#[test]
fn spanish_is_one_many_and_other() {
    // CLDR ≥ 38: `many` is exact millions (e = 0, i % 1000000 = 0, i ≠ 0).
    assert_eq!(PluralRule::Spanish.category(1), One);
    for n in [1_000_000, 2_000_000, 3_000_000, 1_000_000_000] {
        assert_eq!(PluralRule::Spanish.category(n), Many, "{n}");
    }
    for n in [0, 2, 16, 100, 1000, 10_000, 100_000, 999_999, 1_000_001] {
        assert_eq!(PluralRule::Spanish.category(n), Other, "{n}");
    }
}

#[test]
fn hebrew_is_one_two_and_other() {
    // CLDR ≥ 42 dropped Hebrew's `many` (10, 20, 30 … were `many` before);
    // the round tens are asserted `other` so the version this encodes is
    // explicit.
    assert_eq!(PluralRule::Hebrew.category(1), One);
    assert_eq!(PluralRule::Hebrew.category(2), Two);
    for n in [0, 3, 4, 10, 17, 20, 100, 1000, 10_000, 100_000, 1_000_000] {
        assert_eq!(PluralRule::Hebrew.category(n), Other, "{n}");
    }
}

#[test]
fn a_select_must_cover_every_category_its_rule_produces() {
    let missing_two = select_coverage(PluralRule::Hebrew, &[], &[One]).unwrap_err();
    assert!(missing_two.contains("two"), "{missing_two}");
    assert_eq!(
        select_coverage(PluralRule::Hebrew, &[], &[One, Two]),
        Ok(())
    );
    assert_eq!(
        select_coverage(PluralRule::Hebrew, &[1, 2], &[]),
        Ok(()),
        "exact arms cover too"
    );
    assert_eq!(
        select_coverage(PluralRule::English, &[1], &[]),
        Ok(()),
        "en.ftl's own shape"
    );
    let missing_many = select_coverage(PluralRule::Spanish, &[1], &[]).unwrap_err();
    assert!(missing_many.contains("many"), "{missing_many}");
}

#[test]
fn a_select_may_not_name_a_category_its_rule_never_produces() {
    let dead_few = select_coverage(PluralRule::Spanish, &[], &[One, Many, Few]).unwrap_err();
    assert!(dead_few.contains("few"), "{dead_few}");
    let dead_two = select_coverage(PluralRule::English, &[], &[Two]).unwrap_err();
    assert!(dead_two.contains("two"), "{dead_two}");
}

#[test]
fn portuguese_and_french_are_one_for_zero_and_one_many_for_millions() {
    // CLDR pt (Brazil) and fr: one: i = 0,1; many: e = 0 and i ≠ 0 and
    // i % 1000000 = 0 (CLDR ≥ 38); other. The same shape, both tested.
    for rule in [PluralRule::Portuguese, PluralRule::French] {
        assert_eq!(rule.category(0), One, "{rule:?}");
        assert_eq!(rule.category(1), One, "{rule:?}");
        for n in [1_000_000, 2_000_000, 1_000_000_000] {
            assert_eq!(rule.category(n), Many, "{rule:?} {n}");
        }
        for n in [2, 3, 16, 100, 1000, 10_000, 100_000, 999_999, 1_000_001] {
            assert_eq!(rule.category(n), Other, "{rule:?} {n}");
        }
    }
    let missing_zero = select_coverage(PluralRule::French, &[1], &[]).unwrap_err();
    assert!(
        missing_zero.contains('0'),
        "an exact [1] arm leaves 0 (one) uncovered: {missing_zero}"
    );
    assert_eq!(
        select_coverage(PluralRule::Portuguese, &[], &[One, Many]),
        Ok(())
    );
}

#[test]
fn german_is_one_and_other_and_chinese_is_other_only() {
    // CLDR de: one: i = 1 and v = 0 — English's shape. CLDR zh: no
    // categories but `other`, so a Chinese select is exact arms and
    // `*[other]` alone, and any category arm is dead.
    assert_eq!(PluralRule::German.category(1), One);
    for n in [0, 2, 3, 16, 100, 1000, 10_000, 100_000, 1_000_000] {
        assert_eq!(PluralRule::German.category(n), Other, "{n}");
    }
    for n in [0, 1, 2, 3, 16, 100, 1000, 10_000, 100_000, 1_000_000] {
        assert_eq!(PluralRule::Chinese.category(n), Other, "{n}");
    }
    assert_eq!(select_coverage(PluralRule::German, &[1], &[]), Ok(()));
    assert_eq!(select_coverage(PluralRule::Chinese, &[], &[]), Ok(()));
    let dead_one = select_coverage(PluralRule::Chinese, &[], &[One]).unwrap_err();
    assert!(dead_one.contains("one"), "{dead_one}");
}

#[test]
fn russian_is_one_few_many_and_other() {
    // CLDR ru, whole numbers (v = 0): one: i % 10 = 1 and i % 100 ≠ 11;
    // few: i % 10 = 2..4 and i % 100 ∉ 12..14; many: the rest — `other` is
    // fractions only, which this product never counts. CLDR 44's integer
    // samples, whole.
    for n in [1, 21, 31, 41, 51, 61, 71, 81, 101, 1001] {
        assert_eq!(PluralRule::Russian.category(n), One, "{n}");
    }
    for n in [
        2, 3, 4, 22, 23, 24, 32, 33, 34, 42, 43, 44, 52, 53, 54, 62, 102, 1002,
    ] {
        assert_eq!(PluralRule::Russian.category(n), Few, "{n}");
    }
    for n in [
        0, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 100, 111, 112, 114, 1000, 10_000,
        100_000, 1_000_000,
    ] {
        assert_eq!(PluralRule::Russian.category(n), Many, "{n}");
    }
    let missing = select_coverage(PluralRule::Russian, &[1], &[]).unwrap_err();
    assert!(
        missing.contains("many"),
        "0 is the first sample, and it is many: {missing}"
    );
    assert_eq!(
        select_coverage(PluralRule::Russian, &[], &[One, Few, Many]),
        Ok(())
    );
}

#[test]
fn arabic_is_all_six_categories() {
    // CLDR ar: zero: n = 0; one: n = 1; two: n = 2; few: n % 100 = 3..10;
    // many: n % 100 = 11..99; other: the rest (100, 101, 102, 1000 …).
    // CLDR 44's integer samples, whole.
    assert_eq!(PluralRule::Arabic.category(0), Zero);
    assert_eq!(PluralRule::Arabic.category(1), One);
    assert_eq!(PluralRule::Arabic.category(2), Two);
    for n in [3, 4, 5, 6, 7, 8, 9, 10, 103, 104, 110, 1003] {
        assert_eq!(PluralRule::Arabic.category(n), Few, "{n}");
    }
    for n in [11, 12, 13, 19, 20, 26, 99, 111, 199, 1011] {
        assert_eq!(PluralRule::Arabic.category(n), Many, "{n}");
    }
    for n in [
        100, 101, 102, 200, 201, 202, 300, 400, 500, 600, 1000, 1001, 1002, 10_000, 100_000,
        1_000_000,
    ] {
        assert_eq!(PluralRule::Arabic.category(n), Other, "{n}");
    }
    let missing = select_coverage(PluralRule::Arabic, &[1, 2], &[]).unwrap_err();
    assert!(missing.contains("zero"), "{missing}");
    assert_eq!(
        select_coverage(PluralRule::Arabic, &[], &[Zero, One, Two, Few, Many]),
        Ok(())
    );
}
