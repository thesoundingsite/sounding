//! Pure validation for a locally-entered Bound — the user-facing range
//! check the run itself leaves to its caller. Whole units of whatever
//! the two parties agreed on, `MIN_BOUND..=MAX_BOUND` from the one contract source. The
//! string the user typed never leaves this module in any other form.

use sounding_protocol_core::{MAX_BOUND, MIN_BOUND};

use crate::format::format_grouped;

/// A digit's value in the scripts an offered locale's keyboard produces:
/// ASCII; Arabic-Indic (U+0660–U+0669, the Arabic layout's); Extended
/// Arabic-Indic (U+06F0–U+06F9, the Persian and Urdu layouts an Arabic
/// reader may also have); and fullwidth (U+FF10–U+FF19, what a Chinese
/// IME emits until it is switched to half-width). Unicode has many more
/// decimal-digit runs; these are the ones behind a carried catalog, and
/// anything else is refused like any other non-digit.
fn digit_value(c: char) -> Option<u32> {
    if let Some(digit) = c.to_digit(10) {
        return Some(digit);
    }
    ['\u{0660}', '\u{06F0}', '\u{FF10}']
        .into_iter()
        .map(|zero| u32::from(c).wrapping_sub(u32::from(zero)))
        .find(|offset| *offset < 10)
}

/// The typed Bound, or the message the form shows inline. The box is
/// read in the page's language: the current locale's grouping separator
/// ("1.000" in German, "1 000" in French) and whitespace of any kind fall
/// away where they group the digits in threes, and are refused elsewhere, and each remaining character must be a digit in one of
/// `digit_value`'s scripts. The value is a number from here on — the
/// wire never sees the typed string, in any script.
pub fn validate_bound(raw: &str) -> Result<u64, String> {
    let separator = sounding_web_copy::current().group_separator();
    // A separator (or whitespace, the French one) is only one where it
    // groups digits in threes: "100,5" is a decimal comma or a typo, not
    // 1,005, and stripping it would run a tenfold-wrong Bound silently.
    const BREAK: char = '\u{1}';
    let marked: String = raw
        .trim()
        .replace(separator, &BREAK.to_string())
        .chars()
        .map(|c| if c.is_whitespace() { BREAK } else { c })
        .collect();
    let mut groups = marked.split(BREAK);
    if marked.contains(BREAK) {
        let first = groups.next().unwrap_or_default().chars().count();
        if !(1..=3).contains(&first) || groups.any(|g| g.chars().count() != 3) {
            return Err(sounding_web_copy::bound::not_integer().to_string());
        }
    }
    let typed: Vec<char> = raw
        .replace(separator, "")
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    if typed.is_empty() {
        return Err(sounding_web_copy::bound::empty().to_string());
    }
    let mut digits = String::with_capacity(typed.len());
    for c in typed {
        match digit_value(c) {
            Some(digit) => digits.push(char::from(b'0' + digit as u8)),
            None => return Err(sounding_web_copy::bound::not_integer().to_string()),
        }
    }
    // A digit string too long for u64 is out of range, not a non-integer.
    let out_of_range = || {
        sounding_web_copy::bound::out_of_range(
            &format_grouped(MIN_BOUND),
            &format_grouped(MAX_BOUND),
        )
    };
    let value: u64 = digits.parse().map_err(|_| out_of_range())?;
    if !(MIN_BOUND..=MAX_BOUND).contains(&value) {
        return Err(out_of_range());
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The validation decision table: empty, non-integer, range edges, and
    /// the overflow-is-out-of-range case.
    #[test]
    fn the_validation_table() {
        assert!(validate_bound("").unwrap_err().contains("whole number"));
        assert!(validate_bound("  ").unwrap_err().contains("whole number"));
        assert!(validate_bound("12.5").unwrap_err().contains("digits only"));
        assert!(validate_bound("-3").unwrap_err().contains("digits only"));
        assert!(validate_bound("1e9").unwrap_err().contains("digits only"));
        assert_eq!(validate_bound("1"), Ok(1));
        assert_eq!(validate_bound(" 425000 "), Ok(425_000));
        assert_eq!(validate_bound("1000000000"), Ok(1_000_000_000));
        let over = validate_bound("1000000001").unwrap_err();
        assert_eq!(over, "Enter a whole number between 1 and 1,000,000,000.");
        assert_eq!(validate_bound("99999999999999999999999").unwrap_err(), over);
        assert_eq!(validate_bound("0").unwrap_err(), over);
    }

    /// A separator is only a separator where it groups digits in threes. A
    /// comma anywhere else on an English page is a decimal comma or a typo,
    /// and reading "100,5" as 1,005 would run a tenfold-wrong Bound without
    /// a word. The same holds for whitespace, the French separator.
    #[test]
    fn a_separator_that_does_not_group_in_threes_is_refused() {
        use sounding_web_copy::{Locale, with_current};

        for typed in [
            "100,5", "1,0", "1,00", "1,0000", "1000,000", ",100", "100,", "1,,000",
        ] {
            assert!(
                validate_bound(typed).unwrap_err().contains("digits only"),
                "{typed:?} must be refused"
            );
        }
        assert!(with_current(Locale::De, || validate_bound("1.5")).is_err());
        assert!(with_current(Locale::Fr, || validate_bound("1 00")).is_err());
        // Well-grouped input still reads, in any locale.
        assert_eq!(validate_bound("12,345,678"), Ok(12_345_678));
        assert_eq!(validate_bound("999,999"), Ok(999_999));
        assert_eq!(
            with_current(Locale::Fr, || validate_bound("12 345")),
            Ok(12_345)
        );
    }

    /// The box is read in the page's language: the locale's own grouping
    /// separator and any whitespace fall away, and a digit in another
    /// script is the digit it is. What comes out is the number — the
    /// wire value is a `u64`, never the typed string.
    #[test]
    fn the_locales_grouping_and_other_scripts_digits_read_as_the_number() {
        use sounding_web_copy::{Locale, de, with_current};

        assert_eq!(
            with_current(Locale::De, || validate_bound("1.000")),
            Ok(1_000)
        );
        assert_eq!(
            with_current(Locale::Fr, || validate_bound("1\u{202F}000")),
            Ok(1_000)
        );
        assert_eq!(
            with_current(Locale::Fr, || validate_bound("1 000")),
            Ok(1_000)
        );
        assert_eq!(with_current(Locale::Ar, || validate_bound("٤٢٥")), Ok(425));
        assert_eq!(
            with_current(Locale::Ar, || validate_bound("٤٢٥,٠٠٠")),
            Ok(425_000)
        );
        assert_eq!(validate_bound("1,000,000"), Ok(1_000_000));
        // Another locale's separator is still a symbol here, and a decimal
        // is still a decimal there.
        assert!(validate_bound("1.000").unwrap_err().contains("digits only"));
        assert_eq!(
            with_current(Locale::De, || validate_bound("12,5")).unwrap_err(),
            de::bound::NOT_INTEGER
        );
        // Whitespace alone is still nothing.
        assert!(
            with_current(Locale::Fr, || validate_bound("\u{202F} "))
                .unwrap_err()
                .contains("nombre")
        );
    }
}
