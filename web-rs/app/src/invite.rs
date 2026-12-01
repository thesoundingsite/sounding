//! The invite link's parse. Pure: the caller hands in the path and the raw
//! fragment, so every rule is a native test. The fragment is read once, held
//! only in memory, and never fetched, logged, or stored beyond that — browsers
//! never send fragments, and the page keeps that contract.

use sounding_protocol::fragment::Fragment;

/// What a well-formed `/s/<sounding_id>#<fragment>` link carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invite {
    pub sounding_id: String,
    pub join_secret: String,
    /// From the fragment, or `""` — the empty-box sentinel (spoken mode /
    /// no code in the link).
    pub code: String,
}

/// The parse: the id is the last path segment, the fragment is
/// everything after `#` (the caller strips the `#`). `None` is the
/// incomplete-invite screen — a mangled fragment reaches
/// `Fragment::parse` as a bad join secret and lands there too; stripping
/// the code is the one tampering direction that stays safe.
pub fn parse_invite(pathname: &str, fragment: &str) -> Option<Invite> {
    let sounding_id = pathname
        .strip_prefix("/s/")
        .filter(|rest| !rest.is_empty() && !rest.contains('/'))?;
    if fragment.is_empty() {
        return None;
    }
    let parsed = Fragment::parse(fragment).ok()?;
    Some(Invite {
        sounding_id: sounding_id.to_string(),
        join_secret: parsed.join_secret,
        code: parsed.code.unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Both link forms parse; the code rides or the box is empty.
    #[test]
    fn both_link_forms_parse() {
        let with_code = parse_invite("/s/snd_1", "a1B2c3.amber-canyon").expect("parses");
        assert_eq!(with_code.sounding_id, "snd_1");
        assert_eq!(with_code.join_secret, "a1B2c3");
        assert_eq!(with_code.code, "amber canyon");

        let spoken = parse_invite("/s/snd_1", "a1B2c3").expect("parses");
        assert_eq!(spoken.code, "", "the empty-box sentinel");
    }

    /// The incomplete-invite cases — wrong path, empty fragment,
    /// mangled fragment.
    #[test]
    fn incomplete_invites_are_none() {
        assert_eq!(parse_invite("/", "a1B2c3"), None);
        assert_eq!(parse_invite("/s/", "a1B2c3"), None);
        assert_eq!(parse_invite("/s/a/b", "a1B2c3"), None);
        assert_eq!(parse_invite("/s/snd_1", ""), None);
        assert_eq!(
            parse_invite("/s/snd_1", "not a token!"),
            None,
            "a mangled fragment is a bad join secret"
        );
    }
}
