//! The /about/privacy and /about/security pages as Leptos. The approved copy comes from
//! `sounding-web-copy`'s generated consts — the typed module the emitter
//! produces from `i18n/en.ftl`, where a removed or renamed catalog entry is a
//! compile error here rather than a drift.

use leptos::prelude::*;
use sounding_web_copy::{privacy, security};

#[component]
pub fn PrivacyPage() -> impl IntoView {
    view! {
        <h1>{privacy::title()}</h1>
        <p>{privacy::one_liner()}</p>

        <h2>{privacy::never_title()}</h2>
        <ul>
            <li>{privacy::never_bound()}</li>
            <li>{privacy::never_code()}</li>
            <li>{privacy::never_result()}</li>
            <li>{privacy::never_context()}</li>
        </ul>

        <h2>{privacy::passing_title()}</h2>
        <p>{privacy::passing_relay()}</p>
        <p>{privacy::passing_no_analytics()}</p>

        <h2>{privacy::store_title()}</h2>
        <ul>
            <li>{privacy::store_session()}</li>
            <li>{privacy::store_outcome()}</li>
            <li>{privacy::store_logs()}</li>
        </ul>
        <p>{privacy::store_browser_language()}" "{privacy::store_browser_appearance()}</p>
        <p>{privacy::store_browser_setup()}</p>

        <h2>{privacy::sign_in_title()}</h2>
        <ul>
            <li>{privacy::sign_in_only_creator()}</li>
            <li>{privacy::sign_in_email()}</li>
            <li>{privacy::sign_in_ledger()}</li>
            <li>{privacy::sign_in_tokens()}</li>
            <li>{privacy::sign_in_api_keys()}</li>
            <li>{privacy::sign_in_feedback()}</li>
            <li>{privacy::sign_in_retention()}</li>
        </ul>

        <h2>{privacy::deletion_title()}</h2>
        <p>{privacy::deletion_sweeper()}</p>

        <h2>{privacy::honesty_title()}</h2>
        <p>{privacy::honesty_logs()}</p>
        <p>{privacy::honesty_cheating()}</p>
    }
}

#[component]
pub fn SecurityPage() -> impl IntoView {
    view! {
        <h1>{security::title()}</h1>
        <p>{security::intro()}</p>

        <h2>{security::threat_title()}</h2>
        <ul>
            <li>{security::threat_counterparty()}</li>
            <li>{security::threat_relay_honest()}</li>
            <li>{security::threat_relay_malicious()}</li>
            <li>{security::threat_network()}</li>
            <li>{security::threat_address()}</li>
            <li>{security::threat_repeat()}</li>
        </ul>

        <h2>{security::words_title()}</h2>
        <p>{security::words_explainer()}</p>
        <p>{security::honest_limitation()}</p>

        <h2>{security::fairness_title()}</h2>
        <p>{security::fairness_explainer()}</p>

        <h2>{security::claims_title()}</h2>
        <p>{security::claims_no_interception()}</p>
        <p>{security::claims_no_simultaneous()}</p>
        <p>{security::claims_detectable_not_guaranteed()}</p>
    }
}
