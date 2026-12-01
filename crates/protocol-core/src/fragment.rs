//! The invite link's fragment: the join secret, and optionally the code.
//!
//! ```text
//! /s/<sounding_id>#<join_secret>                  the code is conveyed by voice
//! /s/<sounding_id>#<join_secret>.<code>           the code rides along
//! ```
//!
//! A fragment never reaches a server — browsers do not send it — which is
//! what lets the code travel this way at all. **Only the creator's browser
//! ever composes the second form**: nothing server-side puts a code in a
//! link, which is why `sounding_protocol::join_url` has no code parameter
//! (`docs/privacy.md` §1).
//!
//! # Why the code sometimes cannot be encoded
//!
//! Only a code made of wordlist-shaped words — lowercase ASCII letters
//! separated by single spaces — can ride a link. Anything a human invented
//! ("see you at 4", `hunter2!`) returns [`FragmentError::CodeNotLinkable`],
//! and the shell falls back to "I'll share the code myself".
//!
//! That is a feature, not a limitation worked around. A code in a link is
//! only private from *us*; it is not private from whoever can read the
//! channel the link travels on. A human who types their own code is a human
//! who means to convey it out of band, and refusing to encode it keeps that
//! separation instead of quietly undoing it. It also means the encoding needs
//! no escaping: [`FRAGMENT_CODE_DELIMITER`] and [`FRAGMENT_WORD_SEPARATOR`]
//! cannot occur inside either field, so parsing is unambiguous and
//! percent-encoding never enters the picture.
//!
//! Stripping the code from a link is therefore the only tampering that
//! "works", and it fails safe: the joiner gets an empty box and cannot start
//! until a human tells them the code.
//!
//! The browser app and the native client both parse with this module. It
//! carries the frozen vector, exactly as [`crate::Envelope`]'s codec does,
//! so a second implementation can check itself against it.

use crate::Code;

/// Separates the join secret from the code. Absent from both alphabets — see
/// the tests, which prove it.
pub const FRAGMENT_CODE_DELIMITER: char = '.';

/// Stands in for the spaces between a code's words. A typed code is spoken as
/// words with spaces; a URL fragment is happier without them, and a hyphen
/// cannot occur inside a wordlist word.
pub const FRAGMENT_WORD_SEPARATOR: char = '-';

/// What a `/s/<id>#…` fragment carries.
///
/// `Debug` shows whether a code is present but never what it is: the code is
/// under the same never-log rule as a Bound. The join secret is a capability
/// (it binds the Respondent's slot), so it is never rendered either.
#[derive(Clone, PartialEq, Eq)]
pub struct Fragment {
    /// The Respondent's capability token.
    pub join_secret: String,
    /// The code, if the link carries one; `None` is the empty-box sentinel
    /// that puts the client in spoken mode.
    pub code: Option<String>,
}

impl std::fmt::Debug for Fragment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Fragment {{ join_secret: <redacted>, code: {} }}",
            if self.code.is_some() {
                "<set>"
            } else {
                "<none>"
            }
        )
    }
}

/// Why a fragment could not be parsed or composed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FragmentError {
    /// Nothing before the delimiter: there is no Sounding to join.
    NoJoinSecret,
    /// The join secret is not the shape relayd issues (ASCII alphanumeric).
    JoinSecretNotAToken,
    /// The code is not wordlist-shaped, so it cannot ride a link — see the
    /// module docs. On parse, that means the fragment was mangled.
    CodeNotLinkable,
}

impl std::fmt::Display for FragmentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FragmentError::NoJoinSecret => f.write_str("the link carries no join secret"),
            FragmentError::JoinSecretNotAToken => {
                f.write_str("the link's join secret is not a capability token")
            }
            // Never quotes the code back.
            FragmentError::CodeNotLinkable => {
                f.write_str("this code cannot travel in a link; share it yourself")
            }
        }
    }
}

impl std::error::Error for FragmentError {}

impl Fragment {
    /// Reads a fragment, with or without a code.
    pub fn parse(fragment: &str) -> Result<Fragment, FragmentError> {
        let (join_secret, code) = match fragment.split_once(FRAGMENT_CODE_DELIMITER) {
            Some((join_secret, code)) => (join_secret, Some(code)),
            None => (fragment, None),
        };
        if join_secret.is_empty() {
            return Err(FragmentError::NoJoinSecret);
        }
        if !join_secret.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err(FragmentError::JoinSecretNotAToken);
        }
        let code = match code {
            None => None,
            Some(code) => Some(decode_code(code)?),
        };
        Ok(Fragment {
            join_secret: join_secret.to_string(),
            code,
        })
    }

    /// Composes a fragment. `code` is what the box holds — it is normalized
    /// here, so the link carries the form both clients will key from.
    pub fn encode(join_secret: &str, code: Option<&str>) -> Result<String, FragmentError> {
        if join_secret.is_empty() {
            return Err(FragmentError::NoJoinSecret);
        }
        if !join_secret.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err(FragmentError::JoinSecretNotAToken);
        }
        match code {
            None => Ok(join_secret.to_string()),
            Some(code) => {
                let code = Code::new(code).map_err(|_| FragmentError::CodeNotLinkable)?;
                let code = encode_code(code.as_str())?;
                Ok(format!("{join_secret}{FRAGMENT_CODE_DELIMITER}{code}"))
            }
        }
    }
}

/// A normalized code as link text, or [`FragmentError::CodeNotLinkable`] if it
/// is not lowercase ASCII words separated by single spaces.
fn encode_code(normalized: &str) -> Result<String, FragmentError> {
    if !is_wordlist_shaped(normalized, ' ') {
        return Err(FragmentError::CodeNotLinkable);
    }
    Ok(normalized.replace(' ', &FRAGMENT_WORD_SEPARATOR.to_string()))
}

/// Link text back to a typed code.
fn decode_code(encoded: &str) -> Result<String, FragmentError> {
    if !is_wordlist_shaped(encoded, FRAGMENT_WORD_SEPARATOR) {
        return Err(FragmentError::CodeNotLinkable);
    }
    Ok(encoded.replace(FRAGMENT_WORD_SEPARATOR, " "))
}

/// One or more non-empty runs of lowercase ASCII letters, joined by single
/// `separator`s. Deliberately checks the *shape*, not membership of
/// [`crate::SAS_WORDS`]: two humans may agree on any words they like, and a
/// wordlist is a nudge rather than a validator.
fn is_wordlist_shaped(text: &str, separator: char) -> bool {
    !text.is_empty()
        && text
            .split(separator)
            .all(|word| !word.is_empty() && word.bytes().all(|b| b.is_ascii_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SAS_WORDS;

    #[test]
    fn a_link_without_a_code_is_the_empty_box_sentinel() {
        let fragment = Fragment::parse("aB3xY").expect("a bare join secret");
        assert_eq!(fragment.join_secret, "aB3xY");
        assert_eq!(fragment.code, None);
        assert_eq!(Fragment::encode("aB3xY", None), Ok("aB3xY".to_string()));
    }

    #[test]
    fn a_link_with_a_code_round_trips() {
        let encoded = Fragment::encode("aB3xY", Some("anchor bagel cactus dagger"))
            .expect("a wordlist-shaped code");
        assert_eq!(encoded, "aB3xY.anchor-bagel-cactus-dagger");

        let fragment = Fragment::parse(&encoded).expect("our own encoding");
        assert_eq!(fragment.join_secret, "aB3xY");
        assert_eq!(fragment.code.as_deref(), Some("anchor bagel cactus dagger"));
    }

    #[test]
    fn encoding_normalizes_the_code_it_puts_in_the_link() {
        // Whatever the box looked like, the link carries the form both
        // clients will actually key from.
        assert_eq!(
            Fragment::encode("s", Some("  Anchor   BAGEL ")),
            Ok("s.anchor-bagel".to_string())
        );
    }

    #[test]
    fn only_a_wordlist_shaped_code_can_ride_a_link() {
        // A code a human invented cannot be encoded — which is the right
        // failure: it forces the spoken flow, and the spoken flow is the one
        // that survives a reader of the link channel.
        for invented in [
            "hunter2!",
            "see you at 4",
            "anchor.bagel",
            "anchor-bagel",
            "üñî",
        ] {
            assert_eq!(
                Fragment::encode("s", Some(invented)),
                Err(FragmentError::CodeNotLinkable),
                "{invented} must not go in a link"
            );
        }
        assert_eq!(
            Fragment::encode("s", Some("   ")),
            Err(FragmentError::CodeNotLinkable)
        );
    }

    #[test]
    fn the_delimiter_and_the_separator_cannot_occur_inside_either_field() {
        // The proof the delimiter is unambiguous. The join secret is relayd's
        // `random_token`: 22 ASCII alphanumerics (asserted against the
        // generator itself by relayd's own tests, which are not in this tree). The code's
        // link-encodable alphabet is the SAS wordlist, which is lowercase
        // ASCII letters and nothing else.
        for delimiter in [FRAGMENT_CODE_DELIMITER, FRAGMENT_WORD_SEPARATOR] {
            assert!(!delimiter.is_ascii_alphanumeric(), "{delimiter}");
            for word in SAS_WORDS {
                assert!(!word.contains(delimiter), "{word} contains {delimiter}");
            }
        }
        assert_eq!(FRAGMENT_CODE_DELIMITER, '.');
        assert_eq!(FRAGMENT_WORD_SEPARATOR, '-');
    }

    #[test]
    fn parsing_refuses_anything_that_is_not_our_own_encoding() {
        assert_eq!(Fragment::parse(""), Err(FragmentError::NoJoinSecret));
        assert_eq!(Fragment::parse(".anchor"), Err(FragmentError::NoJoinSecret));
        assert_eq!(
            Fragment::parse("aB3xY."),
            Err(FragmentError::CodeNotLinkable)
        );
        assert_eq!(
            Fragment::parse("aB3xY.anchor.bagel"),
            Err(FragmentError::CodeNotLinkable)
        );
        assert_eq!(
            Fragment::parse("aB3xY.anchor--bagel"),
            Err(FragmentError::CodeNotLinkable)
        );
        assert_eq!(
            Fragment::parse("aB3xY.Anchor"),
            Err(FragmentError::CodeNotLinkable)
        );
        assert_eq!(
            Fragment::parse("aB3xY.hunter2"),
            Err(FragmentError::CodeNotLinkable)
        );
        assert_eq!(
            Fragment::parse("aB3x!.anchor"),
            Err(FragmentError::JoinSecretNotAToken)
        );
        // Stripping the code is the safe direction and must keep working:
        // the joiner gets an empty box and has to be told the code.
        assert_eq!(
            Fragment::parse("aB3xY").expect("still a valid link").code,
            None
        );
    }

    #[test]
    fn a_fragment_never_renders_its_code_or_its_secret() {
        let fragment = Fragment::parse("aB3xY.anchor-bagel").expect("a coded link");
        let rendered = format!("{fragment:?}");
        assert_eq!(
            rendered,
            "Fragment { join_secret: <redacted>, code: <set> }"
        );
        assert!(!rendered.contains("anchor"));
        assert!(!rendered.contains("aB3xY"));
        let bare = Fragment::parse("aB3xY").expect("a bare link");
        assert_eq!(
            format!("{bare:?}"),
            "Fragment { join_secret: <redacted>, code: <none> }"
        );
    }

    #[test]
    fn the_fragment_is_a_frozen_vector() {
        // A second implementation of this format must produce exactly this
        // string, as with the envelope codec's vector.
        assert_eq!(
            Fragment::encode("Kf3Qz9WbN2pR7sT1vX4yZ6", Some("anchor bagel cactus dagger")),
            Ok("Kf3Qz9WbN2pR7sT1vX4yZ6.anchor-bagel-cactus-dagger".to_string())
        );
    }
}
