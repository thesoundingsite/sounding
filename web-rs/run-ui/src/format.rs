//! Pure display formatting: countdowns, digit grouping and byte sizes. No
//! protocol logic, no I/O. The logic lives here — which duration band, where
//! the digit groups fall — and the words live in the catalog's `format`
//! section: unit names and the grouping separator are language, not logic.

use sounding_web_copy::format as copy;

/// Renders a countdown of whole seconds with its unit named at every
/// band — "2d 23h", "4h 05m", "57 min", "45 s" — because the colon forms
/// misread ("57:07" scans as 57 hours). Precision narrows as the horizon
/// grows: exact seconds only under a minute. The zero-padded fields
/// reach the catalog pre-padded: padding is formatting, which a Fluent
/// placeable does not do.
pub fn format_countdown(total_seconds: u64) -> String {
    let days = total_seconds / 86_400;
    let hours = (total_seconds % 86_400) / 3600;
    let minutes = (total_seconds % 3600) / 60;
    if days > 0 {
        copy::countdown_days(days, &format!("{hours:02}"))
    } else if hours > 0 {
        copy::countdown_hours(hours, &format!("{minutes:02}"))
    } else if minutes > 0 {
        copy::countdown_minutes(minutes)
    } else {
        copy::countdown_seconds(total_seconds % 60)
    }
}

/// Grouped digits in the shipped page's locale, for the out-of-range
/// message's bounds.
/// The separator is the locale's (its metadata, not its copy: a
/// translator has no business editing it).
pub fn format_grouped(value: u64) -> String {
    let digits = value.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push_str(sounding_web_copy::current().group_separator());
        }
        grouped.push(c);
    }
    grouped
}

/// Byte sizes, band by band: whole bytes under a thousand, whole
/// kilobytes, megabytes to one decimal — the unit named by the catalog.
/// (The decimal point is not yet the locale's: the metadata carries a
/// grouping separator only.)
pub fn fmt_bytes(n: usize) -> String {
    if n >= 1_000_000 {
        copy::megabytes(&format!("{:.1}", n as f64 / 1_000_000.0))
    } else if n >= 1_000 {
        copy::kilobytes(&((n as f64 / 1_000.0).round() as u64).to_string())
    } else {
        copy::bytes(&n.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The four bands, at the emit script's probe values and the band
    /// edges.
    #[test]
    fn the_countdown_names_its_unit_at_every_band() {
        assert_eq!(format_countdown(45), "45 s");
        assert_eq!(format_countdown(0), "0 s");
        assert_eq!(format_countdown(59), "59 s");
        assert_eq!(format_countdown(60), "1 min");
        assert_eq!(format_countdown(57 * 60 + 7), "57 min");
        assert_eq!(format_countdown(4 * 3600 + 5 * 60), "4h 05m");
        assert_eq!(format_countdown(3600), "1h 00m");
        assert_eq!(format_countdown(2 * 86_400 + 23 * 3600), "2d 23h");
        assert_eq!(format_countdown(86_400), "1d 00h");
    }

    #[test]
    fn grouping_matches_the_locale_string() {
        assert_eq!(format_grouped(1), "1");
        assert_eq!(format_grouped(999), "999");
        assert_eq!(format_grouped(1_000), "1,000");
        assert_eq!(format_grouped(1_000_000_000), "1,000,000,000");
    }

    /// The byte bands, with the unit the catalog's: a locale that names
    /// kilobytes differently changes the suffix without a line of logic
    /// moving.
    #[test]
    fn the_byte_bands_take_their_unit_from_the_catalog() {
        assert_eq!(fmt_bytes(999), "999 B");
        assert_eq!(fmt_bytes(1_000), "1 KB");
        assert_eq!(fmt_bytes(49_400), "49 KB");
        assert_eq!(fmt_bytes(142_908), "143 KB");
        assert_eq!(fmt_bytes(1_100_000), "1.1 MB");
        assert_eq!(fmt_bytes(49_400), copy::kilobytes("49"));
        assert_eq!(fmt_bytes(1_100_000), copy::megabytes("1.1"));
    }
}
