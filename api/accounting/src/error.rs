//! Accounting's closed error vocabulary, and the one error shape it rides.
//!
//! The shape is relayd's, for relayd's reasons: dropshot's native body —
//! `{"error_code": …, "message": …, "request_id": …}` — everywhere, because
//! a path no endpoint claims and a method a path does not offer can never
//! carry a custom error type, so adopting dropshot's own is what makes
//! *every* error one shape.
//!
//! The vocabulary is accounting's own and is frozen here rather than left to
//! the server, because a client branches on it: the shell's out-of-credits
//! screen is [`AccountingErrorCode::InsufficientCredits`], and the broker's
//! retry rule is the difference between [`AccountingErrorCode::WrongState`]
//! (definitive — the credit was reversed) and
//! [`AccountingErrorCode::SettleUnavailable`] (ambiguous — retry the same
//! call).
//!
//! `error_code` reaches a client as a plain string, which is the seam where a
//! closed vocabulary could quietly become an open one. [`error`] and
//! [`error_with`] are the only spellers, and `contract/accounting-error-codes.json`
//! is the same list where a non-Rust client can read it.

use dropshot::{ErrorStatusCode, HttpError};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Why accounting refused. Closed, and small on purpose: several distinct
/// internal failures answer with one code where distinguishing them would
/// hand back an oracle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AccountingErrorCode {
    /// The body did not say what it must — a malformed address, a negative
    /// request size, a missing field.
    InvalidRequest,
    /// No session, or one that expired or was logged out.
    InvalidToken,
    /// The magic-link token is unknown, expired, or already spent. One code
    /// for all three: a distinguishing answer tells a guesser which half of
    /// the guess was right.
    InvalidLink,
    /// The signup code is unknown or already redeemed. One code, for
    /// [`Self::InvalidLink`]'s reason. From `request-link` it means *unknown*
    /// only — a redeemed code answers 204 there, so a code's state is not an
    /// oracle about its owner; from `verify` it means a new account's code was
    /// spent first, or it carried none while the gate is on.
    InvalidSignupCode,
    /// The balance is below 1. The shell's out-of-credits screen is this
    /// code's UI.
    InsufficientCredits,
    /// relayd answered definitively that the Sounding is not settleable: it
    /// is not in `DRAFT`, or there is no such Sounding. The spend has been
    /// reversed by the time this is returned — unless the caller's own spend
    /// row predates the call, in which case the authorize succeeded earlier
    /// and this code is never reached.
    WrongState,
    /// relayd could not be reached, or answered in a way that leaves the
    /// settle's outcome unknown — a timeout, a 5xx, a refused connection.
    /// **Retryable**: the spend stands, and a retry re-attempts the settle
    /// without spending again.
    SettleUnavailable,
    /// The account's ask is already open — feedback newer than its last
    /// top-up and younger than a day — so this submission was refused. Said
    /// plainly, unlike the per-address link throttle's silent 204: that
    /// silence closes an enumeration oracle against unauthenticated probers,
    /// and this caller has already proved who they are — a silent drop would
    /// only throw their words away. Also the answer of the per-network limit
    /// on any operation (too many requests from one IP address), which
    /// depends on the caller's network alone.
    RateLimited,
    /// The API key named in the path is not one of the caller's: unknown, or
    /// another account's. One code for both, so the endpoint is no oracle for
    /// other accounts' key ids.
    NoSuchKey,
    /// The account already holds the most live keys it may mint itself
    /// (ten). Revoke one, then mint again.
    TooManyKeys,
}

impl AccountingErrorCode {
    /// Every code, in the order the artifact and the tests use.
    pub const ALL: [AccountingErrorCode; 10] = [
        AccountingErrorCode::InvalidRequest,
        AccountingErrorCode::InvalidToken,
        AccountingErrorCode::InvalidLink,
        AccountingErrorCode::InvalidSignupCode,
        AccountingErrorCode::InsufficientCredits,
        AccountingErrorCode::WrongState,
        AccountingErrorCode::SettleUnavailable,
        AccountingErrorCode::RateLimited,
        AccountingErrorCode::NoSuchKey,
        AccountingErrorCode::TooManyKeys,
    ];

    /// The wire spelling — what serde writes and what `error_code` carries.
    pub fn as_str(self) -> &'static str {
        match self {
            AccountingErrorCode::InvalidRequest => "invalid_request",
            AccountingErrorCode::InvalidToken => "invalid_token",
            AccountingErrorCode::InvalidLink => "invalid_link",
            AccountingErrorCode::InvalidSignupCode => "invalid_signup_code",
            AccountingErrorCode::InsufficientCredits => "insufficient_credits",
            AccountingErrorCode::WrongState => "wrong_state",
            AccountingErrorCode::SettleUnavailable => "settle_unavailable",
            AccountingErrorCode::RateLimited => "rate_limited",
            AccountingErrorCode::NoSuchKey => "no_such_key",
            AccountingErrorCode::TooManyKeys => "too_many_keys",
        }
    }
}

/// HTTP status for each code. One mapping, so a client can key off the code
/// and treat the status as a hint.
pub fn status_for(code: AccountingErrorCode) -> ErrorStatusCode {
    match code {
        AccountingErrorCode::InvalidRequest => ErrorStatusCode::BAD_REQUEST,
        AccountingErrorCode::InvalidToken => ErrorStatusCode::UNAUTHORIZED,
        AccountingErrorCode::InvalidLink => ErrorStatusCode::BAD_REQUEST,
        AccountingErrorCode::InvalidSignupCode => ErrorStatusCode::BAD_REQUEST,
        AccountingErrorCode::InsufficientCredits => ErrorStatusCode::PAYMENT_REQUIRED,
        AccountingErrorCode::WrongState => ErrorStatusCode::CONFLICT,
        AccountingErrorCode::SettleUnavailable => ErrorStatusCode::SERVICE_UNAVAILABLE,
        AccountingErrorCode::RateLimited => ErrorStatusCode::TOO_MANY_REQUESTS,
        AccountingErrorCode::NoSuchKey => ErrorStatusCode::NOT_FOUND,
        AccountingErrorCode::TooManyKeys => ErrorStatusCode::CONFLICT,
    }
}

/// The canned message for each code. Deliberately says nothing an error page
/// would not: no address, no code, no token, no id.
pub fn error_message(code: AccountingErrorCode) -> &'static str {
    match code {
        AccountingErrorCode::InvalidRequest => "invalid request",
        AccountingErrorCode::InvalidToken => "invalid token",
        AccountingErrorCode::InvalidLink => "this link is not valid",
        AccountingErrorCode::InvalidSignupCode => "this signup code is not valid",
        AccountingErrorCode::InsufficientCredits => "not enough credits",
        AccountingErrorCode::WrongState => "this sounding is not in a state that allows that",
        AccountingErrorCode::SettleUnavailable => "could not authorize right now; try again",
        AccountingErrorCode::RateLimited => "too many requests; wait a bit and try again",
        AccountingErrorCode::NoSuchKey => "no such key",
        AccountingErrorCode::TooManyKeys => {
            "this account has the most keys it may hold; revoke one first"
        }
    }
}

/// A refusal carrying the code's own canned message.
pub fn error(code: AccountingErrorCode) -> HttpError {
    error_with(code, error_message(code).to_string())
}

/// A refusal carrying a specific message.
///
/// The message is the *external* half of dropshot's error: it is sent to the
/// client and it is logged. A caller must never put a token, a signup code,
/// or an email address in one.
pub fn error_with(code: AccountingErrorCode, message: String) -> HttpError {
    HttpError {
        status_code: status_for(code),
        error_code: Some(code.as_str().to_string()),
        headers: None,
        // Both halves are the same text, for relayd's reason: we have nothing
        // to say to an operator that we are not willing to say to the client,
        // and a divergence between the two is how a secret ends up in a log.
        internal_message: message.clone(),
        external_message: message,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_code_maps_to_a_status_and_a_message() {
        let expected = [
            (AccountingErrorCode::InvalidRequest, 400, "invalid request"),
            (AccountingErrorCode::InvalidToken, 401, "invalid token"),
            (
                AccountingErrorCode::InvalidLink,
                400,
                "this link is not valid",
            ),
            (
                AccountingErrorCode::InvalidSignupCode,
                400,
                "this signup code is not valid",
            ),
            (
                AccountingErrorCode::InsufficientCredits,
                402,
                "not enough credits",
            ),
            (
                AccountingErrorCode::WrongState,
                409,
                "this sounding is not in a state that allows that",
            ),
            (
                AccountingErrorCode::SettleUnavailable,
                503,
                "could not authorize right now; try again",
            ),
            (
                AccountingErrorCode::RateLimited,
                429,
                "too many requests; wait a bit and try again",
            ),
            (AccountingErrorCode::NoSuchKey, 404, "no such key"),
            (
                AccountingErrorCode::TooManyKeys,
                409,
                "this account has the most keys it may hold; revoke one first",
            ),
        ];
        assert_eq!(expected.len(), AccountingErrorCode::ALL.len());
        for (code, status, message) in expected {
            assert_eq!(status_for(code).as_status().as_u16(), status, "{code:?}");
            assert_eq!(error_message(code), message, "{code:?}");
        }
    }

    #[test]
    fn the_error_code_on_the_wire_is_the_vocabulary_serde_uses() {
        for code in AccountingErrorCode::ALL {
            let http = error(code);
            assert_eq!(
                http.error_code.as_deref(),
                Some(serde_json::to_value(code).unwrap().as_str().unwrap()),
                "{code:?}"
            );
            assert_eq!(http.external_message, error_message(code));
            assert_eq!(http.internal_message, http.external_message);
        }
    }
}
