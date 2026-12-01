//! One-shot house run: create, settle, print the URL, then play the house's
//! side — connect, confirm the check words, run the 2PC — and exit on the
//! outcome.
//!
//! stdout carries the invite URL and nothing else, so the operator can pipe
//! it; everything narrative goes to stderr. The URL is the one place the
//! house's code leaves this process, by design (`docs/privacy.md` §2.1:
//! a fragment reaches no server; distribution is out-of-product by rule).
//!
//! The exit code is the outcome ([`sounding_client::demo::exit_code`]): `0`
//! only when the Sounding `COMPLETED`.
//!
//! `--outcome-json` is for a parent process that needs the bit, which the
//! exit code deliberately does not carry (the pricing probe, `pricingd`):
//! a `COMPLETED` run then prints one more stdout line after the URL,
//! `{"deal_possible":true}` or `{"deal_possible":false}`. Any other ending
//! prints nothing more; the exit code says which. Without the flag, stdout
//! is the URL and nothing else, exactly as before.
//!
//! One rule for anything added to the narrative below: **no word of it may be
//! a `sounding_protocol::SAS_WORDS` noun.** Check words are generated from
//! that list and the operator's end-to-end house runs sweep this stream for
//! them, so a wordlist noun in fixed copy would turn that
//! sweep into a coin flip.

use clap::Parser;

use sounding_client::{Config, create_and_settle, demo::exit_code, install_crypto_provider, play};

// The client's own `Config`, plus the demo glue's one flag. Kept out of
// `Config` because it is about how this binary talks to its parent, not
// about being a client.
#[derive(Parser)]
struct Args {
    #[command(flatten)]
    config: Config,

    /// After the URL, print the outcome of a COMPLETED run as one JSON line.
    #[arg(long)]
    outcome_json: bool,
}

#[tokio::main]
async fn main() {
    // First, and before any client exists: rustls's provider is a
    // process-wide singleton, so the process says which one it is.
    install_crypto_provider();
    let Args {
        config,
        outcome_json,
    } = Args::parse();
    let sounding = match create_and_settle(&config).await {
        Ok(sounding) => sounding,
        Err(e) => {
            eprintln!("house: {e}");
            std::process::exit(exit_code(&Err(e)));
        }
    };

    eprintln!(
        "house: Sounding {} is READY; share this URL from a non-product channel \
         with trust-this-URL instructions:",
        sounding.sounding_id
    );
    println!("{}", sounding.invite_url);
    eprintln!(
        "house: waiting up to {}s for someone to open it. The check words are \
         already in the link, so their box is pre-filled; the house confirms \
         them like any other party.",
        config.expiry_seconds
    );

    let outcome = play(&config, &sounding).await;
    match &outcome {
        Ok(deal_possible) => eprintln!(
            "house: the Sounding COMPLETED — deal possible: {}",
            if *deal_possible { "yes" } else { "no" }
        ),
        Err(e) => eprintln!("house: {e}"),
    }
    if let (true, Ok(deal_possible)) = (outcome_json, &outcome) {
        println!("{{\"deal_possible\":{deal_possible}}}");
    }
    std::process::exit(exit_code(&outcome));
}
