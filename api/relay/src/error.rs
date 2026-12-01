//! The one error shape, and the mapping from our closed vocabulary onto it.
//!
//! The REST error body is dropshot's own —
//!
//! ```json
//! {"error_code":"invalid_token","message":"invalid token","request_id":"…"}
//! ```
//!
//! — and the machine-readable [`ErrorCode`] rides `error_code`, which is the
//! field a client branches on.
//!
//! The reason it is dropshot's own rather than a custom type of ours is that
//! this is the *only* shape some errors can ever have. A path no endpoint
//! claims, a method a path does not offer, and a `#[channel]` endpoint's
//! pre-upgrade failures never reach a handler, so they can never carry a
//! custom error type; dropshot answers for them in this shape. Adopting it
//! everywhere is what makes `bad_body`'s rule — *every* error comes back in
//! one shape, so a client needs one error mapping and not two — true of the
//! whole surface rather than of the handler half of it. It also keeps
//! `openapi.json` honest: one `Error` schema, shared by the REST endpoints,
//! the channel, and the router, with `error_code` optional because the
//! router's own answers genuinely omit it.
//!
//! What this module adds on top is the typing: [`error`] and [`error_with`]
//! are the only way an `error_code` is ever spelled, so the vocabulary cannot
//! drift.

use dropshot::{ErrorStatusCode, HttpError};
use sounding_protocol::ErrorCode;

/// HTTP status for each shared error code. One mapping, so a client can key
/// off the code and treat the status as a hint.
///
/// Typed as dropshot's 4xx/5xx-only refinement of `http::StatusCode`.
pub fn status_for(code: ErrorCode) -> ErrorStatusCode {
    match code {
        ErrorCode::SoundingNotFound => ErrorStatusCode::NOT_FOUND,
        ErrorCode::InvalidToken => ErrorStatusCode::UNAUTHORIZED,
        ErrorCode::SlotTaken => ErrorStatusCode::CONFLICT,
        ErrorCode::InvalidRequest => ErrorStatusCode::BAD_REQUEST,
        ErrorCode::SoundingExpired => ErrorStatusCode::GONE,
        ErrorCode::WrongState => ErrorStatusCode::CONFLICT,
        ErrorCode::BufferOverflow => ErrorStatusCode::PAYLOAD_TOO_LARGE,
        ErrorCode::ProtocolViolation => ErrorStatusCode::BAD_REQUEST,
        ErrorCode::RateLimited => ErrorStatusCode::TOO_MANY_REQUESTS,
    }
}

/// The canned message for each code.
pub fn error_message(code: ErrorCode) -> &'static str {
    match code {
        ErrorCode::SoundingNotFound => "no such sounding",
        ErrorCode::InvalidToken => "invalid token",
        ErrorCode::SlotTaken => "slot already has a live connection",
        ErrorCode::InvalidRequest => "invalid request",
        ErrorCode::SoundingExpired => "this sounding has expired",
        ErrorCode::WrongState => "this sounding is not in a state that allows that",
        ErrorCode::BufferOverflow => "buffer overflow",
        ErrorCode::ProtocolViolation => "protocol violation",
        ErrorCode::RateLimited => "too many requests; wait a bit and try again",
    }
}

/// A refusal carrying the code's own canned message.
pub fn error(code: ErrorCode) -> HttpError {
    error_with(code, error_message(code).to_string())
}

/// A refusal carrying a specific message.
///
/// The message is the *external* half of dropshot's error: it is sent to the
/// client and it is logged. A caller must never put a capability token in one
/// (the logging discipline the API module states).
pub fn error_with(code: ErrorCode, message: String) -> HttpError {
    HttpError {
        status_code: status_for(code),
        error_code: Some(code.as_str().to_string()),
        // No extra response headers: nothing about a refusal belongs anywhere
        // but the body and the status line.
        headers: None,
        // Both halves are the same text. dropshot logs `internal_message` and
        // sends `external_message`; we have nothing to say to an operator that
        // we are not already willing to say to the client, and a divergence
        // between the two is how a token ends up in a log.
        internal_message: message.clone(),
        external_message: message,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_code_maps_to_a_status_and_a_message() {
        // The closed vocabulary, spelled out: a code added to
        // `sounding-protocol` without a mapping here fails to compile in
        // `status_for`, and this pins what the existing ones answer.
        let expected = [
            (ErrorCode::SoundingNotFound, 404, "no such sounding"),
            (ErrorCode::InvalidToken, 401, "invalid token"),
            (
                ErrorCode::SlotTaken,
                409,
                "slot already has a live connection",
            ),
            (ErrorCode::InvalidRequest, 400, "invalid request"),
            (ErrorCode::SoundingExpired, 410, "this sounding has expired"),
            (
                ErrorCode::WrongState,
                409,
                "this sounding is not in a state that allows that",
            ),
            (ErrorCode::BufferOverflow, 413, "buffer overflow"),
            (ErrorCode::ProtocolViolation, 400, "protocol violation"),
            (
                ErrorCode::RateLimited,
                429,
                "too many requests; wait a bit and try again",
            ),
        ];
        for (code, status, message) in expected {
            assert_eq!(status_for(code).as_status().as_u16(), status, "{code:?}");
            assert_eq!(error_message(code), message, "{code:?}");
        }
    }

    #[test]
    fn the_error_code_on_the_wire_is_the_vocabulary_serde_uses() {
        // `error_code` is a string in dropshot's body, so this is the seam
        // where the closed vocabulary could quietly become an open one. The
        // constructor is the only speller, and it spells what serde does.
        for code in [
            ErrorCode::SoundingNotFound,
            ErrorCode::InvalidToken,
            ErrorCode::SlotTaken,
            ErrorCode::InvalidRequest,
            ErrorCode::SoundingExpired,
            ErrorCode::WrongState,
            ErrorCode::BufferOverflow,
            ErrorCode::ProtocolViolation,
            ErrorCode::RateLimited,
        ] {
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
