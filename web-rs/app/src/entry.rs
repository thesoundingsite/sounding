//! Which app a pathname mounts: one crate, one bundle, path-routed at mount.
//! `/s/…` is the Respondent's join app — the invite's served shape;
//! every other path is the Initiator entry. The decision is pure so the routing
//! rule is natively testable apart from the wasm mount.

/// The two mounts `main.rs` picks between.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    /// The Respondent's join app (`crate::app::App`).
    Join,
    /// The Initiator entry (`crate::initiator`).
    Initiator,
}

/// `/s` and everything under `/s/` mount the join app — a bare `/s`
/// carries no Sounding id and lands on the incomplete-invite screen,
/// exactly as the served join page would. Everything else is
/// the Initiator's.
pub fn entry_for_pathname(pathname: &str) -> Entry {
    if pathname == "/s" || pathname.starts_with("/s/") {
        Entry::Join
    } else {
        Entry::Initiator
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invite_paths_mount_the_join_app() {
        assert_eq!(entry_for_pathname("/s/abc123"), Entry::Join);
        assert_eq!(entry_for_pathname("/s/"), Entry::Join);
        // No id: the join app's own incomplete-invite screen.
        assert_eq!(entry_for_pathname("/s"), Entry::Join);
    }

    #[test]
    fn everything_else_mounts_the_initiator_entry() {
        assert_eq!(entry_for_pathname("/"), Entry::Initiator);
        assert_eq!(entry_for_pathname(""), Entry::Initiator);
        // A prefix match must be on the segment, not the letter.
        assert_eq!(entry_for_pathname("/settings"), Entry::Initiator);
        assert_eq!(entry_for_pathname("/soundings"), Entry::Initiator);
    }
}
