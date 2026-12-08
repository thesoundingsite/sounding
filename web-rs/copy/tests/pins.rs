//! Pins for the copy catalog's sanctioned claims. These deliberately assert
//! LITERAL strings, never a generated item against itself — the literal is
//! the point: a catalog edit to a claim-bearing entry must trip a test and a
//! review, never drift silently. Each pin cites the doc line that sanctions
//! it.

use sounding_web_copy::en as copy;

#[test]
fn the_confirmed_banner_claims_exactly_the_channel_nothing_more() {
    // docs/product.md §2.6, docs/protocol.md §6.
    assert_eq!(
        copy::banner::CONFIRMED,
        "Check words confirmed: the other browser in this Sounding has the same words you do."
    );
}

#[test]
fn the_result_retention_line_completion_record_only_never_the_answer() {
    // docs/privacy.md §1.
    assert_eq!(
        copy::result::RETENTION,
        "Computed in your two browsers and never sent to us. We keep a note that this Sounding finished, not the answer, so it can't be shown again; the note is deleted after 30 days."
    );
}

#[test]
fn the_returning_party_completed_screen_completion_record_only() {
    // docs/privacy.md §1.
    assert_eq!(
        copy::outcomes::COMPLETED_HINT,
        "Computed in your two browsers and never sent to us. We keep a note that this Sounding finished, not the answer, so it can't be shown again; the note is deleted after 30 days."
    );
}

#[test]
fn the_result_sas_is_a_consistency_check_not_the_anti_mitm_defence() {
    // docs/product.md §2.7.
    assert_eq!(
        copy::result::SAS_CAPTION,
        "Result fingerprint: these words should match the ones on the other person's screen. If they don't, you didn't both see the same comparison, so don't rely on this answer."
    );
}

#[test]
fn the_bound_entry_privacy_affordance() {
    // docs/product.md §2.8.
    assert_eq!(
        copy::bound_entry::PRIVACY,
        "Your number leaves this device only in encrypted form, inside the comparison."
    );
}

#[test]
fn the_link_channel_limitation_is_not_softened() {
    // docs/protocol.md §6, docs/product.md §2.6.
    assert_eq!(
        copy::create_form::LINK_PRIVACY,
        "We never receive the check words in the link, but anyone who can read the message you send the link in can. For more privacy, once you've both opened the Sounding, add a word or two to the check words on both screens, said out loud rather than written down."
    );
}

#[test]
fn the_consent_screens_retention_sentence_matches_the_public_one_liner() {
    // docs/privacy.md §3.
    assert_eq!(
        copy::consent::RETENTION,
        "Our records of a Sounding are deleted 30 days after it ends."
    );
}

#[test]
fn waiting_states_name_the_party_being_waited_on() {
    // docs/product.md §2.6.
    assert_eq!(
        copy::status::CONFIRM_WAITING,
        "Waiting for the other person to confirm the check words…"
    );
    assert_eq!(
        copy::status::RECONNECTING,
        "Connection dropped — reconnecting to your Sounding…"
    );
}

#[test]
fn the_hard_lock_says_plainly_that_someone_may_be_guessing() {
    // docs/protocol.md §6.
    assert_eq!(
        copy::outcomes::LOCKED_HINT,
        "Too many check-word attempts didn't match. Someone may be guessing the words, so this browser tab won't start this Sounding again. To try again, start a new Sounding and agree on the check words out loud."
    );
}

#[test]
fn the_mismatch_budget_is_sounding_wide_and_no_per_attempt_copy_survives() {
    assert_eq!(
        copy::outcomes::MISMATCH_BUDGET_SPENT,
        "Too many check-word attempts on this Sounding didn't match, so this browser tab won't start it again. To try again, start a new Sounding and agree on the check words out loud."
    );
    // The `/attempt[^s]*$/i` veto: the copy must never trail off
    // speaking of a single attempt — after the last "attempt" there is an
    // "s" before the string ends.
    let lower = copy::outcomes::MISMATCH_BUDGET_SPENT.to_lowercase();
    let after_last =
        &lower[lower.rfind("attempt").expect("speaks of attempts") + "attempt".len()..];
    assert!(after_last.contains('s'), "the budget line went singular");
}

#[test]
fn the_privacy_page_opens_with_the_public_one_liner_verbatim() {
    // docs/privacy.md §3.
    assert_eq!(
        copy::privacy::ONE_LINER,
        "Your number leaves your device only inside an encrypted comparison that runs between your browser and theirs. Our server passes along encrypted messages it can't read, and the yes/no answer is yours: we never see it. Our records of a Sounding are deleted 30 days after it ends. What we keep for longer is on the account side: which account started each Sounding, and when."
    );
}

#[test]
fn the_privacy_pages_never_have_claims_match_the_claims_table() {
    // docs/privacy.md §1, §4.
    assert_eq!(
        copy::privacy::NEVER_BOUND,
        "Your number. It leaves your device only inside the encrypted computation — never in any form we can read."
    );
    assert_eq!(
        copy::privacy::NEVER_CODE,
        "The check words. They never reach us in any form — not even hashed."
    );
    assert_eq!(
        copy::privacy::NEVER_RESULT,
        "The answer. Computed inside each browser, never sent to us. Our records say a Sounding completed — never what it said."
    );
}

#[test]
fn the_privacy_page_names_who_delivers_the_sign_in_mail() {
    // Pinned wording: changing it needs copy review. It is what makes the
    // page true on a deployment with real mail, and such a deployment is the
    // only kind that may be left open.
    assert_eq!(
        copy::privacy::SIGN_IN_EMAIL,
        "Your email address, once you send it from the sign-in box. We use it to send you sign-in links and to keep your credits with your account, and we send nothing else to it. Sign-in emails go out through Resend, the company that delivers our mail, so Resend handles your address and the link in that email. We give them to no one else."
    );
}

#[test]
fn the_privacy_page_says_what_a_failed_send_logs() {
    // Approved as drafted 2026-11-24. accountingd logs a refused send
    // with the recipient's provider from a short list of large ones, `other`
    // otherwise, and never the address (`accountingd::mail::logged_domain`).
    assert_eq!(
        copy::privacy::STORE_LOGS,
        "Operational logs, kept 7 days: connections, changes in each Sounding's state (tagged with its id), whether check words were reported as matching, errors, and our account service's lines, which carry account ids and Sounding ids together. IP addresses are shortened before they are written. A sign-in email that fails to send is logged with the recipient's mail provider when it is a large one (gmail.com, say), never the address. The check words travel in the part of the link after the #, which browsers never send, so they can't appear here; the link's access key does reach our server, and is stored only as a hash. Our host's network edge sees your full IP address before it reaches us, and we don't control what it keeps."
    );
}

#[test]
fn the_check_email_screen_points_at_the_junk_folder() {
    // Approved 2026-11-24. True whatever the address, so it reveals
    // nothing about whether a mail went out (the request-link answer is
    // uniform on purpose).
    assert_eq!(
        copy::accounting::CHECK_EMAIL_JUNK,
        "Not there in a few minutes? Check your junk or spam folder."
    );
}

#[test]
fn a_rate_limited_refusal_reads_the_same_everywhere() {
    // The per-IP limits' one line, for a 429 from relayd or accountingd.
    // About the network, never the person or the address; wording approved
    // 2026-11-25.
    let line = "Too many attempts from your network. Try again in a few minutes.";
    assert_eq!(copy::create_form::ERROR_RATE_LIMITED, line);
    assert_eq!(copy::accounting::ERROR_RATE_LIMITED, line);
    assert_eq!(copy::consent::ERROR_RATE_LIMITED, line);
}

#[test]
fn the_privacy_page_tells_the_truth_about_backups() {
    // docs/privacy.md §2.4–2.5: the sweeper is real, backups cover account
    // records only and expire in 14 days, and the host's own disk copy is
    // named.
    assert_eq!(
        copy::privacy::DELETION_SWEEPER,
        "Deletion is a scheduled hard delete, not a hidden flag. Account records are the one thing no timer deletes: we keep them while your account exists, because they record the credits we owe you. We back up account records, encrypted, and delete each backup after 14 days, so a deleted account or an expired sign-in record is gone from every backup within 14 days. Session records are not backed up. Separately, our host copies the server's disk for durability, and we don't control how long it keeps that copy."
    );
}

#[test]
fn the_trace_tally_claims_match_the_claims_table() {
    // docs/privacy.md §1, §4.
    assert_eq!(
        copy::trace::TALLY_NEVER_BOUND,
        "your number, in any readable form"
    );
    assert_eq!(
        copy::trace::TALLY_NEVER_CODE,
        "the check words, or the key they made"
    );
    assert_eq!(
        copy::trace::TALLY_NEVER_RESULT,
        "the answer — computed inside each browser"
    );
    assert_eq!(
        copy::trace::TALLY_SEEN_TOKENS,
        "the access keys, stored only as hashes"
    );
}

#[test]
fn the_stub_checkouts_no_real_payment_line_is_unmistakable() {
    // The stub must never be mistakable for a real charge.
    assert_eq!(
        copy::checkout::STUB_NOTICE,
        "No real payment will be taken. This is a stub checkout for testing the flow — pick the outcome you want to simulate."
    );
}

#[test]
fn the_stub_price_is_pinned() {
    // The displayed price is display copy; nothing server-side reads it.
    assert_eq!(copy::checkout::PRICE, "$19 per Sounding");
}

#[test]
fn the_payment_failed_screens_void_copy_is_pinned_verbatim() {
    // The honest VOID copy.
    assert_eq!(
        copy::payment_failed::EXPLANATION,
        "The payment didn't go through. This Sounding was never live — nothing to refund, nothing was shared."
    );
}

#[test]
fn the_security_pages_honest_limitation_is_pinned_verbatim_the_embargo_line() {
    // docs/protocol.md §6.
    assert_eq!(
        copy::security::HONEST_LIMITATION,
        "In the default setup the check words travel in your invite link, in the part after the #, which browsers never send to any server. That keeps them from us. It doesn't keep them from anyone who can read the message the link travelled in: a mail provider, a workspace admin, someone it was forwarded to. Only words said out loud, on a call or in person, close that gap, which is why you can leave them out of the link."
    );
}

#[test]
fn the_out_of_credits_screens_claims_match_the_approved_copy() {
    // The out-of-credits screen's settled wording.
    assert_eq!(
        copy::accounting::OUT_OF_CREDITS_TITLE,
        "You're out of credits"
    );
    // "doesn't charge money yet" and the one-person claim, pinned
    // literally.
    assert_eq!(
        copy::accounting::OUT_OF_CREDITS_BODY,
        "Sounding doesn't charge money yet. Instead, tell us how it's working for you and how many more credits you'd like; the person who runs Sounding reads every request and adds credits by hand. A signup code adds credits too."
    );
    assert!(copy::accounting::OUT_OF_CREDITS_BODY.contains("doesn't charge money yet"));
    assert!(
        copy::accounting::OUT_OF_CREDITS_BODY
            .contains("the person who runs Sounding reads every request")
    );
}

#[test]
fn the_out_of_credits_screens_two_options_match_the_approved_copy() {
    assert_eq!(copy::accounting::REDEEM_HEADING, "Have a signup code?");
    assert_eq!(copy::accounting::REDEEM_BUTTON, "Redeem");
    assert_eq!(
        copy::accounting::REQUEST_MORE_HEADING,
        "Request more credits"
    );
    assert_eq!(
        copy::accounting::REQUESTED_CREDITS_LABEL,
        "How many more credits do you want?"
    );
    assert_eq!(
        copy::accounting::FEEDBACK_MESSAGE_LABEL,
        "How is Sounding working for you, and what would that many more be worth to you?"
    );
    assert_eq!(copy::accounting::FEEDBACK_SUBMIT, "Send");
    assert_eq!(
        copy::accounting::FEEDBACK_SENT,
        "Sent. A person reads every request, and credits usually follow. Check back here; we don't email about it."
    );
}

#[test]
fn the_how_it_works_heading_and_lede_are_pinned_verbatim() {
    assert_eq!(copy::landing::HOW_IT_WORKS_HEADING, "How a Sounding works");
    assert_eq!(
        copy::landing::HOW_IT_WORKS_LEDE,
        "You're negotiating a price — a salary, a day rate, a used car. You have a limit you don't want to say first. So do they."
    );
}

#[test]
fn how_it_works_step_1_is_pinned_verbatim() {
    assert_eq!(
        copy::landing::STEP1_LEAD,
        "Create a Sounding and send the invite link."
    );
    assert_eq!(
        copy::landing::STEP1_REST,
        "It takes about a minute, and you both need the page open at the same time, within the hour, so do it while you're already talking. You'll need an account (for now, with a signup code); the person you invite needs nothing and pays nothing. Sounding doesn't charge money yet: each Sounding uses one credit."
    );
}

#[test]
fn how_it_works_step_2_is_pinned_verbatim_a_words_holder_claim() {
    // docs/protocol.md §6, security.wordsExplainer — deliberately not an
    // identity claim.
    assert_eq!(
        copy::landing::STEP2_LEAD,
        "Confirm the check words together."
    );
    assert_eq!(
        copy::landing::STEP2_REST,
        "Check words are a few words you both confirm before you compare. If they match, you're connected to whoever holds the same words. By default they travel inside the link, so send it privately, or leave them out and say them out loud."
    );
}

#[test]
fn how_it_works_step_3_is_pinned_verbatim_never_decryptable() {
    // docs/overview.md constraint 2, security.intro.
    assert_eq!(
        copy::landing::STEP3_LEAD,
        "Each of you enters your number, in private."
    );
    assert_eq!(
        copy::landing::STEP3_REST,
        "Agree on the unit first (say, thousands of dollars a year): the page doesn't know it, and different units give a wrong answer. Your browsers then compare the numbers using cryptography. The messages they exchange can't be turned back into either number, by us or anyone else, and only the yes or no comes out."
    );
}

#[test]
fn how_it_works_step_4_is_pinned_verbatim_the_result_semantics_claim() {
    // result.basedOnInputs's claim family.
    assert_eq!(
        copy::landing::STEP4_LEAD,
        "You both get the same one answer: is a deal possible?"
    );
    assert_eq!(
        copy::landing::STEP4_REST,
        "Yes means the ceiling (the most one of you would pay) is at least the floor (the least the other would accept); a tie counts as yes. Nobody learns the other's number or the size of the gap, just yes or no."
    );
}

#[test]
fn the_how_it_works_footer_line_is_pinned_verbatim() {
    assert_eq!(
        copy::landing::HOW_IT_WORKS_FOOTER,
        "How this works under the hood, and what we keep:"
    );
}

#[test]
fn the_resume_banners_copy_is_pinned_verbatim() {
    assert_eq!(
        copy::landing::RESUME_BANNER_LINE,
        "You have a Sounding you haven't finished setting up."
    );
    assert_eq!(copy::landing::RESUME_BANNER_FINISH, "Finish setup");
    assert_eq!(copy::landing::RESUME_BANNER_DISCARD, "Discard");
}

#[test]
fn the_join_page_what_is_this_link_label_is_pinned() {
    assert_eq!(copy::links::WHAT_IS_THIS, "What is this?");
}

#[test]
fn the_create_stages_back_to_landing_label_is_pinned() {
    assert_eq!(copy::landing::BACK, "Back");
}

#[test]
fn the_arrived_later_feedback_line_is_pinned_verbatim() {
    assert_eq!(
        copy::accounting::FEEDBACK_OPEN,
        "We have your request. It's waiting for the person who reads these; credits usually follow."
    );
}

#[test]
fn the_zero_credits_banners_button_label_is_pinned() {
    assert_eq!(copy::landing::GET_MORE, "Get more credits");
}

#[test]
fn the_carried_surfaces_keep_one_load_bearing_claim_each() {
    // One claim per surface not otherwise pinned above.
    assert_eq!(copy::result::DEAL_POSSIBLE, "Yes: a deal is possible.");
    assert_eq!(
        copy::result::NO_DEAL,
        "No: a deal isn't possible at the numbers you entered."
    );
    assert_eq!(copy::code_box::HEADING, "Before you begin");
    assert_eq!(copy::create_form::TITLE, "Sounding");
    assert_eq!(copy::privacy::TITLE, "What we store");
    assert_eq!(copy::security::TITLE, "Security model");
}

#[test]
fn the_unreviewed_caveat_names_english_as_what_we_mean() {
    // The caveat that licenses offering a catalog before its reviewer signs off
    // — the mark beside the name in the control, the notice with the reader.
    assert_eq!(copy::locale::UNREVIEWED_MARK, "unreviewed");
    assert_eq!(
        copy::locale::UNREVIEWED_NOTICE,
        "This translation is automatic and has not yet been checked by someone who reads the language. Where it differs from the English, the English is what we mean."
    );
}

#[test]
fn the_security_pages_network_address_line_is_pinned() {
    assert_eq!(
        copy::security::THREAT_ADDRESS,
        "Your network address. In a hosted Sounding everything goes through our server, so the other person never learns your address. Our server does, as any website does; the privacy page says what we keep, and for how long. A free Sounding connects your browsers directly, so there each of you gets the other's address."
    );
}

#[test]
fn the_security_pages_repeat_query_line_claims_only_the_credit_cost() {
    // relayd has no rate limit, and a joiner
    // has no account a per-pair limit could key on, so the line claims the
    // credit cost and nothing else.
    assert_eq!(
        copy::security::THREAT_REPEAT,
        "Someone running Sounding after Sounding against the same person. Each yes or no is itself information: by changing their number every time, they can narrow down yours, roughly halving the range with each answer. One Sounding gives one answer. Another answer takes another Sounding: a new credit on the hosted version, a new link on the free one, and each time you have to enter your number again. If someone keeps asking for another one, ask why."
    );
}

#[test]
fn the_create_forms_fold_summary_is_pinned() {
    // The one disclosure the role and the submit sit above.
    assert_eq!(
        copy::create_form::MORE_OPTIONS,
        "Check words and other options"
    );
}

#[test]
fn the_appearance_controls_five_strings_are_pinned() {
    // The control's name, its three states, and the privacy-page sentence
    // beside the language one — its own sentence, so that one's
    // translations stay current.
    assert_eq!(copy::theme::LABEL, "Appearance");
    assert_eq!(copy::theme::AUTO, "Auto");
    assert_eq!(copy::theme::LIGHT, "Light");
    assert_eq!(copy::theme::DARK, "Dark");
    assert_eq!(
        copy::privacy::STORE_BROWSER_APPEARANCE,
        "Your light or dark mode choice is kept the same way, in your browser only, if you pick one instead of leaving it to your system."
    );
}

#[test]
fn the_free_address_disclosures_say_who_gets_what_before_the_press() {
    // The free tier's rule (docs/free-tier.md): the button is the consent, so
    // what it hands over is pinned, and so is that nothing has happened
    // yet on the joiner's side.
    assert_eq!(
        copy::free::DISCLOSURE_BODY,
        "This is a free Sounding: your browser connects directly to theirs. If you continue, the person who sent this link gets your IP address, which can show roughly where you are and who your internet provider is, and may get your local network address. If the link was passed on, someone else who has it could get your address instead. The server that introduces your browsers and the STUN server you pick see your IP address too. None of that has happened yet."
    );
    assert_eq!(
        copy::free::DISCLOSURE_SUBMIT,
        "Share my address and connect"
    );
    assert_eq!(
        copy::free::CREATE_DISCLOSURE,
        "A free Sounding connects your browser directly to theirs. To do that, the person you invite gets your IP address, which can show roughly where you are and who your internet provider is, and may get your local network address. Your address goes to whoever opens the link first and presses the button, who may not be the person you meant if the link is passed on. The servers that introduce your browsers and tell yours its public address see your IP address too, and so does the site the default server list comes from (tailcat.dev)."
    );
    assert_eq!(
        copy::free::CREATE_SUBMIT,
        "Share my address and make the link"
    );
}

#[test]
fn the_free_result_line_claims_no_record_and_the_privacy_page_names_every_recipient() {
    // Paid's
    // retention line is false on free, which is why this one exists.
    assert_eq!(
        copy::free::RESULT_RETENTION,
        "Computed in your two browsers. We keep no record of it, and the answer went nowhere else; the servers that introduced you saw your IP addresses and that two browsers met."
    );
    assert_eq!(
        copy::free::PRIVACY_FORWARDED,
        "Anyone you or they forward the link to, and any chat app that carries it, can read the link's connection key and its check words, if it has them. Send it the way you'd send anything private."
    );
    assert_eq!(
        copy::free::PRIVACY_HOST,
        "The host of this page (GitHub Pages) gets: your IP address and that the page was fetched; assume it keeps a log of both. Never the part of the link after the #."
    );
}

#[test]
fn the_free_traffic_view_keeps_asked_apart_from_answered_and_claims_no_server() {
    // A browser can name fewer STUN servers than were asked,
    // and "each may see your address" is the disclosure's own claim.
    assert_eq!(
        copy::free_trace::stun_asked("a"),
        "Asked (each may see your address): a"
    );
    assert_eq!(
        copy::free_trace::stun_answered("a"),
        "Answered, as this browser reports it: a"
    );
    assert_eq!(
        copy::free_trace::TRANSPORT,
        "In this Sounding, every message went straight between your two browsers, encrypted."
    );
    assert_eq!(copy::free_trace::COPY, "Copy this report (no addresses)");
    assert_eq!(
        copy::free_trace::THEIR_CANDIDATE_HOST,
        "their device on its network"
    );
    assert_eq!(
        copy::free_trace::THEIR_CANDIDATE_SRFLX,
        "their public address"
    );
    assert_eq!(
        copy::free_trace::THEIR_CANDIDATE_PRFLX,
        "an address you saw them from"
    );
    assert_eq!(copy::free_trace::NOT_CONNECTED_YET, "not connected yet");
}

#[test]
fn deleting_an_account_says_what_goes_and_what_stays() {
    // Account deletion (docs/privacy.md): the person goes, the record stays,
    // and the confirmation says so before anything happens. Wording approved
    // 2026-11-25.
    assert_eq!(copy::accounting::DELETE_OPEN, "Delete my account…");
    assert_eq!(
        copy::accounting::DELETE_BODY,
        "This can't be undone. We delete your email address and sign-ins now, revoke your API keys and erase their names, and erase the words of anything you wrote to us. Any credits left on your account are given up. We keep the record of credits granted and used, under an account id with no address attached; encrypted backups that still hold your address are deleted within 14 days."
    );
    assert_eq!(copy::accounting::DELETE_CONFIRM, "Delete my account");
    assert_eq!(copy::accounting::DELETED, "Your account is deleted.");
    assert_eq!(
        copy::accounting::DELETE_ERROR,
        "Your account could not be deleted. Try again, or write to privacy@thesounding.site."
    );
    // And the privacy page says the same thing, with the two ways to ask.
    assert_eq!(
        copy::privacy::SIGN_IN_RETENTION,
        "Your account, its ledger and anything you sent us are kept as long as the account exists. To delete it, use Delete my account on the main page while signed in, or write to privacy@thesounding.site from the same address. Your email address and sign-ins are deleted at once, your API keys are revoked and their names erased, and the words of your messages are erased. The ledger stays, under an account id with no address attached, because we need a record of credits granted and used that can't be rewritten."
    );
}

#[test]
fn the_security_pages_counterparty_line_carries_the_not_yet_hardened_caveat() {
    // docs/protocol.md §3: neither privacy nor correctness of the bit is
    // claimed against modified code yet (approved 2026-12-08).
    assert_eq!(
        copy::security::THREAT_COUNTERPARTY,
        "The other person. They can stop the comparison, and the person who created the Sounding can stop it after seeing the answer, before you see it (see below). The comparison is designed so they can't learn your number or change your answer, but it isn't yet hardened against someone who changes their browser's code, so for now use it where a wrong answer, or the other person learning your number, would cost little."
    );
}
