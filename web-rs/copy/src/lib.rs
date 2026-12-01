//! The copy catalogs' emitter and their generated module: `i18n/en.ftl` is
//! the auditable surface — every user-facing string, with the doc citations as
//! comments — and every other `i18n/<tag>.ftl` is the same entries in another
//! language. [`generate`] turns them into `src/generated.rs`, a committed typed
//! Rust module: one `pub mod <tag>` per locale (one `pub const` per plain
//! entry, one `pub fn` with named parameters per interpolated entry,
//! select-expressions becoming `match`), then the dispatching surface the app
//! calls — the same items as functions, forwarding to [`current`]'s locale.
//! The currency test keeps the committed output what the catalogs generate.
//!
//! The emitter implements the dialect the catalog uses and **rejects** what it
//! does not understand: a Fluent feature outside the dialect is a
//! panic naming the entry, never a silent skip. The dialect:
//!
//! - `## section` group comments carry the section name (camelCase) on their
//!   first line; message ids are the section's kebab-case plus the entry's.
//! - Variables are snake_case and map 1:1 onto Rust parameters; every message
//!   with variables (or term calls) has a signature in `SIGNATURES`, and the
//!   signature and the pattern must use exactly the same names.
//! - Selects appear only as a message's sole content: numeric selectors
//!   (exact-match arms, CLDR plural-category arms under the locale's rule —
//!   [`select_coverage`] refuses a gap or a dead category — plus `*[other]`)
//!   or the two role terms.
//! - Terms: `-role-label`/`-role-hint` (Role selects, becoming `&'static str`
//!   functions, called with one positional variable — Fluent's named term
//!   arguments only admit literals) and text-only terms (inlined into the
//!   consts that reference them).

use std::cell::Cell;

use fluent_syntax::ast;
use fluent_syntax::parser::parse;

mod generated;
pub use generated::*;

/// A parameter's Rust type in a generated signature.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Ty {
    Role,
    Str,
    U64,
    I64,
}

impl Ty {
    fn rust(self) -> &'static str {
        match self {
            Ty::Role => "Role",
            Ty::Str => "&str",
            Ty::U64 => "u64",
            Ty::I64 => "i64",
        }
    }
}

/// The interpolated entries' signatures, by message id. The manifest is the
/// typed half of the catalog: the .ftl names the variables, this table types
/// them, and the emitter refuses a mismatch in either direction.
#[rustfmt::skip]
static SIGNATURES: &[(&str, &[(&str, Ty)])] = &[
    ("consent-intro",             &[("mine", Ty::Role), ("theirs", Ty::Role)]),
    ("consent-expires-in",        &[("remaining", Ty::Str)]),
    ("lobby-expires-in",          &[("remaining", Ty::Str)]),
    ("bound-out-of-range",        &[("min", Ty::Str), ("max", Ty::Str)]),
    ("bound-entry-title",         &[("role", Ty::Role)]),
    ("bound-entry-label",         &[("role", Ty::Role)]),
    ("bound-entry-submit",        &[("role", Ty::Role)]),
    ("trace-handshake-detail",    &[("seq", Ty::U64), ("bytes", Ty::Str), ("first_sealed_seq", Ty::U64)]),
    ("trace-layer0",              &[("seq", Ty::U64), ("from", Ty::U64), ("header_bytes", Ty::U64)]),
    ("trace-layer1",              &[("bytes", Ty::Str)]),
    ("trace-layer2",              &[("phase", Ty::Str), ("plain_bytes", Ty::Str), ("tag_bytes", Ty::U64)]),
    ("trace-burst-row-label",     &[("phase", Ty::Str)]),
    ("trace-burst-label",         &[("count", Ty::U64), ("bytes", Ty::Str)]),
    ("trace-burst-detail",        &[("count", Ty::U64), ("bytes", Ty::Str)]),
    ("trace-tally-seen-frames",   &[("frames", Ty::U64), ("bytes", Ty::Str)]),
    ("free-trace-layer0",         &[("seq", Ty::U64), ("from", Ty::U64), ("header_bytes", Ty::U64)]),
    ("free-trace-layer1",         &[("bytes", Ty::Str)]),
    ("free-trace-tally-seen-frames", &[("frames", Ty::U64), ("bytes", Ty::Str)]),
    ("free-disclosure-server",    &[("host", Ty::Str)]),
    ("free-trace-sealed",         &[("bytes", Ty::Str), ("count", Ty::U64)]),
    ("free-trace-address-row",    &[("address", Ty::Str), ("kind", Ty::Str)]),
    ("free-trace-offered-row",    &[("kind", Ty::Str), ("family", Ty::Str)]),
    ("free-trace-stun-asked",     &[("servers", Ty::Str)]),
    ("free-trace-stun-answered",  &[("servers", Ty::Str)]),
    ("free-trace-path",           &[("ours", Ty::Str), ("theirs", Ty::Str), ("family", Ty::Str), ("protocol", Ty::Str)]),
    ("accounting-soundings-left", &[("credits", Ty::I64)]),
    ("accounting-confirm-balance", &[("credits", Ty::I64)]),
    ("accounting-signed-in-as",   &[("email", Ty::Str)]),
    ("accounting-key-made",              &[("date", Ty::Str)]),
    ("accounting-key-last-used",         &[("date", Ty::Str)]),
    ("accounting-key-revoked",           &[("date", Ty::Str)]),
    ("accounting-key-revoke-confirm",    &[("name", Ty::Str)]),
    ("accounting-key-secret-title",      &[("name", Ty::Str)]),
    ("format-countdown-days",     &[("days", Ty::U64), ("hours", Ty::Str)]),
    ("format-countdown-hours",    &[("hours", Ty::U64), ("minutes", Ty::Str)]),
    ("format-countdown-minutes",  &[("minutes", Ty::U64)]),
    ("format-countdown-seconds",  &[("seconds", Ty::U64)]),
    ("format-bytes",              &[("bytes", Ty::Str)]),
    ("format-kilobytes",          &[("bytes", Ty::Str)]),
    ("format-megabytes",          &[("bytes", Ty::Str)]),
    // The "How it works" page (web/how/), which fills these itself.
    ("how-page-step-of",           &[("step", Ty::U64), ("count", Ty::U64)]),
    ("how-overview-their-pieces",  &[("pieces", Ty::Str)]),
    ("how-detailed-box-stun-sub",  &[("provider", Ty::Str)]),
    ("how-detailed-check-words",   &[("words", Ty::Str)]),
    ("how-detailed-relay-draft",   &[("id", Ty::Str)]),
    ("how-detailed-link",          &[("id", Ty::Str)]),
    ("how-detailed-pay-text-settle", &[("id", Ty::Str)]),
    ("how-detailed-pkt-settle",    &[("id", Ty::Str)]),
    ("how-detailed-relay-paid",    &[("id", Ty::Str)]),
    ("how-detailed-send-text-open", &[("id", Ty::Str)]),
    ("how-detailed-pkt-invite",    &[("id", Ty::Str)]),
    ("how-detailed-opened",        &[("id", Ty::Str)]),
    ("how-detailed-pkt-get-join",  &[("id", Ty::Str)]),
    ("how-detailed-stun",          &[("provider", Ty::Str)]),
    ("how-detailed-free-link",     &[("link", Ty::Str)]),
    ("how-detailed-introducer",    &[("host", Ty::Str)]),
    ("how-detailed-relay-running", &[("id", Ty::Str)]),
    ("how-detailed-meter-relay",   &[("frames", Ty::U64), ("kilobytes", Ty::U64)]),
    ("how-detailed-meter-direct",  &[("frames", Ty::U64), ("kilobytes", Ty::U64)]),
    ("how-detailed-your-ceiling",  &[("number", Ty::Str)]),
    ("how-detailed-your-floor",    &[("number", Ty::Str)]),
    ("how-detailed-fingerprint",   &[("words", Ty::Str)]),
    ("how-detailed-relay-completed", &[("id", Ty::Str)]),
];

fn signature(id: &str) -> Option<&'static [(&'static str, Ty)]> {
    SIGNATURES.iter().find(|(k, _)| *k == id).map(|(_, s)| *s)
}

/// English entries awaiting the translations fan-out (copy changes reach
/// the translated catalogs in one batch, the sweep). A change that needs a
/// new string lands it in `en.ftl` and names its id here, touching no other catalog; until the
/// sweep, every translated catalog speaks English for it — [`generate`]
/// fills the gap from `en.ftl`, and the tree-wide staleness check tolerates
/// the gap for exactly these ids (a reviewer's sheet still marks them
/// missing). The sweep translates each, stamps its hash, and takes it off
/// this list; an id left here after that is caught the moment it leaves
/// `en.ftl`.
static PENDING_FANOUT: &[&str] = &[
    "create-form-error-rate-limited",
    "accounting-error-rate-limited",
    "consent-error-rate-limited",
    "accounting-check-email-junk",
    "accounting-account-open",
    "accounting-account-title",
    "accounting-keys-title",
    "accounting-keys-intro",
    "accounting-keys-loading",
    "accounting-keys-none",
    "accounting-error-keys-load",
    "accounting-key-made",
    "accounting-key-last-used",
    "accounting-key-never-used",
    "accounting-key-revoked",
    "accounting-key-revoke",
    "accounting-key-revoke-confirm",
    "accounting-key-revoke-yes",
    "accounting-key-revoke-no",
    "accounting-key-name-label",
    "accounting-key-mint",
    "accounting-key-minting",
    "accounting-key-secret-title",
    "accounting-key-secret-warning",
    "accounting-key-secret-done",
    "accounting-error-key-name",
    "accounting-error-key-too-many",
    "accounting-error-key",
    "privacy-deletion-sweeper",
    "accounting-delete-open",
    "accounting-delete-title",
    "accounting-delete-body",
    "accounting-delete-confirm",
    "accounting-delete-keep",
    "accounting-deleting",
    "accounting-deleted",
    "accounting-delete-error",
    "privacy-sign-in-retention",
    "privacy-sign-in-email",
    "privacy-sign-in-api-keys",
    "privacy-store-logs",
    "security-threat-address",
    "security-threat-repeat",
    "free-create-title",
    "free-create-disclosure",
    "free-create-submit",
    "free-create-paid",
    "free-create-servers-legend",
    "free-create-servers-public",
    "free-create-servers-map",
    "free-create-servers-host",
    "free-create-stun-legend",
    "free-create-stun-cloudflare",
    "free-create-stun-nextcloud",
    "free-create-stun-stunprotocol",
    "free-link-title",
    "free-link-hint",
    "free-waiting-for-joiner",
    "free-joiner-arrived",
    "free-disclosure-title",
    "free-disclosure-server",
    "free-disclosure-body",
    "free-disclosure-submit",
    "free-disclosure-paid",
    "free-connecting",
    "free-still-waiting",
    "free-result-retention",
    "free-no-path-title",
    "free-no-path-hint",
    "free-no-relay-title",
    "free-no-relay-hint",
    "free-left-title",
    "free-left-hint",
    "free-dropped-title",
    "free-dropped-hint",
    "free-ended-comparing-title",
    "free-privacy-title",
    "free-privacy-one-liner",
    "free-privacy-other-party",
    "free-privacy-relays",
    "free-privacy-stun",
    "free-privacy-host",
    "free-privacy-forwarded",
    "free-privacy-no-server",
    "free-trace-transport",
    "free-trace-dir-ctl-send",
    "free-trace-dir-ctl-recv",
    "free-trace-control-note",
    "free-trace-layer0",
    "free-trace-layer1-tag",
    "free-trace-layer1",
    "free-trace-tally-seen-title",
    "free-trace-tally-seen-frames",
    "free-trace-tally-never-title",
    "free-trace-report-heading",
    "free-trace-relays-heading",
    "free-trace-relay-connecting",
    "free-trace-relay-connected",
    "free-trace-relay-refused",
    "free-trace-relay-closed",
    "free-trace-introductions-heading",
    "free-trace-message-hello",
    "free-trace-message-offer",
    "free-trace-message-answer",
    "free-trace-flow-sent",
    "free-trace-flow-received",
    "free-trace-sealed",
    "free-trace-addresses-heading",
    "free-trace-address-row",
    "free-trace-candidate-host",
    "free-trace-candidate-srflx",
    "free-trace-candidate-prflx",
    "free-trace-candidate-hidden",
    "free-trace-their-candidate-host",
    "free-trace-their-candidate-srflx",
    "free-trace-their-candidate-prflx",
    "free-trace-offered-heading",
    "free-trace-offered-row",
    "free-trace-family-ipv4",
    "free-trace-family-ipv6",
    "free-trace-not-reported",
    "free-trace-stun-heading",
    "free-trace-stun-asked",
    "free-trace-stun-answered",
    "free-trace-not-reported-by-browser",
    "free-trace-not-connected-yet",
    "free-trace-path-heading",
    "free-trace-path",
    "free-trace-copy",
    "free-trace-copied",
    "free-trace-privacy-servers",
    "free-trace-privacy-derpmap",
    "footer-label",
    "footer-home",
    "footer-how",
    "footer-free",
    "footer-pricing",
    "footer-blog",
    "footer-source",
    "footer-licenses",
    "footer-ai-badge",
    "create-form-role-prompt",
    "create-form-role-ceiling",
    "create-form-role-floor",
    "create-form-code-hint-linked",
    "create-form-code-hint-spoken",
    "create-form-spoken-toggle",
    "create-form-link-privacy",
    "create-form-more-options",
    "landing-step1-rest",
    "landing-step2-rest",
    "landing-step3-rest",
    "landing-step4-rest",
    "landing-get-more",
    "accounting-email-title",
    "accounting-email-hint",
    "accounting-signup-code-hint",
    "accounting-check-email-new-here",
    "accounting-signup-code-not-applied",
    "accounting-confirm-title",
    "accounting-confirm-balance",
    "accounting-confirm-button",
    "accounting-soundings-left",
    "accounting-error-wrong-state",
    "accounting-error-settle-unavailable",
    "accounting-out-of-credits-title",
    "accounting-out-of-credits-body",
    "accounting-request-more-heading",
    "accounting-requested-credits-label",
    "accounting-error-requested-credits-required",
    "accounting-feedback-message-label",
    "accounting-feedback-sent",
    "accounting-feedback-open",
    "link-page-link-omits-code",
    "link-page-refresh-warning",
    "link-page-continue-button",
    "consent-no-vouch",
    "consent-intro",
    "consent-retention",
    "consent-expires-in",
    "confirm-step-hint-from-link",
    "confirm-step-hint-ask",
    "banner-confirmed",
    "lobby-both-connected",
    "lobby-waiting-for-peer",
    "status-confirm-waiting",
    "status-computing",
    "bound-not-integer",
    "bound-out-of-range",
    "bound-entry-privacy",
    "bound-entry-hint",
    "bound-entry-submit",
    "bound-entry-tie-fine-print",
    "result-deal-possible",
    "result-no-deal",
    "result-based-on-inputs",
    "result-sas-caption",
    "result-retention",
    "result-rerun-cta",
    "outcomes-partial-title",
    "outcomes-partial-hint",
    "outcomes-partial-initiator-title",
    "outcomes-partial-initiator-hint",
    "outcomes-withheld-initiator-title",
    "outcomes-withheld-initiator-hint",
    "outcomes-completed-title",
    "outcomes-completed-hint",
    "outcomes-partial-ended-hint",
    "outcomes-expired-title",
    "outcomes-expired-hint",
    "outcomes-abandoned-title",
    "outcomes-abandoned-hint",
    "outcomes-cancelled-hint",
    "outcomes-void-title",
    "outcomes-void-hint",
    "outcomes-deviation-title",
    "outcomes-deviation-hint",
    "outcomes-mismatch-hint",
    "outcomes-mismatch-budget-spent",
    "outcomes-locked-hint",
    "outcomes-fatal-hint",
    "outcomes-out-of-date-hint",
    "trace-show",
    "trace-hide",
    "trace-hint",
    "trace-narration-input",
    "trace-narration-output",
    "trace-phase-fpre",
    "trace-dir-ctl-send",
    "trace-dir-ctl-recv",
    "trace-layer0",
    "trace-layer1-tag",
    "trace-layer1",
    "trace-burst-prose",
    "trace-control-note",
    "trace-transport-relay",
    "trace-tally-seen-meta",
    "trace-tally-seen-tokens",
    "trace-tally-never-bound",
    "privacy-one-liner",
    "privacy-never-context",
    "privacy-passing-relay",
    "privacy-store-session",
    "privacy-store-outcome",
    "privacy-store-browser-appearance",
    "privacy-sign-in-only-creator",
    "privacy-sign-in-ledger",
    "privacy-sign-in-tokens",
    "privacy-sign-in-feedback",
    "privacy-honesty-title",
    "privacy-honesty-logs",
    "privacy-honesty-cheating",
    "security-intro",
    "security-threat-counterparty",
    "security-threat-relay-honest",
    "security-threat-relay-malicious",
    "security-threat-network",
    "security-words-title",
    "security-words-explainer",
    "security-honest-limitation",
    "security-fairness-title",
    "security-fairness-explainer",
    "security-claims-title",
    "security-claims-no-interception",
    "security-claims-no-simultaneous",
    "security-claims-detectable-not-guaranteed",
    "shell-app-title",
    "locale-switch-locked",
    "consent-error-title",
    "consent-not-ready-title",
    "respondent-app-incomplete-title",
    "outcomes-partial-ended-title",
    "outcomes-cancelled-title",
    "outcomes-mismatch-title",
    "outcomes-locked-title",
    "outcomes-fatal-title",
    "outcomes-out-of-date-title",
    "payment-failed-explanation",
    "accounting-error-verify",
    "accounting-error-signup-code",
    "privacy-store-browser-language",
    "consent-repeat-caution",
    "bound-entry-retry-note",
    "result-next-yes",
    "result-next-no",
    "privacy-store-browser-setup",
    "free-ended-comparing-hint-creator",
    "free-privacy-repeat",
    // The free security page, drafted 2026-11-29.
    "free-security-title",
    "free-security-intro",
    "free-security-threat-introducers",
    "free-security-threat-network",
    "free-security-words-title",
    "free-security-honest-limitation",
    "free-security-fairness-explainer",
    "free-security-claims-no-interception",
    "free-security-claims-fingerprint",
    // The "How it works" page, every entry (2026-11-29).
    "how-page-title",
    "how-page-lede",
    "how-page-view-label",
    "how-page-view-overview",
    "how-page-view-detailed",
    "how-page-version-label",
    "how-page-version-hosted",
    "how-page-version-free",
    "how-page-legend-label",
    "how-page-legend-clear",
    "how-page-legend-note",
    "how-page-legend-opaque",
    "how-page-legend-sealed",
    "how-page-legend-bit",
    "how-page-legend-masked",
    "how-page-reduced-motion",
    "how-page-examples",
    "how-page-press-play",
    "how-page-restart",
    "how-page-restart-hint",
    "how-page-back",
    "how-page-back-hint",
    "how-page-play",
    "how-page-pause",
    "how-page-replay",
    "how-page-play-hint",
    "how-page-next",
    "how-page-next-hint",
    "how-page-speed",
    "how-page-step-of",
    "how-page-app-loaded",
    "how-page-answer-yes",
    "how-page-part-connecting",
    "how-page-part-comparing",
    "how-overview-hosted-label",
    "how-overview-free-label",
    "how-overview-hosted-intro",
    "how-overview-free-intro",
    "how-overview-part-connecting",
    "how-overview-part-comparing",
    "how-overview-box-you",
    "how-overview-box-them",
    "how-overview-box-server",
    "how-overview-box-server-sub",
    "how-overview-box-services",
    "how-overview-box-services-sub",
    "how-overview-wire-link",
    "how-overview-wire-direct",
    "how-overview-make-title",
    "how-overview-make-text-hosted",
    "how-overview-make-text-free",
    "how-overview-pkt-get-app",
    "how-overview-pkt-app",
    "how-overview-pkt-make-link",
    "how-overview-pkt-link",
    "how-overview-pkt-checking-in",
    "how-overview-link-ready",
    "how-overview-send-title",
    "how-overview-send-text",
    "how-overview-opened",
    "how-overview-meet-title",
    "how-overview-meet-text",
    "how-overview-introduced-title",
    "how-overview-introduced-text",
    "how-overview-introduced-address",
    "how-overview-pkt-hello",
    "how-overview-pkt-here",
    "how-overview-passing",
    "how-overview-connected",
    "how-overview-connected-directly",
    "how-overview-words-title",
    "how-overview-words-text",
    "how-overview-same-words",
    "how-overview-ready-title",
    "how-overview-ready-text",
    "how-overview-aside-title",
    "how-overview-aside-text",
    "how-overview-numbers-title",
    "how-overview-numbers-text",
    "how-overview-stays",
    "how-overview-pieces-title",
    "how-overview-pieces-text-hosted",
    "how-overview-pieces-text-free",
    "how-overview-their-pieces",
    "how-overview-work-title",
    "how-overview-work-text",
    "how-overview-work-unscrambled",
    "how-overview-working",
    "how-overview-answer-title",
    "how-overview-answer-text",
    "how-overview-answer-server",
    "how-overview-saw-neither",
    "how-detailed-hosted-label",
    "how-detailed-free-label",
    "how-detailed-hosted-intro",
    "how-detailed-free-intro",
    "how-detailed-box-initiator",
    "how-detailed-box-respondent",
    "how-detailed-box-joiner",
    "how-detailed-box-site",
    "how-detailed-box-soundings",
    "how-detailed-box-soundings-sub",
    "how-detailed-box-accounts",
    "how-detailed-box-accounts-sub",
    "how-detailed-box-map",
    "how-detailed-box-map-sub",
    "how-detailed-box-derp",
    "how-detailed-box-stun",
    "how-detailed-box-stun-sub",
    "how-detailed-box-page-host",
    "how-detailed-box-page-host-sub",
    "how-detailed-wire-https",
    "how-detailed-wire-websocket",
    "how-detailed-wire-own-channel",
    "how-detailed-wire-direct",
    "how-detailed-role-ceiling",
    "how-detailed-no-link",
    "how-detailed-check-words",
    "how-detailed-pkt-page",
    "how-detailed-make-title",
    "how-detailed-make-text-download",
    "how-detailed-make-text-create",
    "how-detailed-pkt-get-root",
    "how-detailed-pkt-create",
    "how-detailed-relay-draft",
    "how-detailed-pkt-link",
    "how-detailed-link",
    "how-detailed-pay-title",
    "how-detailed-pay-text-one-site",
    "how-detailed-pay-text-settle",
    "how-detailed-pay-text-respondent",
    "how-detailed-pkt-spend",
    "how-detailed-ledger",
    "how-detailed-pkt-settle",
    "how-detailed-relay-paid",
    "how-detailed-send-title",
    "how-detailed-send-text-fragment",
    "how-detailed-send-text-open",
    "how-detailed-pkt-invite",
    "how-detailed-opened",
    "how-detailed-pkt-get-join",
    "how-detailed-fragment",
    "how-detailed-role-floor",
    "how-detailed-join-title",
    "how-detailed-join-text",
    "how-detailed-pkt-join-creator",
    "how-detailed-initiator-here",
    "how-detailed-waiting",
    "how-detailed-pkt-join-secret",
    "how-detailed-respondent-here",
    "how-detailed-both-here",
    "how-detailed-words-title",
    "how-detailed-words-text-handshake",
    "how-detailed-words-text-guess",
    "how-detailed-checking",
    "how-detailed-pkt-spake",
    "how-detailed-pkt-key-check",
    "how-detailed-sees-opaque",
    "how-detailed-confirmed",
    "how-detailed-seal-title",
    "how-detailed-seal-text-check",
    "how-detailed-seal-text-relay",
    "how-detailed-pkt-circuit-check",
    "how-detailed-sees-ciphertext",
    "how-detailed-sealed",
    "how-detailed-aside-hosted-title",
    "how-detailed-aside-hosted-text",
    "how-detailed-aside-hosted-relay",
    "how-detailed-form-title",
    "how-detailed-form-text-download",
    "how-detailed-form-text-options",
    "how-detailed-pkt-get-page",
    "how-detailed-saw-address",
    "how-detailed-introducer-tailscale",
    "how-detailed-stun",
    "how-detailed-pick-title",
    "how-detailed-pick-text-open",
    "how-detailed-pick-text-login",
    "how-detailed-pkt-map-request",
    "how-detailed-pkt-map",
    "how-detailed-pkt-open",
    "how-detailed-kept",
    "how-detailed-closed",
    "how-detailed-pkt-login",
    "how-detailed-free-link",
    "how-detailed-free-send-text-link",
    "how-detailed-free-send-text-open",
    "how-detailed-opened-link",
    "how-detailed-saw-both",
    "how-detailed-free-fragment",
    "how-detailed-introducer",
    "how-detailed-nothing-shared",
    "how-detailed-hello-title",
    "how-detailed-hello-text-press",
    "how-detailed-hello-text-sealed",
    "how-detailed-pressed",
    "how-detailed-saying-hello",
    "how-detailed-pkt-hello",
    "how-detailed-sees-sizes",
    "how-detailed-theyre-here",
    "how-detailed-offer-title",
    "how-detailed-offer-text-build",
    "how-detailed-offer-text-stun",
    "how-detailed-pkt-my-address",
    "how-detailed-pkt-address",
    "how-detailed-gathered",
    "how-detailed-pkt-offer",
    "how-detailed-got-offer",
    "how-detailed-pkt-answer",
    "how-detailed-direct-title",
    "how-detailed-direct-text-open",
    "how-detailed-direct-text-trade",
    "how-detailed-connected-directly",
    "how-detailed-has-joiner-address",
    "how-detailed-has-initiator-address",
    "how-detailed-free-seal-title",
    "how-detailed-free-seal-text-same",
    "how-detailed-free-seal-text-lockout",
    "how-detailed-aside-free-title",
    "how-detailed-aside-free-text",
    "how-detailed-aside-free-alone",
    "how-detailed-relay-running",
    "how-detailed-meter-relay",
    "how-detailed-meter-direct",
    "how-detailed-numbers-title",
    "how-detailed-numbers-text",
    "how-detailed-your-ceiling",
    "how-detailed-your-floor",
    "how-detailed-random-title",
    "how-detailed-random-text",
    "how-detailed-random-text-garble-hosted",
    "how-detailed-random-text-garble-free",
    "how-detailed-pkt-tables",
    "how-detailed-masks-ready",
    "how-detailed-mask-title",
    "how-detailed-mask-text-hosted",
    "how-detailed-mask-text-free",
    "how-detailed-mask-simplified",
    "how-detailed-pkt-masked",
    "how-detailed-their-bits",
    "how-detailed-evaluate-title",
    "how-detailed-evaluate-text-chain",
    "how-detailed-evaluate-text-local",
    "how-detailed-carry-chain",
    "how-detailed-garbled",
    "how-detailed-initiator-evaluates",
    "how-detailed-open-title",
    "how-detailed-open-text-hosted",
    "how-detailed-open-text-partial",
    "how-detailed-open-text-free",
    "how-detailed-open-text-release",
    "how-detailed-pkt-releasing",
    "how-detailed-release-on-record",
    "how-detailed-pkt-shares",
    "how-detailed-pkt-mask",
    "how-detailed-fingerprint-title",
    "how-detailed-fingerprint-text",
    "how-detailed-fingerprint-text-ack",
    "how-detailed-fingerprint-text-relay",
    "how-detailed-fingerprint-text-direct",
    "how-detailed-fingerprint",
    "how-detailed-pkt-ack",
    "how-detailed-relay-completed",
    "how-detailed-never-saw",
    "outcomes-ended-after-release-title",
    "outcomes-ended-after-release-hint",
];

/// The ids on the fan-out batch (the emit bin's `pending` mode).
pub fn pending_fanout() -> &'static [&'static str] {
    PENDING_FANOUT
}

fn kebab(camel: &str) -> String {
    let mut out = String::new();
    for c in camel.chars() {
        if c.is_ascii_uppercase() {
            out.push('-');
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

fn camel_from_kebab(kebab: &str) -> String {
    let mut out = String::new();
    let mut upper = false;
    for c in kebab.chars() {
        if c == '-' {
            upper = true;
        } else if upper {
            out.push(c.to_ascii_uppercase());
            upper = false;
        } else {
            out.push(c);
        }
    }
    out
}

fn snake(camel_or_kebab: &str) -> String {
    kebab(&camel_or_kebab.replace('-', "_")).replace('-', "_")
}

fn screaming(camel: &str) -> String {
    snake(camel).to_ascii_uppercase()
}

/// A Rust string literal for exactly `s` (`escape_debug` keeps printable
/// non-ASCII — the catalog's dashes and typographic quotes — verbatim).
fn lit(s: &str) -> String {
    format!("{s:?}")
}

/// The minimal Fluent string-literal unescape the catalog needs.
fn unescape(raw: &str) -> String {
    assert!(
        !raw.contains("\\u") && !raw.contains("\\U"),
        "unicode escapes are outside the dialect: {raw}"
    );
    raw.replace("\\\"", "\"").replace("\\\\", "\\")
}

/// A text-only term's value, inlined at emit time.
struct InlineTerm {
    name: String,
    value: String,
}

/// One generated item, still attached to its section.
enum Item {
    Const { entry: String, value: String },
    Fn { code: String },
}

fn read_catalog(name: &str) -> String {
    let manifest = env!("CARGO_MANIFEST_DIR");
    std::fs::read_to_string(format!("{manifest}/i18n/{name}"))
        .unwrap_or_else(|e| panic!("i18n/{name} is readable: {e}"))
}

thread_local! {
    /// The locale the dispatching surface speaks: English until set. One
    /// cell per thread — the browser has one thread, so the app's boot-time
    /// set is global there; native test threads each get their own, so a
    /// test rendering in one locale cannot leak into another.
    static CURRENT: Cell<Locale> = const { Cell::new(Locale::En) };
}

/// The locale the dispatching functions currently speak.
pub fn current() -> Locale {
    CURRENT.with(Cell::get)
}

/// Make `locale` the one the dispatching functions speak on this thread.
pub fn set_current(locale: Locale) {
    CURRENT.with(|cell| cell.set(locale));
}

/// Speak `locale` for the length of `f`, then whatever was current again —
/// for the one place that speaks a locale other than the page's: the
/// language control naming each entry, and its caveat, in its own language.
pub fn with_current<T>(locale: Locale, f: impl FnOnce() -> T) -> T {
    let before = current();
    set_current(locale);
    let out = f();
    set_current(before);
    out
}

/// A CLDR plural category — the keys a select may use beside exact numbers.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PluralCategory {
    Zero,
    One,
    Two,
    Few,
    Many,
    Other,
}

impl PluralCategory {
    /// The Fluent variant key for the category.
    pub fn fluent_name(self) -> &'static str {
        match self {
            PluralCategory::Zero => "zero",
            PluralCategory::One => "one",
            PluralCategory::Two => "two",
            PluralCategory::Few => "few",
            PluralCategory::Many => "many",
            PluralCategory::Other => "other",
        }
    }

    fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "zero" => PluralCategory::Zero,
            "one" => PluralCategory::One,
            "two" => PluralCategory::Two,
            "few" => PluralCategory::Few,
            "many" => PluralCategory::Many,
            "other" => PluralCategory::Other,
            _ => return None,
        })
    }
}

/// A locale's plural rule over whole numbers (the only kind this product
/// counts), hand-written from CLDR 44 `plurals.xml` for the closed set of
/// locales carried — no rules table ships in the wasm. Each rule
/// is pinned to CLDR's own integer samples in `tests/plural.rs`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PluralRule {
    /// one: n = 1.
    English,
    /// one: n = 1; many: e = 0 and i ≠ 0 and i % 1000000 = 0 (CLDR ≥ 38).
    Spanish,
    /// one: i = 1; two: i = 2 (CLDR ≥ 42, which dropped `many`).
    Hebrew,
    /// one: i = 0,1; many: e = 0 and i ≠ 0 and i % 1000000 = 0 (CLDR ≥ 38).
    Portuguese,
    /// The same shape as Portuguese: one: i = 0,1; many: exact millions.
    French,
    /// one: i = 1 and v = 0 — English's shape.
    German,
    /// No category but `other`: a Chinese select is exact arms alone.
    Chinese,
    /// Whole numbers (v = 0): one: i % 10 = 1 and i % 100 ≠ 11; few: i % 10
    /// = 2..4 and i % 100 ∉ 12..14; many: the rest. `other` is fractions
    /// only, which this product never counts.
    Russian,
    /// zero: n = 0; one: n = 1; two: n = 2; few: n % 100 = 3..10; many:
    /// n % 100 = 11..99; other: the rest.
    Arabic,
}

impl PluralRule {
    /// The category for a whole number (CLDR's `n` is the absolute value;
    /// callers pass magnitudes).
    pub fn category(self, n: u64) -> PluralCategory {
        match self {
            PluralRule::English | PluralRule::German => match n {
                1 => PluralCategory::One,
                _ => PluralCategory::Other,
            },
            PluralRule::Spanish => match n {
                1 => PluralCategory::One,
                n if n != 0 && n % 1_000_000 == 0 => PluralCategory::Many,
                _ => PluralCategory::Other,
            },
            PluralRule::Hebrew => match n {
                1 => PluralCategory::One,
                2 => PluralCategory::Two,
                _ => PluralCategory::Other,
            },
            PluralRule::Portuguese | PluralRule::French => match n {
                0 | 1 => PluralCategory::One,
                n if n % 1_000_000 == 0 => PluralCategory::Many,
                _ => PluralCategory::Other,
            },
            PluralRule::Chinese => PluralCategory::Other,
            PluralRule::Russian => match (n % 10, n % 100) {
                (1, tens) if tens != 11 => PluralCategory::One,
                (2..=4, tens) if !(12..=14).contains(&tens) => PluralCategory::Few,
                _ => PluralCategory::Many,
            },
            PluralRule::Arabic => match (n, n % 100) {
                (0, _) => PluralCategory::Zero,
                (1, _) => PluralCategory::One,
                (2, _) => PluralCategory::Two,
                (_, 3..=10) => PluralCategory::Few,
                (_, 11..=99) => PluralCategory::Many,
                _ => PluralCategory::Other,
            },
        }
    }

    /// The whole numbers the coverage rule walks: every small count, the
    /// round numbers where rules turn, and the exact millions Spanish
    /// singles out.
    fn samples() -> impl Iterator<Item = u64> {
        (0..=200).chain([
            1000,
            1001,
            10_000,
            100_000,
            999_999,
            1_000_000,
            1_000_001,
            2_000_000,
            1_000_000_000,
        ])
    }
}

/// The coverage rule a select must satisfy under its locale's plural rule:
/// every sampled number whose category is not `other` must be
/// met by an exact arm for that number or a category arm for that category,
/// and no category arm may name a category the rule never produces (dead
/// copy a translator would maintain for nothing). `*[other]` is the default
/// and is not passed. The emitter refuses a catalog that fails this, naming
/// the entry — a missing `[two]` never falls through silently.
pub fn select_coverage(
    rule: PluralRule,
    exact: &[u64],
    categories: &[PluralCategory],
) -> Result<(), String> {
    let produced: Vec<PluralCategory> =
        PluralRule::samples()
            .map(|n| rule.category(n))
            .fold(Vec::new(), |mut seen, c| {
                if !seen.contains(&c) {
                    seen.push(c);
                }
                seen
            });
    for category in categories {
        if *category == PluralCategory::Other {
            return Err("[other] is the default arm — write it as *[other]".to_string());
        }
        if !produced.contains(category) {
            return Err(format!(
                "[{}] is a category {rule:?} never produces",
                category.fluent_name()
            ));
        }
    }
    for n in PluralRule::samples() {
        let category = rule.category(n);
        if category == PluralCategory::Other || exact.contains(&n) || categories.contains(&category)
        {
            continue;
        }
        return Err(format!(
            "{rule:?} makes {n} [{name}], which no arm covers — add [{name}] beside *[other]",
            name = category.fluent_name()
        ));
    }
    Ok(())
}

/// What the crate knows about a locale beyond its catalog — the closed set
/// of facts that are neither copy nor logic.
/// One row per `i18n/<tag>.ftl`; [`Locale`] mirrors the rows, and the
/// compiler holds the two together: a variant without a row leaves every
/// dispatch match non-exhaustive, a row without a variant names a missing
/// item. English is first and is the reference every other catalog must
/// match entry for entry.
pub struct LocaleSpec {
    pub tag: &'static str,
    variant: &'static str,
    /// The cargo feature that compiles this locale in, if it is not always.
    feature: Option<&'static str>,
    /// The locale's name in its own language — the language control's label
    /// for it, and the one user-visible string deliberately outside the
    /// catalogs: "Español" is "Español" whatever the page speaks.
    pub native_name: &'static str,
    /// `<html dir>`: "ltr" or "rtl".
    pub dir: &'static str,
    /// The digit-grouping separator ("1,000,000").
    pub group_separator: &'static str,
    pub plural_rule: PluralRule,
    /// Shown in the language control and negotiable: a catalog is carried,
    /// compiled, and tested from its first draft, and offered once its
    /// draft is complete. Dev builds (`preview-locales`) offer every carried catalog,
    /// so a gated draft can be walked.
    pub offered: bool,
    /// Signed off by a reviewer who reads the language.
    /// Until then an offered catalog is marked in the control and the page
    /// carries a notice — the caveat sits with the reader. English is the
    /// reference and needs no reviewer.
    pub reviewed: bool,
    /// Translated from English by hand, so its messages carry
    /// `# source-hash:` comments the staleness test checks; the derived
    /// pseudo-locale does not.
    translated: bool,
}

/// English: the reference catalog.
const EN: LocaleSpec = LocaleSpec {
    tag: "en",
    variant: "En",
    feature: None,
    native_name: "English",
    dir: "ltr",
    group_separator: ",",
    plural_rule: PluralRule::English,
    offered: true,
    reviewed: true,
    translated: false,
};

/// Spanish: offered unreviewed, marked as such, until its reviewer signs
/// off. CLDR's `es` groups digits with "." — es-419 uses "," — a
/// reviewer question, recorded.
// Every translated catalog below is carried, compiled and tested but not
// offered: the served build speaks English only while the English copy is
// being reworked (decided 2026-11-29). Flip `offered` back per locale once
// its catalog has caught up (`emit -- pending` lists what it lacks).
const ES: LocaleSpec = LocaleSpec {
    tag: "es",
    variant: "Es",
    feature: None,
    native_name: "Español",
    dir: "ltr",
    group_separator: ".",
    plural_rule: PluralRule::Spanish,
    offered: false,
    reviewed: false,
    translated: true,
};

/// Hebrew: the first right-to-left locale — `dir` drives the mirroring — and the first
/// catalog whose selects use category arms (`[one]`, `[two]`). Offered
/// unreviewed, marked as such, until its reviewer signs off.
const HE: LocaleSpec = LocaleSpec {
    tag: "he",
    variant: "He",
    feature: None,
    native_name: "עברית",
    dir: "rtl",
    group_separator: ",",
    plural_rule: PluralRule::Hebrew,
    offered: false,
    reviewed: false,
    translated: true,
};

/// Brazilian Portuguese: offered unreviewed, marked as such, until its
/// reviewer signs off. Brazilian digit grouping.
const PT: LocaleSpec = LocaleSpec {
    tag: "pt",
    variant: "Pt",
    feature: None,
    native_name: "Português",
    dir: "ltr",
    group_separator: ".",
    plural_rule: PluralRule::Portuguese,
    offered: false,
    reviewed: false,
    translated: true,
};

/// French: offered unreviewed, marked as such, until its reviewer signs
/// off. Digits group with the
/// narrow no-break space, as CLDR `fr` does.
const FR: LocaleSpec = LocaleSpec {
    tag: "fr",
    variant: "Fr",
    feature: None,
    native_name: "Français",
    dir: "ltr",
    group_separator: "\u{202F}",
    plural_rule: PluralRule::French,
    offered: false,
    reviewed: false,
    translated: true,
};

/// Simplified Chinese: offered unreviewed, marked as such, until its
/// reviewer signs off. The catalog is Simplified under the primary subtag `zh`, so
/// negotiation sends a zh-TW visitor to Simplified — a known gap.
const ZH: LocaleSpec = LocaleSpec {
    tag: "zh",
    variant: "Zh",
    feature: None,
    native_name: "中文",
    dir: "ltr",
    group_separator: ",",
    plural_rule: PluralRule::Chinese,
    offered: false,
    reviewed: false,
    translated: true,
};

/// Russian: offered unreviewed, marked as such, until its reviewer signs
/// off. Digits group with the narrow
/// no-break space, as CLDR `ru` does; the first one/few/many catalog.
const RU: LocaleSpec = LocaleSpec {
    tag: "ru",
    variant: "Ru",
    feature: None,
    native_name: "Русский",
    dir: "ltr",
    group_separator: "\u{202F}",
    plural_rule: PluralRule::Russian,
    offered: false,
    reviewed: false,
    translated: true,
};

/// German: offered unreviewed, marked as such, until its reviewer signs
/// off. Digits group with ".".
const DE: LocaleSpec = LocaleSpec {
    tag: "de",
    variant: "De",
    feature: None,
    native_name: "Deutsch",
    dir: "ltr",
    group_separator: ".",
    plural_rule: PluralRule::German,
    offered: false,
    reviewed: false,
    translated: true,
};

/// Arabic: the second right-to-left locale and the first with all six
/// plural categories. Offered unreviewed, marked as such, until its
/// reviewer signs off. Digits are ASCII and group with ","
/// — whether the catalog should use the Arabic-Indic digits and separators
/// (٬ and ٠–٩) is a reviewer question, recorded.
const AR: LocaleSpec = LocaleSpec {
    tag: "ar",
    variant: "Ar",
    feature: None,
    native_name: "العربية",
    dir: "rtl",
    group_separator: ",",
    plural_rule: PluralRule::Arabic,
    offered: false,
    reviewed: false,
    translated: true,
};

/// The pseudo-locale: compiled in for dev builds and
/// the round-trip test, cfg'd out of the nix dist, arms and all. Left
/// unreviewed on purpose: dev walks then see the caveat in accented form.
const XA: LocaleSpec = LocaleSpec {
    tag: "xa",
    variant: "Xa",
    feature: Some("preview-locales"),
    native_name: "Pseudo-locale (xa)",
    dir: "ltr",
    group_separator: ",",
    plural_rule: PluralRule::English,
    offered: true,
    reviewed: false,
    translated: false,
};

/// Every row, for the emitter — which must see the gated locales too, so
/// this slice is never read at runtime: [`Locale::spec`] matches straight
/// to the row constants, and a gated row's strings stay out of a build
/// that gates it.
const LOCALES: &[LocaleSpec] = &[EN, ES, HE, PT, FR, ZH, RU, DE, AR, XA];

/// The locales the bundle carries — one variant per `LOCALES` row.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Locale {
    En,
    Es,
    He,
    Pt,
    Fr,
    Zh,
    Ru,
    De,
    Ar,
    #[cfg(feature = "preview-locales")]
    Xa,
}

impl Locale {
    /// Every locale this build carries, English first.
    pub const ALL: &[Locale] = &[
        Locale::En,
        Locale::Es,
        Locale::He,
        Locale::Pt,
        Locale::Fr,
        Locale::Zh,
        Locale::Ru,
        Locale::De,
        Locale::Ar,
        #[cfg(feature = "preview-locales")]
        Locale::Xa,
    ];

    /// The locales the language control offers and negotiation may pick.
    pub fn offered() -> impl Iterator<Item = Locale> {
        Locale::ALL
            .iter()
            .copied()
            .filter(|locale| locale.is_offered())
    }

    fn spec(self) -> &'static LocaleSpec {
        match self {
            Locale::En => &EN,
            Locale::Es => &ES,
            Locale::He => &HE,
            Locale::Pt => &PT,
            Locale::Fr => &FR,
            Locale::Zh => &ZH,
            Locale::Ru => &RU,
            Locale::De => &DE,
            Locale::Ar => &AR,
            #[cfg(feature = "preview-locales")]
            Locale::Xa => &XA,
        }
    }

    /// The BCP 47 primary subtag, which is also the catalog's file stem.
    pub fn tag(self) -> &'static str {
        self.spec().tag
    }

    pub fn native_name(self) -> &'static str {
        self.spec().native_name
    }

    pub fn dir(self) -> &'static str {
        self.spec().dir
    }

    pub fn group_separator(self) -> &'static str {
        self.spec().group_separator
    }

    pub fn plural_rule(self) -> PluralRule {
        self.spec().plural_rule
    }

    pub fn is_offered(self) -> bool {
        cfg!(feature = "preview-locales") || self.spec().offered
    }

    /// Whether a reviewer who reads the language has signed off. Not a
    /// preview matter: a dev build shows the caveat exactly as served.
    pub fn is_reviewed(self) -> bool {
        self.spec().reviewed
    }
}

/// FNV-1a over a message serialized without its comment: the identity of
/// what a translator translated. Comments (citations, the hash line itself)
/// do not move it; the id, value, and attributes do.
fn message_hash(message: &ast::Message<String>) -> String {
    let mut bare = message.clone();
    bare.comment = None;
    let text = fluent_syntax::serializer::serialize(&ast::Resource {
        body: vec![ast::Entry::Message(bare)],
    });
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

fn messages(source: &str, provenance: &str) -> Vec<ast::Message<String>> {
    let resource = match parse(source.to_string()) {
        Ok(r) => r,
        Err((_, errors)) => panic!("{provenance} does not parse: {errors:?}"),
    };
    resource
        .body
        .into_iter()
        .filter_map(|entry| match entry {
            ast::Entry::Message(message) => Some(message),
            _ => None,
        })
        .collect()
}

/// The source hash of one message in a catalog — what a translated
/// catalog's `# source-hash:` line for that id must say.
pub fn source_hash(catalog: &str, id: &str) -> String {
    let messages = messages(catalog, "the catalog");
    let message = messages
        .iter()
        .find(|message| message.id.name == id)
        .unwrap_or_else(|| panic!("no message {id} in the catalog"));
    message_hash(message)
}

/// The staleness check, pure: every English message must appear
/// in the translated catalog with a `# source-hash:` comment line naming
/// the English message's current hash. Returns one line per problem, each
/// carrying the hash to write once the entry is re-translated or
/// re-approved; empty means current.
pub fn stale_in(english: &str, tag: &str, translated: &str) -> Vec<String> {
    stale_in_pending(english, tag, translated, &[])
}

/// [`stale_in`] with the fan-out batch allowed for: an entry on `pending`
/// may be missing from the catalog (it speaks English for it until the
/// sweep), but one the catalog does carry is checked like any other.
pub fn stale_in_pending(
    english: &str,
    tag: &str,
    translated: &str,
    pending: &[&str],
) -> Vec<String> {
    let translated = messages(translated, &format!("i18n/{tag}.ftl"));
    let mut problems = Vec::new();
    for message in messages(english, "i18n/en.ftl") {
        let id = message.id.name.as_str();
        let expected = message_hash(&message);
        let Some(theirs) = translated.iter().find(|m| m.id.name == id) else {
            if pending.contains(&id) {
                continue;
            }
            problems.push(format!(
                "{tag}: {id} — missing from the catalog (English is {expected})"
            ));
            continue;
        };
        let recorded = theirs.comment.as_ref().and_then(|comment| {
            comment.content.iter().find_map(|line| {
                line.trim()
                    .strip_prefix("source-hash:")
                    .map(|h| h.trim().to_string())
            })
        });
        match recorded {
            None => problems.push(format!(
                "{tag}: {id} — no source-hash (English is {expected})"
            )),
            Some(recorded) if recorded != expected => problems.push(format!(
                "{tag}: {id} — stale: translated from {recorded}, English is now {expected}"
            )),
            Some(_) => {}
        }
    }
    problems
}

/// Every English message id with its source hash, catalog order — what a
/// translated catalog's `# source-hash:` lines must say (the emit bin's
/// `hashes` mode).
pub fn english_hashes() -> Vec<(String, String)> {
    messages(&read_catalog("en.ftl"), "i18n/en.ftl")
        .iter()
        .map(|message| (message.id.name.clone(), message_hash(message)))
        .collect()
}

/// One message's value as the reviewer reads it: the pattern serialized,
/// multi-line selects kept as written.
fn value_text(message: &ast::Message<String>) -> String {
    let mut bare = message.clone();
    bare.comment = None;
    let text = fluent_syntax::serializer::serialize(&ast::Resource {
        body: vec![ast::Entry::Message(bare)],
    });
    let (_, value) = text.split_once(" =").unwrap_or(("", &text));
    value.trim().to_string()
}

/// One line of a catalog flattened for a machine translator (the emit
/// bin's `plain` mode): a message's text, or one line per arm of a
/// whole-message select, keyed by the arm. Placeables stay as Fluent
/// writes them (`{ $credits }`): a translator passes them through or
/// mangles them visibly, and either is information.
pub struct PlainLine {
    pub id: String,
    /// The select arm's key, or `-` for a plain message.
    pub key: String,
    pub text: String,
}

/// Every message of `catalog`, flattened — the input to a machine
/// translator for the round trip: `id`,
/// `key`, and the text, in catalog order.
pub fn plain_lines(catalog: &str, provenance: &str) -> Vec<PlainLine> {
    messages(catalog, provenance)
        .iter()
        .flat_map(|message| {
            let id = message.id.name.clone();
            let Some(pattern) = &message.value else {
                return Vec::new();
            };
            match &pattern.elements[..] {
                [
                    ast::PatternElement::Placeable {
                        expression: ast::Expression::Select { variants, .. },
                    },
                ] => variants
                    .iter()
                    .map(|variant| PlainLine {
                        id: id.clone(),
                        key: match &variant.key {
                            ast::VariantKey::Identifier { name } => name.clone(),
                            ast::VariantKey::NumberLiteral { value } => value.clone(),
                        },
                        text: pattern_text(&variant.value),
                    })
                    .collect(),
                _ => vec![PlainLine {
                    id,
                    key: "-".to_string(),
                    text: pattern_text(pattern),
                }],
            }
        })
        .collect()
}

/// A pattern as Fluent writes it, on one line — text and placeables alike.
fn pattern_text(pattern: &ast::Pattern<String>) -> String {
    let probe = ast::Message {
        id: ast::Identifier {
            name: "probe".to_string(),
        },
        value: Some(pattern.clone()),
        attributes: Vec::new(),
        comment: None,
    };
    value_text(&probe)
        .split('\n')
        .map(str::trim)
        .collect::<Vec<_>>()
        .join(" ")
}

/// The English `how-*` entries, id and pattern, in catalog order: the copy
/// of the "How it works" page (web/how/), which has no wasm. A pattern keeps
/// its placeables as Fluent writes them (`{ $id }`); the page fills them by
/// name. The page does no more than that, so a `how-*` entry with a select
/// or a term reference is refused here rather than shipped half-rendered.
pub fn how_entries() -> Vec<(String, String)> {
    messages(&read_catalog("en.ftl"), "i18n/en.ftl")
        .iter()
        .filter(|message| message.id.name.starts_with("how-"))
        .map(|message| {
            let id = message.id.name.clone();
            let pattern = message
                .value
                .as_ref()
                .unwrap_or_else(|| panic!("{id} has no value"));
            for element in &pattern.elements {
                if let ast::PatternElement::Placeable { expression } = element {
                    let plain_variable = matches!(
                        expression,
                        ast::Expression::Inline(ast::InlineExpression::VariableReference { .. })
                    );
                    assert!(
                        plain_variable,
                        "{id}: the how page fills only plain {{ $variables }}, not selects or terms"
                    );
                }
            }
            (id, pattern_text(pattern))
        })
        .collect()
}

/// A JavaScript string literal for `s`.
fn js_string(s: &str) -> String {
    let mut out = String::from('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// web/how/copy.en.js: [`how_entries`] as an ES module the page imports.
pub fn how_module() -> String {
    let mut out = String::from(
        "// Generated by the copy crate's emit bin from i18n/en.ftl's how-* entries.\n\
         // Do not edit: change the catalog and rerun the emit bin (web-rs/copy).\n\
         export default {\n",
    );
    for (id, pattern) in how_entries() {
        out.push_str(&format!("  {}: {},\n", js_string(&id), js_string(&pattern)));
    }
    out.push_str("};\n");
    out
}

/// [`plain_lines`] over `i18n/<tag>.ftl` as tab-separated text, one line
/// each: `id`, `key`, text.
pub fn plain(tag: &str) -> String {
    plain_lines(
        &read_catalog(&format!("{tag}.ftl")),
        &format!("i18n/{tag}.ftl"),
    )
    .iter()
    .map(|line| format!("{}\t{}\t{}\n", line.id, line.key, line.text))
    .collect()
}

/// A reviewer's sheet for one translated catalog (the emit bin's `review`
/// mode): the translator's notes (the catalog's `###` header), then every
/// English entry beside its translation, section by section, each with its
/// staleness — the surface a reviewer who reads the language signs off on
/// With `roundtrip` — [`plain`]'s lines as a machine
/// translated them back to English (`id`, `key`, text per line, optionally
/// led by one `#` provenance line) — each entry also carries that English:
/// the crude independent check, a reading aid for someone
/// who reads only English, never a verdict. Markdown.
pub fn review_sheet(tag: &str, roundtrip: Option<&str>) -> String {
    review_sheet_from(
        &read_catalog("en.ftl"),
        tag,
        &read_catalog(&format!("{tag}.ftl")),
        roundtrip,
    )
}

/// [`review_sheet`] over catalogs given as text.
pub fn review_sheet_from(
    english: &str,
    tag: &str,
    translated: &str,
    roundtrip: Option<&str>,
) -> String {
    let stale = stale_in(english, tag, translated);
    let theirs = match parse(translated.to_string()) {
        Ok(r) => r,
        Err((_, errors)) => panic!("i18n/{tag}.ftl does not parse: {errors:?}"),
    };
    let mut out = format!(
        "# Review sheet: `{tag}` against English\n\n\
         Generated by `cargo run -p sounding-web-copy --bin emit -- review {tag}`; \
         do not edit — edit `i18n/{tag}.ftl` and regenerate. Every entry, English \
         beside the translation. Entries marked **stale** or **missing** were \
         translated from an older English or not at all (`tests/translations.rs`).\n\n"
    );
    // The round trip: a provenance line, then (id, key) → the machine's English.
    let mut back: Vec<(&str, &str, &str)> = Vec::new();
    if let Some(roundtrip) = roundtrip {
        for line in roundtrip.lines() {
            if let Some(provenance) = line.strip_prefix('#') {
                out.push_str(&format!(
                    "Machine round trip: {} — each `{tag}→en (machine)` line is that \
                     translator's English for the draft above it, an independent crude \
                     check (`backtranslate-catalog`), never a verdict.\n\n",
                    provenance.trim()
                ));
                continue;
            }
            let mut fields = line.splitn(3, '\t');
            if let (Some(id), Some(key), Some(text)) = (fields.next(), fields.next(), fields.next())
            {
                back.push((id, key, text));
            }
        }
    }
    let plain = roundtrip.map(|_| plain_lines(translated, &format!("i18n/{tag}.ftl")));
    let notes: Vec<&str> = theirs
        .body
        .iter()
        .filter_map(|entry| match entry {
            ast::Entry::ResourceComment(comment) => Some(comment.content.iter()),
            _ => None,
        })
        .flatten()
        .map(String::as_str)
        .collect();
    if !notes.is_empty() {
        out.push_str("## Translator's notes (the catalog's header)\n\n");
        out.push_str(&notes.join("\n"));
        out.push_str("\n\n");
    }
    let translations: Vec<&ast::Message<String>> = theirs
        .body
        .iter()
        .filter_map(|entry| match entry {
            ast::Entry::Message(message) => Some(message),
            _ => None,
        })
        .collect();
    let en = match parse(english.to_string()) {
        Ok(r) => r,
        Err((_, errors)) => panic!("i18n/en.ftl does not parse: {errors:?}"),
    };
    for entry in &en.body {
        match entry {
            ast::Entry::GroupComment(comment) => {
                let name = comment.content.first().map(|s| s.trim()).unwrap_or("");
                out.push_str(&format!("## {name}\n\n"));
            }
            ast::Entry::Message(message) => {
                let id = message.id.name.as_str();
                let problem = stale
                    .iter()
                    .find(|line| line.contains(&format!(": {id} — ")));
                let status = match problem {
                    Some(line) if line.contains("missing from") => " — **missing**",
                    Some(_) => " — **stale**",
                    None => "",
                };
                out.push_str(&format!("### `{id}`{status}\n\n"));
                out.push_str(&format!(
                    "- en: {}\n",
                    value_text(message).replace('\n', "\n  ")
                ));
                if let Some(translation) = translations.iter().find(|m| m.id.name == id) {
                    out.push_str(&format!(
                        "- {tag}: {}\n",
                        value_text(translation).replace('\n', "\n  ")
                    ));
                }
                for line in plain.iter().flatten().filter(|line| line.id == id) {
                    let english = back
                        .iter()
                        .find(|(back_id, key, _)| *back_id == id && *key == line.key)
                        .map_or("(missing)", |(_, _, text)| text);
                    let arm = if line.key == "-" {
                        String::new()
                    } else {
                        format!(" [{}]", line.key)
                    };
                    out.push_str(&format!("- {tag}→en (machine){arm}: {english}\n"));
                }
                out.push('\n');
            }
            _ => {}
        }
    }
    out
}

/// [`stale_in`] over every translated catalog in `i18n/`, the fan-out
/// batch allowed for.
pub fn stale_translations() -> Vec<String> {
    let english = read_catalog("en.ftl");
    LOCALES
        .iter()
        .filter(|spec| spec.translated)
        .flat_map(|spec| {
            stale_in_pending(
                &english,
                spec.tag,
                &read_catalog(&format!("{}.ftl", spec.tag)),
                PENDING_FANOUT,
            )
        })
        .collect()
}

/// A translated catalog with the fan-out batch's gaps filled from English:
/// `en.ftl`'s skeleton — its sections in its order — carrying the
/// translation's message or term wherever it has one and English's where
/// it lacks an entry on `pending`. A gap that is not pending, or an entry
/// English does not have, is refused naming the id: the batch is the only
/// sanctioned way for the catalogs to disagree on what exists.
pub fn with_english_fallback(
    english: &str,
    tag: &str,
    translated: &str,
    pending: &[&str],
) -> String {
    let provenance = format!("i18n/{tag}.ftl");
    let en = match parse(english.to_string()) {
        Ok(r) => r,
        Err((_, errors)) => panic!("i18n/en.ftl does not parse: {errors:?}"),
    };
    let theirs = match parse(translated.to_string()) {
        Ok(r) => r,
        Err((_, errors)) => panic!("{provenance} does not parse: {errors:?}"),
    };
    for entry in &theirs.body {
        if let ast::Entry::Message(message) = entry {
            let id = &message.id.name;
            assert!(
                en.body
                    .iter()
                    .any(|entry| matches!(entry, ast::Entry::Message(en) if &en.id.name == id)),
                "{provenance} defines {id}, which en.ftl does not"
            );
        }
    }
    let body = en
        .body
        .iter()
        .map(|entry| match entry {
            ast::Entry::Message(en_message) => {
                let id = &en_message.id.name;
                theirs
                    .body
                    .iter()
                    .find(|entry| {
                        matches!(entry, ast::Entry::Message(theirs) if &theirs.id.name == id)
                    })
                    .cloned()
                    .unwrap_or_else(|| {
                        assert!(
                            pending.contains(&id.as_str()),
                            "{provenance} lacks {id}, which is not pending the fan-out"
                        );
                        let mut fallback = en_message.clone();
                        fallback.comment = None;
                        ast::Entry::Message(fallback)
                    })
            }
            ast::Entry::Term(en_term) => {
                let id = &en_term.id.name;
                theirs
                    .body
                    .iter()
                    .find(
                        |entry| matches!(entry, ast::Entry::Term(theirs) if &theirs.id.name == id),
                    )
                    .cloned()
                    .unwrap_or_else(|| panic!("{provenance} lacks the term -{id}"))
            }
            other => other.clone(),
        })
        .collect();
    fluent_syntax::serializer::serialize(&ast::Resource { body })
}

/// One generated entry, as the dispatching surface needs to know it.
#[derive(PartialEq, Debug)]
struct Entry {
    id: String,
    section: String,
    entry: String,
    signature: Option<&'static [(&'static str, Ty)]>,
}

/// Generate `src/generated.rs`: one module per locale in `LOCALES` — each
/// the shape the pins and vetoes target (consts, typed functions, the role
/// terms, a `STRINGS` registry) — then the dispatching surface the app
/// calls, forwarding every entry to [`current`]'s module.
pub fn generate() -> String {
    let mut out = String::from(
        "// @generated by `sounding-web-copy`'s emitter from `i18n/*.ftl`.\n\
         // Do not edit: run\n\
         // `cargo run --locked --manifest-path web-rs/Cargo.toml -p sounding-web-copy --bin emit`.\n\n\
         use sounding_protocol_core::Role;\n\n\
         use crate::{Locale, current};\n\n",
    );
    let english = read_catalog("en.ftl");
    let mut reference: Option<Vec<Entry>> = None;
    for spec in LOCALES {
        let provenance = format!("i18n/{}.ftl", spec.tag);
        let mut catalog = read_catalog(&format!("{}.ftl", spec.tag));
        // A translated catalog speaks English for the fan-out batch until
        // the sweep; the derived pseudo-locale is complete by construction.
        if spec.translated {
            catalog = with_english_fallback(&english, spec.tag, &catalog, PENDING_FANOUT);
        }
        let (module, entries) = locale_module(spec, &catalog, &provenance);
        for (id, _) in SIGNATURES {
            assert!(
                entries.iter().any(|entry| entry.id == *id),
                "SIGNATURES names {id}, which {provenance} does not define"
            );
        }
        match &reference {
            None => reference = Some(entries),
            Some(en) => assert_eq!(
                en, &entries,
                "{provenance} does not define en.ftl's entries"
            ),
        }
        if let Some(feature) = spec.feature {
            out.push_str(&format!("#[cfg(feature = \"{feature}\")]\n"));
        }
        out.push_str(&module);
        out.push('\n');
    }
    let stray: Vec<String> = catalogs_on_disk()
        .into_iter()
        .filter(|on_disk| !LOCALES.iter().any(|spec| spec.tag == on_disk))
        .collect();
    assert!(
        stray.is_empty(),
        "i18n/ has catalogs LOCALES does not list: {stray:?}"
    );
    out.push_str(&dispatch(&reference.expect("LOCALES names English")));
    rustfmt(&out)
}

/// The catalog file stems under `i18n/`, sorted.
fn catalogs_on_disk() -> Vec<String> {
    let dir = format!("{}/i18n", env!("CARGO_MANIFEST_DIR"));
    let mut tags: Vec<String> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("i18n/ is readable: {e}"))
        .map(|entry| {
            entry
                .expect("a directory entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter_map(|name| name.strip_suffix(".ftl").map(str::to_string))
        .collect();
    tags.sort();
    tags
}

/// The dispatching surface: for every entry, a function with the
/// per-locale item's signature, matching [`current`] over the locales'
/// modules. A gated locale's arm carries its cfg, so the production build
/// never sees it.
fn dispatch(entries: &[Entry]) -> String {
    fn arms(item: &dyn Fn(&str) -> String) -> String {
        let mut arms = String::new();
        for spec in LOCALES {
            if let Some(feature) = spec.feature {
                arms.push_str(&format!("            #[cfg(feature = \"{feature}\")]\n"));
            }
            arms.push_str(&format!(
                "            Locale::{} => {},\n",
                spec.variant,
                item(spec.tag)
            ));
        }
        arms
    }
    let mut out = String::from(
        "/// `-role-label` in the current locale.\n\
         pub fn role_label(role: Role) -> &'static str {\n    match current() {\n",
    );
    out.push_str(&arms(&|tag| format!("{tag}::role_label(role)")));
    out.push_str("    }\n}\n");
    let mut open: Option<&str> = None;
    for entry in entries {
        if open != Some(entry.section.as_str()) {
            if open.is_some() {
                out.push_str("}\n");
            }
            out.push_str(&format!(
                "pub mod {} {{\n    #[allow(unused_imports)]\n    use super::*;\n",
                snake(&entry.section)
            ));
            open = Some(&entry.section);
        }
        let section = snake(&entry.section);
        let name = snake(&entry.entry);
        match entry.signature {
            None => {
                let konst = screaming(&entry.entry);
                out.push_str(&format!(
                    "    pub fn {name}() -> &'static str {{\n        match current() {{\n"
                ));
                out.push_str(&arms(&|tag| format!("{tag}::{section}::{konst}")));
            }
            Some(sig) => {
                let params = sig
                    .iter()
                    .map(|(param, ty)| format!("{param}: {}", ty.rust()))
                    .collect::<Vec<_>>()
                    .join(", ");
                let args = sig
                    .iter()
                    .map(|(param, _)| *param)
                    .collect::<Vec<_>>()
                    .join(", ");
                out.push_str(&format!(
                    "    pub fn {name}({params}) -> String {{\n        match current() {{\n"
                ));
                out.push_str(&arms(&|tag| format!("{tag}::{section}::{name}({args})")));
            }
        }
        out.push_str("        }\n    }\n");
    }
    if open.is_some() {
        out.push_str("}\n");
    }
    out
}

/// The pseudo-locale catalog, mechanically derived from `en.ftl` (the
/// round-trip proof): every text element accent-mapped, citations
/// stripped — `i18n/xa.ftl` is a committed projection of this, never edited
/// by hand.
pub fn xa_catalog() -> String {
    derive_pseudo(&read_catalog("en.ftl"))
}

/// One locale's module — `pub mod <tag> { … }` in the shape the pins and
/// vetoes target — plus its entry list for the dispatching surface. Panics,
/// with the offending entry named, on anything outside the dialect.
/// Locale-generic by construction: everything user-visible in the output
/// comes from the catalog, which is what the pseudo-locale round-trip
/// proves.
fn locale_module(spec: &LocaleSpec, source: &str, provenance: &str) -> (String, Vec<Entry>) {
    let resource = match parse(source) {
        Ok(r) => r,
        Err((_, errors)) => panic!("{provenance} does not parse: {errors:?}"),
    };

    let mut inline_terms: Vec<InlineTerm> = Vec::new();
    let mut term_fns: Vec<String> = Vec::new();
    let mut sections: Vec<(String, Vec<Item>)> = Vec::new();
    let mut entries: Vec<Entry> = Vec::new();

    for entry in &resource.body {
        match entry {
            ast::Entry::ResourceComment(_) | ast::Entry::Comment(_) => {}
            ast::Entry::GroupComment(c) => {
                let first = c.content.first().expect("a group comment has a line");
                let name = first.trim();
                assert!(
                    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric()),
                    "a group comment's first line is the section name, got: {name:?}"
                );
                sections.push((name.to_string(), Vec::new()));
            }
            ast::Entry::Term(term) => {
                emit_term(term, &mut inline_terms, &mut term_fns);
            }
            ast::Entry::Message(message) => {
                let (section, items) = sections
                    .last_mut()
                    .expect("messages appear inside a `## section` group");
                let id = message.id.name;
                let prefix = format!("{}-", kebab(section));
                let entry_kebab = id
                    .strip_prefix(prefix.as_str())
                    .unwrap_or_else(|| panic!("{id} is not under section {section}"));
                let entry = camel_from_kebab(entry_kebab);
                let pattern = message
                    .value
                    .as_ref()
                    .unwrap_or_else(|| panic!("{id} has no value"));
                assert!(
                    message.attributes.is_empty(),
                    "{id}: attributes are outside the dialect"
                );
                let signature = signature(id);
                entries.push(Entry {
                    id: id.to_string(),
                    section: section.clone(),
                    entry: entry.clone(),
                    signature,
                });
                match signature {
                    Some(sig) => {
                        let code =
                            emit_fn(id, &entry, sig, pattern, &inline_terms, spec.plural_rule);
                        items.push(Item::Fn { code });
                    }
                    None => items.push(Item::Const {
                        entry,
                        value: const_value(id, pattern, &inline_terms),
                    }),
                }
            }
            ast::Entry::Junk { content } => {
                panic!("junk in {provenance} (not valid Fluent): {content}")
            }
        }
    }

    let mut out = format!(
        "pub mod {} {{\n    use sounding_protocol_core::Role;\n\n",
        spec.tag
    );
    for f in &term_fns {
        out.push_str(f);
        out.push('\n');
    }
    let mut registry: Vec<(String, String, String)> = Vec::new();
    for (section, items) in &sections {
        out.push_str(&format!("pub mod {} {{\n", snake(section)));
        if items.iter().any(|i| matches!(i, Item::Fn { .. })) {
            out.push_str("    #[allow(unused_imports)]\n    use super::*;\n");
        }
        for item in items {
            match item {
                Item::Const { entry, value } => {
                    out.push_str(&format!(
                        "    pub const {}: &str = {};\n",
                        screaming(entry),
                        lit(value)
                    ));
                    registry.push((section.clone(), entry.clone(), value.clone()));
                }
                Item::Fn { code } => out.push_str(code),
            }
        }
        out.push_str("}\n");
    }
    out.push_str(
        "\n/// Every plain entry as (section, entry, value), catalog order — the\n\
         /// catalog-walk vetoes' and the round-trip's iteration surface.\n\
         pub static STRINGS: &[(&str, &str, &str)] = &[\n",
    );
    for (section, entry, value) in &registry {
        out.push_str(&format!(
            "    ({}, {}, {}),\n",
            lit(section),
            lit(entry),
            lit(value)
        ));
    }
    out.push_str("];\n}\n");
    (out, entries)
}

/// The two role terms become `&'static str` functions; text-only terms are
/// recorded for inlining.
fn emit_term(
    term: &ast::Term<&str>,
    inline_terms: &mut Vec<InlineTerm>,
    term_fns: &mut Vec<String>,
) {
    let name = term.id.name;
    let elements = &term.value.elements;
    if let [ast::PatternElement::TextElement { value }] = elements[..] {
        inline_terms.push(InlineTerm {
            name: name.to_string(),
            value: value.to_string(),
        });
        return;
    }
    // A Role select: { $role -> [ceiling] … *[floor] … }, both arms literal.
    let [
        ast::PatternElement::Placeable {
            expression: ast::Expression::Select { selector, variants },
        },
    ] = &elements[..]
    else {
        panic!("term -{name}: only text-only terms and role selects are in the dialect");
    };
    let ast::InlineExpression::VariableReference { id } = selector else {
        panic!("term -{name}: selector must be a variable");
    };
    assert_eq!(
        id.name, "role",
        "term -{name}: the selector variable is $role"
    );
    let mut arms = String::new();
    for role in ["ceiling", "floor"] {
        let variant = variants
            .iter()
            .find(|v| matches!(&v.key, ast::VariantKey::Identifier { name } if *name == role))
            .unwrap_or_else(|| panic!("term -{name}: missing [{role}] variant"));
        let [ast::PatternElement::TextElement { value }] = variant.value.elements[..] else {
            panic!("term -{name}: [{role}] must be literal text");
        };
        let arm = if role == "ceiling" {
            "Role::Ceiling"
        } else {
            "Role::Floor"
        };
        arms.push_str(&format!("        {arm} => {},\n", lit(value)));
    }
    assert_eq!(
        variants.len(),
        2,
        "term -{name}: exactly the two role variants"
    );
    let vis = if name == "role-label" { "pub " } else { "" };
    term_fns.push(format!(
        "/// `-{name}`'s projection: both arms of the role select.\n\
         #[allow(dead_code)]\n\
         {vis}fn {fn_name}(role: Role) -> &'static str {{\n    match role {{\n{arms}    }}\n}}\n",
        fn_name = snake(name),
    ));
}

/// A plain entry's value: text, string-literal placeables, and references to
/// text-only terms, concatenated at emit time.
fn const_value(id: &str, pattern: &ast::Pattern<&str>, inline_terms: &[InlineTerm]) -> String {
    let mut value = String::new();
    for element in &pattern.elements {
        match element {
            ast::PatternElement::TextElement { value: text } => value.push_str(text),
            ast::PatternElement::Placeable {
                expression: ast::Expression::Inline(inline),
            } => match inline {
                ast::InlineExpression::StringLiteral { value: raw } => {
                    value.push_str(&unescape(raw));
                }
                ast::InlineExpression::TermReference {
                    id: term,
                    arguments,
                    ..
                } => {
                    assert!(arguments.is_none(), "{id}: term arguments in a plain entry");
                    let inlined = inline_terms
                        .iter()
                        .find(|t| t.name == term.name)
                        .unwrap_or_else(|| panic!("{id}: unknown term -{}", term.name));
                    value.push_str(&inlined.value);
                }
                other => panic!("{id}: {other:?} in a plain entry (no signature in SIGNATURES)"),
            },
            ast::PatternElement::Placeable { expression } => {
                panic!("{id}: {expression:?} in a plain entry (no signature in SIGNATURES)")
            }
        }
    }
    value
}

/// An interpolated entry: either a whole-message select (exact arms, CLDR
/// category arms under the locale's plural rule, `*[other]`) or a single
/// `format!` over the pattern.
fn emit_fn(
    id: &str,
    entry: &str,
    sig: &[(&str, Ty)],
    pattern: &ast::Pattern<&str>,
    inline_terms: &[InlineTerm],
    rule: PluralRule,
) -> String {
    let params = sig
        .iter()
        .map(|(name, ty)| format!("{name}: {}", ty.rust()))
        .collect::<Vec<_>>()
        .join(", ");
    let body = if let [
        ast::PatternElement::Placeable {
            expression: ast::Expression::Select { selector, variants },
        },
    ] = &pattern.elements[..]
    {
        let ast::InlineExpression::VariableReference { id: var } = selector else {
            panic!("{id}: select selector must be a variable");
        };
        let (_, ty) = sig
            .iter()
            .find(|(name, _)| *name == var.name)
            .unwrap_or_else(|| panic!("{id}: selector ${} is not in the signature", var.name));
        assert!(
            matches!(ty, Ty::I64 | Ty::U64),
            "{id}: whole-message selects are numeric"
        );
        let mut exact: Vec<(u64, String)> = Vec::new();
        let mut categories: Vec<(PluralCategory, String)> = Vec::new();
        let mut default_arm = None;
        for variant in variants {
            let expr = pattern_expr(id, sig, &variant.value, inline_terms);
            match &variant.key {
                ast::VariantKey::NumberLiteral { value } => {
                    assert!(
                        !variant.default,
                        "{id}: a numeric arm cannot be the default"
                    );
                    let n: u64 = value
                        .parse()
                        .unwrap_or_else(|_| panic!("{id}: [{value}] is not a whole number"));
                    exact.push((n, expr));
                }
                ast::VariantKey::Identifier { name } if *name == "other" => {
                    assert!(variant.default, "{id}: [other] must be the * default");
                    default_arm = Some(expr);
                }
                ast::VariantKey::Identifier { name } => {
                    assert!(!variant.default, "{id}: the default arm is *[other]");
                    let category = PluralCategory::parse(name)
                        .unwrap_or_else(|| panic!("{id}: [{name}] is not a CLDR plural category"));
                    categories.push((category, expr));
                }
            }
        }
        let default_arm = default_arm.unwrap_or_else(|| panic!("{id}: a select needs *[other]"));
        let exact_keys: Vec<u64> = exact.iter().map(|(n, _)| *n).collect();
        let category_keys: Vec<PluralCategory> = categories.iter().map(|(c, _)| *c).collect();
        if let Err(problem) = select_coverage(rule, &exact_keys, &category_keys) {
            panic!("{id}: {problem}");
        }
        if categories.is_empty() {
            let mut arms = String::new();
            for (n, expr) in &exact {
                arms.push_str(&format!("        {n} => {expr},\n"));
            }
            format!(
                "    match {} {{\n{arms}        _ => {default_arm},\n    }}\n",
                var.name
            )
        } else {
            // The selector's magnitude, as CLDR's `n` is.
            let magnitude = match ty {
                Ty::I64 => format!("{}.unsigned_abs()", var.name),
                _ => var.name.to_string(),
            };
            let mut arms = String::new();
            for (n, expr) in &exact {
                arms.push_str(&format!("        ({n}, _) => {expr},\n"));
            }
            for (category, expr) in &categories {
                arms.push_str(&format!(
                    "        (_, crate::PluralCategory::{category:?}) => {expr},\n"
                ));
            }
            format!(
                "    match ({}, crate::PluralRule::{rule:?}.category({magnitude})) {{\n{arms}        _ => {default_arm},\n    }}\n",
                var.name
            )
        }
    } else {
        format!("    {}\n", pattern_expr(id, sig, pattern, inline_terms))
    };
    format!(
        "    pub fn {}({params}) -> String {{\n    {body}    }}\n",
        snake(entry)
    )
}

/// A pattern as one Rust expression (`format!` or a literal `.to_string()`).
fn pattern_expr(
    id: &str,
    sig: &[(&str, Ty)],
    pattern: &ast::Pattern<&str>,
    _inline_terms: &[InlineTerm],
) -> String {
    let mut template = String::new();
    let mut args: Vec<String> = Vec::new();
    for element in &pattern.elements {
        match element {
            ast::PatternElement::TextElement { value } => {
                template.push_str(&value.replace('{', "{{").replace('}', "}}"));
            }
            ast::PatternElement::Placeable {
                expression: ast::Expression::Inline(inline),
            } => match inline {
                ast::InlineExpression::VariableReference { id: var } => {
                    assert!(
                        sig.iter().any(|(name, _)| *name == var.name),
                        "{id}: ${} is not in the signature",
                        var.name
                    );
                    template.push_str("{}");
                    args.push(var.name.to_string());
                }
                ast::InlineExpression::StringLiteral { value: raw } => {
                    template.push_str(&unescape(raw).replace('{', "{{").replace('}', "}}"));
                }
                ast::InlineExpression::TermReference {
                    id: term,
                    arguments,
                    ..
                } => {
                    let arguments = arguments
                        .as_ref()
                        .unwrap_or_else(|| panic!("{id}: -{} needs ($role)", term.name));
                    let [positional] = &arguments.positional[..] else {
                        panic!("{id}: -{} takes exactly one positional $arg", term.name);
                    };
                    assert!(arguments.named.is_empty(), "{id}: named term args");
                    let ast::InlineExpression::VariableReference { id: var } = positional else {
                        panic!("{id}: -{}'s argument must be a variable", term.name);
                    };
                    assert!(
                        sig.iter()
                            .any(|(name, ty)| *name == var.name && *ty == Ty::Role),
                        "{id}: ${} is not a Role in the signature",
                        var.name
                    );
                    template.push_str("{}");
                    args.push(format!("{}({})", snake(term.name), var.name));
                }
                other => panic!("{id}: {other:?} is outside the dialect"),
            },
            ast::PatternElement::Placeable { expression } => {
                panic!("{id}: nested {expression:?} is outside the dialect")
            }
        }
    }
    if args.is_empty() {
        format!(
            "{}.to_string()",
            lit(&template.replace("{{", "{").replace("}}", "}"))
        )
    } else {
        format!("format!({}, {})", lit(&template), args.join(", "))
    }
}

/// The pseudo-locale's letter map: vowels gain diacritics, deterministically.
/// Text-only — placeables, ids, section names, digits and punctuation pass
/// through — so for any entry, `xa(args) == accent(en(args))` when the
/// arguments themselves carry no letters. That equality is the round-trip
/// test's lever: it holds only if no user-visible text is hardcoded in the
/// emitter or the generated code paths.
pub fn accent(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'a' => 'å',
            'e' => 'é',
            'i' => 'ï',
            'o' => 'ø',
            'u' => 'ü',
            'A' => 'Å',
            'E' => 'É',
            'I' => 'Ï',
            'O' => 'Ø',
            'U' => 'Ü',
            other => other,
        })
        .collect()
}

/// Derive the pseudo-locale source from a catalog: accent-map every text
/// element (recursing into select variants), strip the citations (they
/// belong to the English surface), keep the `## section` groups the
/// emitter's dialect requires.
fn derive_pseudo(source: &str) -> String {
    let mut resource = match parse(source.to_string()) {
        Ok(r) => r,
        Err((_, errors)) => panic!("the catalog does not parse: {errors:?}"),
    };
    resource.body.retain(|entry| {
        !matches!(
            entry,
            ast::Entry::Comment(_) | ast::Entry::ResourceComment(_)
        )
    });
    for entry in &mut resource.body {
        match entry {
            ast::Entry::Message(message) => {
                message.comment = None;
                if let Some(pattern) = &mut message.value {
                    accent_pattern(pattern);
                }
            }
            ast::Entry::Term(term) => {
                term.comment = None;
                accent_pattern(&mut term.value);
            }
            _ => {}
        }
    }
    format!(
        "### The pseudo-locale (the round-trip proof): mechanically\n\
         ### derived from en.ftl by the emitter's accent map. Do not edit —\n\
         ### regenerate with the emit bin.\n\n{}",
        fluent_syntax::serializer::serialize(&resource)
    )
}

fn accent_pattern(pattern: &mut ast::Pattern<String>) {
    for element in &mut pattern.elements {
        match element {
            ast::PatternElement::TextElement { value } => *value = accent(value),
            ast::PatternElement::Placeable {
                expression: ast::Expression::Select { variants, .. },
            } => {
                for variant in variants {
                    accent_pattern(&mut variant.value);
                }
            }
            // A string-literal placeable carries copy too (the dialect's
            // leading-whitespace escape hatch); accents introduce no
            // characters that need Fluent escaping, so mapping the raw
            // slice is sound.
            ast::PatternElement::Placeable {
                expression: ast::Expression::Inline(ast::InlineExpression::StringLiteral { value }),
            } => *value = accent(value),
            ast::PatternElement::Placeable { .. } => {}
        }
    }
}

/// `api/client-gen`'s rustfmt helper, duplicated across the
/// workspace boundary for the same reason it exists there: the committed
/// module must be exactly what `cargo fmt` leaves alone.
pub fn rustfmt(source: &str) -> String {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let mut child = Command::new("rustfmt")
        .arg("--edition")
        .arg("2024")
        .arg("--emit")
        .arg("stdout")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("rustfmt is on PATH (it is in the dev shell)");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(source.as_bytes())
        .expect("feeding rustfmt");
    let output = child.wait_with_output().expect("rustfmt runs");
    assert!(
        output.status.success(),
        "rustfmt rejected the generated module:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("rustfmt emits UTF-8")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Hebrew-ruled fixture spec: the emitter's category path, exercised
    /// before any real catalog uses it.
    const HEBREW: LocaleSpec = LocaleSpec {
        tag: "he",
        variant: "He",
        feature: None,
        native_name: "עברית",
        dir: "rtl",
        group_separator: ",",
        plural_rule: PluralRule::Hebrew,
        offered: false,
        reviewed: false,
        translated: true,
    };

    #[test]
    fn category_arms_match_on_the_locales_rule_after_exact_arms() {
        let source = "## accounting\n\naccounting-soundings-left =\n    { $credits ->\n        [one] אחד\n        [two] שניים\n        [5] חמש\n       *[other] { $credits }\n    }\n";
        let (module, entries) = locale_module(&HEBREW, source, "fixture");
        assert_eq!(entries.len(), 1);
        assert!(module.contains("pub mod he {"), "{module}");
        assert!(
            module.contains(
                "match (credits, crate::PluralRule::Hebrew.category(credits.unsigned_abs()))"
            ),
            "{module}"
        );
        assert!(
            module.contains("(5, _) => \"חמש\".to_string(),"),
            "{module}"
        );
        assert!(
            module.contains("(_, crate::PluralCategory::One) => \"אחד\".to_string(),"),
            "{module}"
        );
        assert!(
            module.contains("(_, crate::PluralCategory::Two) => \"שניים\".to_string(),"),
            "{module}"
        );
    }

    #[test]
    #[should_panic(
        expected = "accounting-soundings-left: Hebrew makes 2 [two], which no arm covers"
    )]
    fn a_missing_category_is_refused_naming_the_entry() {
        let source = "## accounting\n\naccounting-soundings-left =\n    { $credits ->\n        [one] אחד\n       *[other] { $credits }\n    }\n";
        locale_module(&HEBREW, source, "fixture");
    }

    #[test]
    #[should_panic(
        expected = "accounting-soundings-left: [few] is a category Hebrew never produces"
    )]
    fn a_dead_category_is_refused_naming_the_entry() {
        let source = "## accounting\n\naccounting-soundings-left =\n    { $credits ->\n        [one] אחד\n        [two] שניים\n        [few] כמה\n       *[other] { $credits }\n    }\n";
        locale_module(&HEBREW, source, "fixture");
    }
}
