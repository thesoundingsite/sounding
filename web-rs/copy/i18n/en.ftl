### Every user-facing string in the product, one auditable surface — the
### copy catalog as locale data. Two jobs:
###
### 1. Claim discipline: entries that carry a sanctioned claim cite the doc
###    line that sanctions them in a comment, and the copy crate's tests pin
###    those claims as literal strings — a wording change trips a test and a
###    review, never a silent drift (docs/overview.md "Inherent limitations",
###    docs/privacy.md §4's claims table).
### 2. Translation-readiness: this file is locale-neutral data. A second
###    locale is another .ftl with the same message ids; the emitter
###    (src/lib.rs) generates the typed Rust module from it, so language
###    never leaks into code.
###
### Dialect, enforced by the emitter (it rejects what it does not know):
### one message per entry, ids prefixed with the section (`## section`
### group comments carry the section name on their first line), variables
### in snake_case matching the generated Rust parameters, selects only as
### a message's sole content (exact arms like [1], CLDR plural-category arms
### like [one] or [two] under the locale's rule — every category the rule
### produces must have an arm, none it never produces may — and *[other]),
### and terms for the shared vocabulary below.

# Display names for the two Bound roles (docs/product.md §2.1/§2.8).
-role-label = { $role ->
        [ceiling] ceiling
       *[floor] floor
    }

-role-hint = { $role ->
        [ceiling] the most you would pay
       *[floor] the least you would accept
    }

# The stub checkout's displayed price.
# Display copy only — deliberately not part of any DTO, and nothing
# server-side reads this value.
-stub-price = $19

## createForm

create-form-title = Sounding

# docs/overview.md one-line pitch, consumer-voiced.
create-form-tagline = Find out if a deal is possible without either side revealing their number.

# The create stage's own heading: a screen reader lands on the heading.
create-form-heading = Set up your Sounding

create-form-role-prompt = Are you paying or being paid?

create-form-role-ceiling = I'm paying: I'll enter the most I'd pay (my ceiling)

create-form-role-floor = I'm being paid: I'll enter the least I'd accept (my floor)

# docs/product.md §2.6, default (click-and-go) mode — required copy.
create-form-code-hint-linked = Check words are a few words you both confirm before comparing numbers, so you know you're connected to whoever has the same words. Yours are in the link and will fill in for the person you send it to. Anyone who can read the message you send it in can see them too.

create-form-code-hint-spoken = You'll tell the other person these check words yourself. They won't be in the link.

create-form-spoken-toggle = Leave the check words out of the link (I'll tell them myself)

create-form-suggest-words = Suggest words

# docs/protocol.md §6's honest limitation, "must not be softened" (product
# spec §2.6): private from us, not from the link's channel; nudge
# *adding* spoken words so they compose with the link's.
create-form-link-privacy = We never receive the check words in the link, but anyone who can read the message you send the link in can. For more privacy, once you've both opened the Sounding, add a word or two to the check words on both screens, said out loud rather than written down.

# The fold: the role and the submit
# are the form; the check words, the spoken toggle and the privacy
# note sit under this one disclosure, closed until asked.
create-form-more-options = Check words and other options

create-form-submit = Create a Sounding

create-form-submitting = Creating…

create-form-error-create = Could not create a Sounding. Try again.

create-form-error-network = Could not reach the server. Check your connection and try again.
# The relay's per-IP limit refused (rate_limited); about the network, never the person.
create-form-error-rate-limited = Too many attempts from your network. Try again in a few minutes.


## landing
## The landing shell: the how-it-works section's copy, the
## resume/discard banner for a pending checkout, and the create stage's
## quiet way back to the landing. The how-it-works block and the banner
## strings are pinned wording in the copy crate's tests/pins.rs: changing
## them needs copy review. Step
## citations: step 2 -> docs/protocol.md §6 (security.wordsExplainer, a
## words-holder claim, deliberately not an identity claim); step 3 ->
## docs/overview.md constraint 2 ("never leave the browser in any
## decryptable form") and security.intro; step 4 -> the result-semantics
## claims pinned for result.basedOnInputs.

landing-how-it-works-heading = How a Sounding works

landing-how-it-works-lede = You're negotiating a price — a salary, a day rate, a used car. You have a limit you don't want to say first. So do they.

landing-step1-lead = Create a Sounding and send the invite link.

landing-step1-rest = It takes about a minute, and you both need the page open at the same time, within the hour, so do it while you're already talking. You'll need an account (for now, with a signup code); the person you invite needs nothing and pays nothing. Sounding doesn't charge money yet: each Sounding uses one credit.

landing-step2-lead = Confirm the check words together.

landing-step2-rest = Check words are a few words you both confirm before you compare. If they match, you're connected to whoever holds the same words. By default they travel inside the link, so send it privately, or leave them out and say them out loud.

landing-step3-lead = Each of you enters your number, in private.

landing-step3-rest = Agree on the unit first (say, thousands of dollars a year): the page doesn't know it, and different units give a wrong answer. Your browsers then compare the numbers using cryptography. The messages they exchange can't be turned back into either number, by us or anyone else, and only the yes or no comes out.

landing-step4-lead = You both get the same one answer: is a deal possible?

landing-step4-rest = Yes means the ceiling (the most one of you would pay) is at least the floor (the least the other would accept); a tie counts as yes. Nobody learns the other's number or the size of the gap, just yes or no.

landing-how-it-works-footer = How this works under the hood, and what we keep:

# The resume/discard banner: deliberately no hint about spending —
# "Discarding spends nothing" would be false in the `settle_unavailable`
# state, where the spend stands and the pending record is the retry
# handle. Pinned wording: changing it needs copy review.
landing-resume-banner-line = You have a Sounding you haven't finished setting up.

landing-resume-banner-finish = Finish setup

landing-resume-banner-discard = Discard

# The create stage's quiet way back to the landing. Pinned wording:
# changing it needs copy review.
landing-back = Back

# The zero-credits banner's one button. Pinned wording: changing it needs
# copy review.
landing-get-more = Get more credits


## checkout
## The stub checkout: entered iff the create
## response's `state` is DRAFT. Exactly two buttons, no abandon control
## — an abandoned checkout rots to VOID via the existing sweeper instead.

checkout-title = Complete payment

# Web-side display copy only — see STUB_PRICE_DISPLAY above.
checkout-price = { -stub-price } per Sounding

# The stub must never be mistakable for a real charge. Pinned wording:
# changing it needs copy review.
checkout-stub-notice = No real payment will be taken. This is a stub checkout for testing the flow — pick the outcome you want to simulate.

checkout-succeed = Payment succeeded

checkout-fail = Payment failed

checkout-submitting = Sending…

checkout-error-settle = Could not record the payment outcome. Try again.


## paymentFailed

payment-failed-title = Payment failed

# The honest VOID copy. Pinned wording: changing it needs copy review.
payment-failed-explanation = The payment didn't go through. This Sounding was never live — nothing to refund, nothing was shared.


## accounting
## The accounting flow: entered instead
## of the stub checkout above, on the same DRAFT branch, iff
## VITE_ACCOUNTING_BASE is configured. email entry -> check-your-email ->
## verify (the magic link's token, read from the URL fragment) -> session
## in localStorage -> authorize the DRAFT Sounding. The out-of-credits
## fields below (outOfCredits.../redeem.../requestMore.../feedback...) are
## the screen's settled wording, most of it pinned in tests/pins.rs:
## changing it needs copy review.

accounting-email-title = Sign in with your email

accounting-email-hint = To start a Sounding you need an account. Enter your email and we'll send you a sign-in link. The person you invite never needs an account.

accounting-email-label = Email address

accounting-email-submit = Send link

accounting-email-submitting = Sending…

# The signup-code gate. The field itself is labelled with
# accounting-redeem-label; this is the line under it.
accounting-signup-code-hint = New accounts need a signup code for now: enter yours here. To ask for one, write to support@thesounding.site. Already have an account? Leave this blank.

accounting-error-email = Could not send a link to that address. Check it and try again.

accounting-error-network = Could not reach the server. Check your connection and try again.

# accountingd's per-IP limit refused (rate_limited). About the caller, never the
# address: it says nothing about whether an account exists.
accounting-error-rate-limited = Too many attempts from your network. Try again in a few minutes.

accounting-check-email-title = Check your email

accounting-check-email-hint = We sent a link to that address. Open it in this browser to continue.

# Approved 2026-11-24, after a test sign-in mail landed in Outlook.com's
# junk folder with SPF, DKIM and DMARC all passing. Says nothing about whether
# a mail was sent: true whatever the address.
accounting-check-email-junk = Not there in a few minutes? Check your junk or spam folder.

# True whatever the address: it describes the gate, never the account.
accounting-check-email-new-here = If you're new and didn't enter a signup code, we didn't send an email: new accounts need one for now. To ask for one, write to support@thesounding.site.

accounting-verifying = Confirming your email…

accounting-error-verify = That link didn't work — it may have expired or already been used.

# A code the link carried was spent by somebody else first; the sign-in
# itself worked.
accounting-signup-code-not-applied = You're signed in, but that signup code had already been used, so it added no credits.

accounting-request-new-link = Request a new link

accounting-authorizing = Setting up your Sounding…

# The informed-spend confirmation: a
# session with credits stops here, and this button is the only spend
# click in the product — nothing is used by arriving, only by choosing.
accounting-loading-account = Checking your account…

accounting-confirm-title = Start this Sounding?

accounting-confirm-balance = Credits: { $credits }. Starting this Sounding uses 1.

accounting-confirm-button = Use 1 credit and start

# The create page's identity line: the balance in view before Create.
accounting-soundings-left = Credits left: { $credits }

# `wrong_state`: relayd refused
# definitively and the spend was already reversed — not retryable.
accounting-error-wrong-state = This Sounding can't be started any more (it may have expired or been cancelled). No credit was used.

# `settle_unavailable` — the authorize contract's one retryable code: the
# spend stands, and retrying the same authorize call is safe.
accounting-error-settle-unavailable = Could not finish setting up your Sounding just now. It's safe to try again: you won't use a second credit.

accounting-retry = Try again

accounting-error-authorize = Could not reach the server to finish setting up your Sounding. Reload this page to try again.

# The out-of-credits screen, entered exactly as written, including its
# straight apostrophes — not restyled to this catalog's usual
# typographic ones, because this is settled text, not a draft. Pinned
# wording: changing it needs copy review.
accounting-out-of-credits-title = You're out of credits

# One clause: "runs on feedback, not money" and the one-person claim,
# pinned in tests/pins.rs.
accounting-out-of-credits-body = Sounding doesn't charge money yet. Instead, tell us how it's working for you and how many more credits you'd like; the person who runs Sounding reads every request and adds credits by hand. A signup code adds credits too.

# "Signup code", not "invite code": "invite" is the Respondent's link.
accounting-redeem-heading = Have a signup code?

accounting-redeem-label = Signup code

accounting-redeem-button = Redeem

accounting-redeem-submitting = Redeeming…

accounting-error-signup-code = That signup code isn't valid.

accounting-request-more-heading = Request more credits

accounting-requested-credits-label = How many more credits do you want?

accounting-error-requested-credits-required = Enter how many more credits you want.

accounting-feedback-message-label = How is Sounding working for you, and what would that many more be worth to you?

accounting-feedback-submit = Send

accounting-feedback-submitting = Sending…

accounting-feedback-sent = Sent. A person reads every request, and credits usually follow. Check back here; we don't email about it.

# The arrived-later line (pinned wording: changing it needs copy review):
# shown whenever an ask is already open at mount, on both the checkout's
# out-of-credits screen and the credits view — `feedbackSent` stays for
# the just-submitted moment, which this line does not describe.
accounting-feedback-open = We have your request. It's waiting for the person who reads these; credits usually follow.

accounting-error-feedback = Could not send that. Try again.

accounting-error-feedback-throttled = Not sent — your earlier message is still in the queue.

# The session chrome on the out-of-credits screen: whose account the
# screen is acting on, and the way out of it.
accounting-signed-in-as = Signed in as { $email }

accounting-sign-out = Sign out

accounting-signing-out = Signing out…

# The Account screen and its API keys (docs/api-keys.md).
# Approved 2026-11-25: every string from here to the end of this
# block.
accounting-account-open = Account

accounting-account-title = Your account

accounting-keys-title = API keys

accounting-keys-intro = An API key lets a program act as your account: it can start Soundings, spend your credits, and make or revoke keys. You only need one if you're connecting your own software. Keep it like a password.

accounting-keys-loading = Loading your keys…

accounting-keys-none = You have no API keys.

accounting-error-keys-load = Could not load your keys. Reload this page to try again.

accounting-key-made = Made { $date }

accounting-key-last-used = Last used { $date }

accounting-key-never-used = Never used

accounting-key-revoked = Revoked { $date }

accounting-key-revoke = Revoke

accounting-key-revoke-confirm = Revoke "{ $name }"? Anything using it stops working at once.

accounting-key-revoke-yes = Revoke it

accounting-key-revoke-no = Keep it

accounting-key-name-label = Name for a new key

accounting-key-mint = Make a key

accounting-key-minting = Making…

accounting-key-secret-title = Your new key: { $name }

accounting-key-secret-warning = Copy it now: it won't be shown again. Anyone who has it can spend your credits.

accounting-key-secret-done = I've copied it

accounting-error-key-name = Give the key a name, up to 100 characters.

accounting-error-key-too-many = You already have 10 live keys, the most allowed. Revoke one first.

accounting-error-key = Could not do that. Try again.

# Account deletion, on the landing under the account line
# (docs/privacy.md: the person goes, the record stays). Quiet until opened;
# the confirmation names what is given up and what stays.
accounting-delete-open = Delete my account…

accounting-delete-title = Delete your account?

accounting-delete-body = This can't be undone. We delete your email address and sign-ins now, revoke your API keys and erase their names, and erase the words of anything you wrote to us. Any credits left on your account are given up. We keep the record of credits granted and used, under an account id with no address attached; encrypted backups that still hold your address are deleted within 14 days.

accounting-delete-confirm = Delete my account

accounting-delete-keep = Keep my account

accounting-deleting = Deleting…

accounting-deleted = Your account is deleted.

accounting-delete-error = Your account could not be deleted. Try again, or write to privacy@thesounding.site.


## linkPage

link-page-title = Send this invite link

link-page-copy-button = Copy invite link

# The copy button's outcome: the
# button reads "copied" for two seconds and the live region says so; a
# refused clipboard is said the same way, with the fallback a person can
# do by hand.
link-page-copied = Link copied

link-page-copy-failed = Could not copy the link — select it and copy it yourself.

# The system share sheet, offered only where the browser has one.
link-page-share-button = Share invite link

# docs/product.md §2.6 spoken mode: the link goes out without the words.
link-page-link-omits-code = This link doesn't carry your check words. Tell them to the other person out loud, on a call or in person, not in the same message as the link.

link-page-refresh-warning = Keep this tab open, and don't reload it, until the Sounding has finished. It holds your access key, the only thing that lets you take part, and we can't send it again; without it this Sounding can't go ahead.

link-page-continue-button = Continue to your Sounding


## consent

consent-loading = Loading your invite…

consent-error-title = Couldn't open this invite

consent-error-invalid = This invite link is no longer valid.

consent-error-network = Could not reach the server. Try again.
consent-error-rate-limited = Too many attempts from your network. Try again in a few minutes.

# The network error's one control: the same read, again.
consent-retry = Try again

# DRAFT behind a link: the Initiator is still at —
# or walked away from — the checkout. Not a terminal screen: settlement
# may still land, so the link is told to keep, not to give up.
consent-not-ready-title = This Sounding isn't ready yet

consent-not-ready-hint = The person who invited you hasn't finished setting it up. Keep the link — it will work once they have.

consent-title = You've been invited to a Sounding

# docs/product.md §2.4: the screen names no inviter and says so plainly —
# a self-declared name on an unauthenticated invite is a spoofing
# surface, so there is none.
consent-no-vouch = We have the email address of the account that created this Sounding, but we can't tell who sent you this link. Check that it came from someone you expect.

# The lede: one paragraph carrying docs/product.md §2.4's role +
# exactly-what-is-revealed requirements, action-first. The
# whole-number/unit sentence sits at the bound input instead, where it is
# acted on.
consent-intro = A Sounding tells two people whether a deal is possible without either of them saying their number. You'll enter your { -role-label($mine) } ({ -role-hint($mine) }); the other person enters their { -role-label($theirs) }. Neither of you sees the other's number or the gap, only yes or no. This page doesn't know what the deal is about or what unit you're using, so agree on both with the person who sent the link before you join.

# docs/privacy.md §3, the public one-liner's retention sentence.
consent-retention = Our records of a Sounding are deleted 30 days after it ends.

consent-expires-in = This Sounding expires in { $remaining }. You'll both need the page open at the same time before then.

consent-repeat-caution = Each Sounding tells the other person one yes or no about your number. Someone who asks for Sounding after Sounding, changing their number each time, can narrow yours down, so if you're asked to repeat one, ask why.

consent-join = Join this Sounding

consent-decline = Decline

consent-declining = Declining…


## links
## The quiet link-out labels — the app shows, the static pages tell.

links-what-we-store = What we store

links-how-this-works = How this works

# ConsentScreen's link back to the landing. Pinned wording: changing it needs copy review.
links-what-is-this = What is this?


## respondentApp

respondent-app-incomplete-title = This invite link looks incomplete

respondent-app-incomplete-hint = Ask the person who invited you to resend the link.


## codeBox

# docs/product.md §2.6: the step's one heading — never called a lobby, never given a jargon name.
code-box-heading = Before you begin

code-box-label = Check words


## confirmStep

confirm-step-confirm = Confirm

# docs/product.md §2.6, default (click-and-go) mode — the joiner's-page hint, shown at the step itself.
confirm-step-hint-from-link = These check words came from your invite link. Both of you confirm them before comparing, so you know you're connected to whoever has the same words. If the person who invited you told you different words, use theirs.

# Spoken mode: the box arrives empty and typing happens here.
confirm-step-hint-ask = Ask the person who invited you for the check words, or type the ones they told you. Both of you confirm them before comparing, so you know you're connected to whoever has the same words.


## banner

# docs/product.md §2.6 / docs/protocol.md §6: claims exactly this and nothing
# more — a claim about the channel, not about who holds the other end.
# No copy anywhere may say more.
banner-confirmed = Check words confirmed: the other browser in this Sounding has the same words you do.


## lobby

lobby-both-connected = You're both connected.

lobby-waiting-for-peer = Waiting for the other person to join.

lobby-expires-in = This Sounding expires in { $remaining }.


## status

status-connecting = Connecting to your Sounding…

status-reconnecting = Connection dropped — reconnecting to your Sounding…

# docs/product.md §2.6: names which party we're waiting on, not "connecting" or "loading".
status-confirm-waiting = Waiting for the other person to confirm the check words…

status-computing = Comparing your numbers… Keep this tab open.


## bound

bound-empty = Enter a whole number.

# docs/product.md §2.8: whole numbers, no currency — we were never told one.
bound-not-integer = Use a whole number: digits only, no decimal point or currency sign.

bound-out-of-range = Enter a whole number between { $min } and { $max }.


## boundEntry

# Step 2's heading: the screen opens with the banner, and a screen reader
# lands on the heading.
bound-entry-title = Enter your { -role-label($role) }

# docs/product.md §2.8: the "this never leaves your device" affordance.
bound-entry-privacy = Your number leaves this device only in encrypted form, inside the comparison.

bound-entry-label = Your { -role-label($role) } ({ -role-hint($role) })

# The unit sentence, at the input where it is acted on: docs/product.md
# §2.8, whole numbers in a unit we were never told.
bound-entry-hint = A whole number in the unit you both agreed on (for example, thousands of dollars a year). If you used different units, the answer will be wrong.

bound-entry-submit = Submit your { -role-label($role) }

# docs/product.md §4: ties count as a deal — stated in fine print.
bound-entry-tie-fine-print = If your numbers are exactly equal, that counts as a deal.

bound-entry-retry-note = The connection dropped before the comparison finished, so it's starting again. Nothing was revealed.


## result

# docs/product.md §2.9: exactly two states, these exact headings.
result-deal-possible = Yes: a deal is possible.

result-no-deal = No: a deal isn't possible at the numbers you entered.

# docs/overview.md honest limitation: results are "based on what each side entered".
result-based-on-inputs = This answer comes only from the numbers you each entered. Nothing else was revealed: not the gap, not the other person's number.

# docs/product.md §2.7: the result SAS is a consistency check, not the
# anti-MITM defence — and its caption must not read like the confirmed
# banner's channel claim. Pinned wording: changing it needs copy review.
result-sas-caption = Result fingerprint: these words should match the ones on the other person's screen. If they don't, you didn't both see the same comparison, so don't rely on this answer.

# docs/privacy.md §1: the result bit is never stored — the outcome
# record says a Sounding completed, not what it said — and is purged
# after 30 days.
result-retention = Computed in your two browsers and never sent to us. We keep a note that this Sounding finished, not the answer, so it can't be shown again; the note is deleted after 30 days.

result-next-yes = What now: someone still has to name a price, but you both know a deal exists, so neither of you has to open with your limit. Any price between your two numbers works for both of you.

result-next-no = What now: at these numbers, the most one of you would pay is below the least the other would accept, and neither of you knows by how much. Talk about whether either of you can move. Another Sounding with a different number tells the other person more about yours.

result-rerun-cta = Start another Sounding


## outcomes

outcomes-restart = Start a new Sounding

# docs/product.md §3 / docs/protocol.md §7: the PARTIAL fairness edge, told honestly.
outcomes-partial-title = The other person left before the answer reached you

outcomes-partial-hint = They may have seen the answer; you haven't. One side always gets the answer a moment before the other, and it's always the person who created the Sounding. Leaving can be an accident or deliberate. Your number itself was not revealed, and this Sounding is over.

# The Initiator's two cases (docs/protocol.md §7). PARTIAL before its release:
# its lambda never went, so nobody has the answer. Withheld (PARTIAL or a new
# attempt after its release): its lambda went, so the Respondent may have it.
outcomes-partial-initiator-title = The comparison stopped before either of you got the answer

outcomes-partial-initiator-hint = The connection ended before your browser received the other side's last part of the comparison, so neither of you has the yes or no. Your number itself was not revealed, and this Sounding is over.

outcomes-withheld-initiator-title = The answer didn't reach you

outcomes-withheld-initiator-hint = Your browser had sent its last part of the comparison when the connection ended, so the other person may have the answer; you don't. It can't be run again: a second run could tell them more about your number. Your number itself was not revealed, and this Sounding is over.

# Either party, when the comparison failed (a deviation, a fatal error) after
# this side's last frame went: docs/protocol.md §7, "we tell you exactly what
# they may have learned".
outcomes-ended-after-release-title = The comparison stopped before the answer reached you

outcomes-ended-after-release-hint = Your browser had already sent its last part of the comparison when it stopped, so the other person may have the answer; you don't. That can be an accident or deliberate. Your number itself was not revealed, and this Sounding is over.

# A party reloading the invite link after COMPLETED. docs/privacy.md
# §1: the result bit is never stored, so completed is all this screen can
# honestly say — the same claim in the same words as `result-retention`
# (one wording for both), pinned in tests/pins.rs.
outcomes-completed-title = This Sounding has already finished

outcomes-completed-hint = Computed in your two browsers and never sent to us. We keep a note that this Sounding finished, not the answer, so it can't be shown again; the note is deleted after 30 days.

# A party reloading the invite link after PARTIAL. Deliberately says less
# than the in-session Partial screen: "they may have seen the answer" is
# only true for the party that did not get it, and a reload does not know
# which side this tab was.
outcomes-partial-ended-title = This Sounding has ended

outcomes-partial-ended-hint = It ended before the answer reached both of you.

outcomes-expired-title = This Sounding expired before it finished

# No automatic refund path exists: the residual case is a manual
# reversal by the person who runs this.
outcomes-expired-hint = Neither number was revealed. If a credit was used and the comparison never ran, write to support@thesounding.site and we'll restore it.

outcomes-abandoned-title = This Sounding ended without an answer

outcomes-abandoned-hint = The other person declined, or the connection kept failing before the comparison could finish. Your number was not revealed.

outcomes-cancelled-title = This Sounding was cancelled

# Same manual-reversal honesty as `expiredHint`.
outcomes-cancelled-hint = The person who created it cancelled it before it ran. If a credit was used on it, they can write to support@thesounding.site to have it restored.

# VOID (docs/product.md §3): the fee never settled, so the Sounding never
# went live. Reachable from a link because the stub checkout puts the link
# in the world before settlement; the payment itself is the Initiator's
# business, so this screen doesn't mention it.
outcomes-void-title = This Sounding was never started

outcomes-void-hint = Its setup was never finished, so nothing ran and nothing was shared.

# docs/overview.md honesty rule: name what actually happened, don't blame the network.
outcomes-deviation-title = The comparison was stopped

outcomes-deviation-hint = Your browser received messages from the other side that didn't follow the rules of the comparison, so it stopped, and you got no answer. That can be a bug or deliberate tampering. Your number was not revealed.

outcomes-mismatch-title = The check words didn't match

# docs/product.md §2.6: a mismatch fires before any Bound is used, and must not look like a network error.
outcomes-mismatch-hint = Nothing was revealed: your browser stops before either number is used. Check the words with the other person, then try again.

outcomes-mismatch-retry = Try again

# The sounding-wide budget (docs/protocol.md §6) — there is no per-attempt cap.
outcomes-mismatch-budget-spent = Too many check-word attempts on this Sounding didn't match, so this browser tab won't start it again. To try again, start a new Sounding and agree on the check words out loud.

outcomes-locked-title = This Sounding is locked

# docs/protocol.md §6: past the budget the client says plainly that someone may be guessing.
outcomes-locked-hint = Too many check-word attempts didn't match. Someone may be guessing the words, so this browser tab won't start this Sounding again. To try again, start a new Sounding and agree on the check words out loud.

outcomes-fatal-title = Something went wrong

outcomes-fatal-hint = The connection to your Sounding failed and couldn't be recovered. Your number was not revealed.

# The two sides compiled different circuits (crates/core's circuit check):
# one of them is running an older or newer build of this page. Caught before
# any number entered the engine.
outcomes-out-of-date-title = This page is out of date

outcomes-out-of-date-hint = You and the other person are running different versions of this page, so the comparison didn't start. Nothing you entered was revealed. This Sounding can't continue: you should both reload the page to update it, and the person who created the Sounding can then start a new one.


## trace

trace-show = Show me what's happening

trace-hide = Hide what's happening

# Transport-neutral by design: whose wire this is belongs to the
# transport line the drawer shows under it (trace-transport-relay). Every
# run crosses our server, but saying so stays that line's job, not
# the hint's.
trace-hint = A live log of the messages your browser sends and receives during this Sounding.

# The drawer's three local narration lines. trace_view.rs derives *when*
# each appears (after the first sealed frame, at the first input-phase
# frame, after the output frames); the words live here.
trace-narration-sealed = session key derived locally — every frame from here is sealed

trace-narration-input = your number entered the engine — as masked wire labels

trace-narration-output = the answer computed in this browser: one yes/no bit, and nothing else

trace-phase-handshake = handshake — proving we hold the same words

# The circuit check: the first sealed frame, before the engine starts.
trace-phase-check = circuit check — making sure we run the same circuit

trace-phase-fpre = preprocessing — most of the traffic

trace-phase-input = input & evaluation — the numbers enter

trace-phase-output = output — both sides open the one bit

trace-phase-engine = engine exchange

trace-dir-send = you ▶▶ them

trace-dir-recv = you ◀◀ them

trace-dir-both = you ◀▶ them

trace-dir-ctl-send = you ▶ server

trace-dir-ctl-recv = server ▶ you

trace-handshake-frame = handshake frame

trace-sealed-frame = sealed frame

trace-handshake-detail = seq { $seq } · { $bytes } · one layer only — this frame IS the key exchange, so there is no key yet to seal under. Sealing starts at seq { $first_sealed_seq }.

trace-layer0-tag = layer 0 · envelope

trace-layer0 = the only part our server reads: seq={ $seq } from={ $from } (+{ $header_bytes } B header)

trace-layer1-tag = layer 1 · what our server carries

# docs/protocol.md §6: engine frames are AEAD-sealed under the code-derived key.
trace-layer1 = ChaCha20-Poly1305 under the key from your check words — noise to our server ({ $bytes })

trace-layer2-tag = layer 2 · what their engine reads

trace-layer2 = { $phase } ({ $plain_bytes } B, − { $tag_bytes } B tag)

trace-burst-row-label = { $phase } frames

trace-burst-label = { $count } frames · { $bytes }

trace-burst-detail = { $count } frames coalesced · { $bytes } total

trace-burst-prose = Too many to read as individual rows. Every one of them has the same two layers as the rows around it: masked values and randomness inside, encrypted on the wire.

# docs/protocol.md §6: handshake reports are volunteered signal, never the code.
trace-control-note = {" — a status report to our server, never the check words"}

trace-transport-relay = In this Sounding, every message crossed our server encrypted.

trace-tally-seen-title = What our server saw

trace-tally-seen-frames = { $frames } frames of ciphertext, { $bytes }

trace-tally-seen-meta = who connected, when, each message's size, how far each comparison got, and whether your browsers reported matching check words

# docs/privacy.md §1: token hashes only.
trace-tally-seen-tokens = the access keys, stored only as hashes

trace-tally-never-title = What it can never see

# docs/privacy.md §4's claims table — the three "we cannot see" claims.
trace-tally-never-bound = your number, in any readable form

trace-tally-never-code = the check words, or the key they made

trace-tally-never-result = the answer — computed inside each browser


## privacy
## The public "what we store" page at /about/privacy — the consent screen's
## retention link lands here (docs/product.md §2.4). Every line is drawn from
## docs/privacy.md: §1's table, §3's one-liner, §4's claims discipline.

privacy-title = What we store

# docs/privacy.md §3: the public one-liner, verbatim.
privacy-one-liner = Your number leaves your device only inside an encrypted comparison that runs between your browser and theirs. Our server passes along encrypted messages it can't read, and the yes/no answer is yours: we never see it. Our records of a Sounding are deleted 30 days after it ends. What we keep for longer is on the account side: which account started each Sounding, and when.

privacy-never-title = What we never have

# docs/privacy.md §4: "we don't store your number" — stronger, nobody sends it to us.
privacy-never-bound = Your number. It leaves your device only inside the encrypted computation — never in any form we can read.

# docs/privacy.md §1: the code never travels to us in any form, not even hashed.
privacy-never-code = The check words. They never reach us in any form — not even hashed.

# docs/privacy.md §1: the result bit is never stored; the record says a Sounding completed, not what it said.
privacy-never-result = The answer. Computed inside each browser, never sent to us. Our records say a Sounding completed — never what it said.

# docs/privacy.md §1: no free-text field exists — context rides the invite's own channel.
privacy-never-context = What the deal is about. Nothing in a Sounding asks, and the invite carries none of it: you tell the other person yourself, in the message you send the link in. The one place you might tell us is a request for more credits; we keep what you write there until you delete your account.

privacy-passing-title = While a Sounding runs

# docs/privacy.md §1: protocol payloads live in relay RAM only, ≤ 1 h, never disk or logs.
privacy-passing-relay = Our server passes the encrypted messages between your browsers. It holds them in memory only, never on disk or in a log, and drops them within the hour.

# docs/privacy.md §2.6: no third-party analytics or error-reporting SDKs on session pages.
privacy-passing-no-analytics = Session pages carry no third-party analytics or error reporting.

privacy-store-title = What we do store, and for how long

# docs/privacy.md §1 session metadata row — "and that is the complete list", 30 days.
privacy-store-session = For each Sounding, our server keeps: its id and state, which side holds the ceiling, timestamps, how many attempts it took, which attempt (if any) reached the comparison's last step, so a dropped one ends instead of starting over, and the access keys, stored only as hashes. Deleted 30 days after the Sounding ends, or 7 days if it expired or was never set up. The account side, below, keeps a longer record of which account started each Sounding.

# docs/privacy.md §1 outcome row; §2.3: the transcript hash reveals nothing about inputs.
privacy-store-outcome = A record of how each Sounding ended: the outcome, how many attempts it took, whether each side confirmed it finished, and a hash of the messages (a fingerprint that reveals nothing about the numbers). Kept 30 days, to settle disputes and refunds, then deleted.

# docs/privacy.md §1 logs row: 7 days, truncated IPs; §2.1: fragments never reach us. §2.9: a failed send names a large provider, never the address.
privacy-store-logs = Operational logs, kept 7 days: connections, changes in each Sounding's state (tagged with its id), whether check words were reported as matching, errors, and our account service's lines, which carry account ids and Sounding ids together. IP addresses are shortened before they are written. A sign-in email that fails to send is logged with the recipient's mail provider when it is a large one (gmail.com, say), never the address. The check words travel in the part of the link after the #, which browsers never send, so they can't appear here; the link's access key does reach our server, and is stored only as a hash. Our host's network edge sees your full IP address before it reaches us, and we don't control what it keeps.

# The one thing the language control keeps in the browser: a preference,
# no identity, never sent.
privacy-store-browser-language = The language you pick at the top of the page, if you pick one, stays in your browser and never reaches us. Clear this site's data and it is gone.

# The second thing kept the same way: the appearance choice, stored only
# when it is not the default. Its own sentence rather than a widening of
# the one above, so that one's translations stay current. Pinned wording:
# changing it needs copy review.
privacy-store-browser-appearance = Your light or dark mode choice is kept the same way, in your browser only, if you pick one instead of leaving it to your system.

privacy-store-browser-setup = While you're setting up a Sounding, your browser keeps its details (its link and access keys, the check words, and whether you chose ceiling or floor) in this site's storage, so signing in doesn't lose them. They're deleted when setup finishes or when you discard it from the main page; if you leave setup unfinished, they stay until then. The check words in it never reach us. If you take part in a Sounding, your browser tab keeps two things for it until the tab is closed: how many times the check words failed, and whether it already sent its part of the answer, so reloading the page can't start the comparison over.

# The sign-in section: the four accounting record classes in
# docs/privacy.md §1. Rendered unconditionally — a policy page that changes with
# a build flag is one nobody can cite.
privacy-sign-in-title = If you sign in

# Only the creator has an account; a Respondent is never identified (docs/privacy.md §1 addresses row).
privacy-sign-in-only-creator = Only the person who creates a Sounding signs in. The person they invite never does: they open the link and go, and we never ask who they are.

privacy-sign-in-email = Your email address, once you send it from the sign-in box. We use it to send you sign-in links and to keep your credits with your account, and we send nothing else to it. Sign-in emails go out through Resend, the company that delivers our mail, so Resend handles your address and the link in that email. We give them to no one else.

# docs/privacy.md §1 credit-ledger row: pays-for is recorded, about/with-whom/outcome never.
privacy-sign-in-ledger = A credit ledger: one line each time credits are added to your account, and one each time a Sounding uses a credit, naming that Sounding (and the API key, if a program started it). So the ledger links your account to every Sounding it started. It never records what a Sounding was about, who else was in it, or the answer.

# docs/privacy.md §1 account-credentials row — the only expiring class.
privacy-sign-in-tokens = Sign-in links and sessions, kept only as hashes we can't reverse. A link expires in fifteen minutes and works once; a session expires in thirty days. Both are deleted on a schedule. Your browser keeps your session in this site's storage; signing out deletes it there and on our side straight away.

# docs/privacy.md §1 API keys row. Approved 2026-11-25.
privacy-sign-in-api-keys = API keys, if your account has any: the name it was given, when it was made and by whom, the last day it was used, and when it was revoked. The key itself is kept only as a hash we cannot reverse. A key does not expire; it stops working when it is revoked, and it stays on record, revoked, as long as the account does, because your ledger names the key behind each Sounding it started.

privacy-sign-in-feedback = If you ask for more credits: what you wrote, how many you asked for, and when. The person who runs Sounding reads it; that is the whole system for now.

# The one durable-until-asked class; the deletion section names the same exception.
privacy-sign-in-retention = Your account, its ledger and anything you sent us are kept as long as the account exists. To delete it, use Delete my account on the main page while signed in, or write to privacy@thesounding.site from the same address. Your email address and sign-ins are deleted at once, your API keys are revoked and their names erased, and the words of your messages are erased. The ledger stays, under an account id with no address attached, because we need a record of credits granted and used that can't be rewritten.

privacy-deletion-title = How deletion works

# docs/privacy.md §2.4–2.5: hard-deleting sweeper; encrypted backups of the
# accounting database only, each deleted after 14 days; the host's own disk
# replication named. Pinned wording (tests/pins.rs): changing it needs copy
# review.
privacy-deletion-sweeper = Deletion is a scheduled hard delete, not a hidden flag. Account records are the one thing no timer deletes: we keep them while your account exists, because they record the credits we owe you. We back up account records, encrypted, and delete each backup after 14 days, so a deleted account or an expired sign-in record is gone from every backup within 14 days. Session records are not backed up. Separately, our host copies the server's disk for durability, and we don't control how long it keeps that copy.

privacy-honesty-title = What we don't claim

# docs/privacy.md §4: "nothing is ever logged" is not claimable; this page is the exact list.
privacy-honesty-logs = We don't claim that nothing is logged: we log what the sections above describe.

# docs/privacy.md §4: detectable misbehaviour, never "we can't cheat".
privacy-honesty-cheating = We don't claim we couldn't misbehave. The comparison runs in your browsers, not on our server.


## security
## The public security-model page at /about/security — the privacy page's companion:
## design guarantees and honest limitations, from docs/protocol.md
## §3/§6/§7. Standing embargo: no "even we can't sit in the middle" claim
## anywhere before the external review (docs/protocol.md §6, §8) — the
## embargo line itself is test-pinned,
## like the vetoes (tests/vetoes.rs).

security-title = Security model

security-intro = Two browsers compare numbers using a cryptographic protocol (garbled circuits) that keeps each number private from everyone else, including us. This page says what the design guarantees, what it doesn't, and what happens when something goes wrong.

security-threat-title = Who could see what

# docs/protocol.md §3: the counterparty row — neither privacy nor correctness is claimed against modified code yet (pinned in tests/pins.rs).
security-threat-counterparty = The other person. They can stop the comparison, and the person who created the Sounding can stop it after seeing the answer, before you see it (see below). The comparison is designed so they can't learn your number or change your answer, but it isn't yet hardened against someone who changes their browser's code, so for now use it where a wrong answer, or the other person learning your number, would cost little.

# docs/protocol.md §3: our relay, honest-but-curious.
security-threat-relay-honest = Our server, even if it reads every message that passes through it. It sees sealed messages and the exchange that sealed them, so it can't learn either number or the answer; the answer is only ever computed in your browsers. It does see who connected and when, message sizes, how far each comparison got, and whether your browsers reported that the check words matched.

# docs/protocol.md §3/§6: a malicious relay trying to splice itself in as the counterparty.
security-threat-relay-malicious = Our server trying to pose as one of you to the other. To do that it would have to guess your check words, live, before either of you enters a number, one guess per try. Every try counts against ten, whether it fails visibly or just looks like a dropped connection, and after ten your browser tab stops the Sounding. Beyond that, it can only get caught or refuse to carry your messages. That assumes the page's code is the published code: our server sends you the page too, and nobody outside can check that yet.

# docs/protocol.md §3: network attacker.
security-threat-network = Someone listening on the network between your browser and our server. That connection is encrypted (TLS, as on any secure website), and the comparison's messages inside it are sealed again against reading and tampering.

# Pinned wording (tests/pins.rs): changing it needs copy review.
security-threat-address = Your network address. In a hosted Sounding everything goes through our server, so the other person never learns your address. Our server does, as any website does; the privacy page says what we keep, and for how long. A free Sounding connects your browsers directly, so there each of you gets the other's address.

# docs/protocol.md §3, docs/overview.md "Inherent limitations": repeat-query attacker.
# No rate-limit claim: relayd has none, and a joiner has no account a
# per-pair limit could key on. Pinned wording (tests/pins.rs): changing it
# needs copy review.
security-threat-repeat = Someone running Sounding after Sounding against the same person. Each yes or no is itself information: by changing their number every time, they can narrow down yours, roughly halving the range with each answer. One Sounding gives one answer. Another answer takes another Sounding: a new credit on the hosted version, a new link on the free one, and each time you have to enter your number again. If someone keeps asking for another one, ask why.

security-words-title = How your check words keep our server honest

# docs/protocol.md §6: the code/PAKE, in plain terms.
security-words-explainer = Before either of you types a number, both of you confirm the check words. Your browsers use them, without sending them, to agree on a key that only someone with the same words can make, and that key seals every message of the comparison. If the words don't match, the Sounding stops before any number is used. Suggested words are random; words you make up yourselves are only as strong as they are hard to guess.

# docs/protocol.md §6, "the honest limitation, which belongs in the product
# copy verbatim" — adapted for a reader, pinned exactly
# (tests/pins.rs). This is the embargo line: it states the
# limitation the strong claim below depends on, and goes no further.
security-honest-limitation = In the default setup the check words travel in your invite link, in the part after the #, which browsers never send to any server. That keeps them from us. It doesn't keep them from anyone who can read the message the link travelled in: a mail provider, a workspace admin, someone it was forwarded to. Only words said out loud, on a call or in person, close that gap, which is why you can leave them out of the link.

security-fairness-title = If one side leaves at the last second

# docs/protocol.md §7: PARTIAL, the evaluator asymmetry, disclosure over a false promise.
security-fairness-explainer = In a two-party computation like this one, one side always gets the answer a moment before the other, and could leave without passing it on. We can't promise a simultaneous reveal, so we tell you which side it is: the person who created the Sounding always learns first. If the connection fails before the comparison gets that far, it can start again, and you'll both be asked for your numbers again; nothing was revealed. Once it gets that far there are no more tries: if they leave without passing the answer on, you're told that they may have seen it and you haven't, and that Sounding is over.

security-claims-title = What we don't claim

# docs/privacy.md §4 / docs/protocol.md §6: the embargo, restated as a
# won’t-claim, without repeating the forbidden phrase itself.
security-claims-no-interception = That the check words are kept from everyone. In the default setup they're kept from us (above), not from anyone who can already read the message your invite link travelled in; only words said out loud close that gap.

# docs/protocol.md §7: no false promise of fairness.
security-claims-no-simultaneous = A simultaneous reveal. One side learns first (see "If one side leaves at the last second" above); we tell you which side instead of pretending otherwise.

# docs/privacy.md §4: detectable misbehaviour, not a promise we can never misbehave.
security-claims-detectable-not-guaranteed = That we couldn't misbehave. At the end of each Sounding both browsers show a result fingerprint; if the words on the two screens don't match, don't rely on the answer.


## howPage
## The "How it works" page (web/how/): its shell, the walk's controls, and
## what the overview and the detailed walk share. The page is plain files
## with no wasm: the emit bin also writes the how-* entries to
## web/how/copy.en.js, which the page reads (the copy crate's currency test
## keeps it current). The walks are illustrations: what they show of the
## protocol is drawn from docs/architecture.md §1, docs/protocol.md §4, §6
## and §7, docs/product.md §2 and docs/free-tier.md; the names, words and
## numbers in them are made up, and the page says so (how-page-examples).

how-page-title = How it works

how-page-lede = Two people each type a number. Their browsers work out together whether a deal is possible, and neither person sees the other's number.

how-page-view-label = View

how-page-view-overview = Overview

how-page-view-detailed = Detailed

how-page-version-label = Version

how-page-version-hosted = Hosted

how-page-version-free = Free

how-page-legend-label = Legend

how-page-legend-clear = a request the server reads (over HTTPS)

how-page-legend-note = a note to the server, nothing secret

how-page-legend-opaque = handshake values, useless without the words

how-page-legend-sealed = a locked message: only the two browsers can open it

how-page-legend-bit = a real bit (1, 0)

how-page-legend-masked = a masked bit

how-page-reduced-motion = Your device asks for reduced motion, so nothing animates: Play and Next show each step's end state.

how-page-examples = The names, words and numbers here are examples. The order of events, and who sees what, are real.

how-page-press-play = Press Play, or pick a step.

how-page-restart = Restart

how-page-restart-hint = Start again from the first step

how-page-back = Back

how-page-back-hint = Previous step

how-page-play = Play

how-page-pause = Pause

how-page-replay = Replay

how-page-play-hint = Play or pause

how-page-next = Next

how-page-next-hint = Next step

how-page-speed = Speed

how-page-step-of = step { $step } of { $count }

how-page-app-loaded = app loaded

how-page-answer-yes = Yes: a deal is possible.

how-page-part-connecting = Connecting

how-page-part-comparing = Comparing

## howOverview
## The overview: four plain steps per part, no protocol names, for
## someone who wants the shape rather than the mechanism. Its claims stay
## inside the detailed walk's: the check-words line is the create form's
## own claim (create-form-code-hint-linked), never a claim that nobody
## can be in between (tests/vetoes.rs).

how-overview-hosted-label = Two people getting connected through our server, then comparing numbers

how-overview-free-label = Two people getting introduced and connected directly, then comparing numbers

how-overview-hosted-intro = How a Sounding works from start to finish: getting connected, then comparing the numbers.

how-overview-free-intro = How a Sounding works from start to finish on the free version: getting connected, then comparing the numbers.

how-overview-part-connecting = Getting connected

how-overview-part-comparing = Comparing the numbers

how-overview-box-you = You

how-overview-box-them = The other person

how-overview-box-server = Our server

how-overview-box-server-sub = thesounding.site

how-overview-box-services = Public services

how-overview-box-services-sub = the app, introductions

how-overview-wire-link = a text, an email, a chat…

how-overview-wire-direct = direct connection

how-overview-make-title = Make a link

how-overview-make-text-hosted = Your browser downloads the Sounding app from our server. The app does the comparing, right there on your device. You say which side you're on, buying or selling, and our server gives you a link for this one Sounding.

how-overview-make-text-free = Your browser downloads the Sounding app from free public services. The app does the comparing, right there on your device. You say which side you're on, buying or selling, and your browser makes the link itself, then checks in with the services that will introduce the two browsers in a moment.

how-overview-pkt-get-app = get the app

how-overview-pkt-app = app

how-overview-pkt-make-link = make a link

how-overview-pkt-link = link

how-overview-pkt-checking-in = checking in

how-overview-link-ready = Link ready to send

how-overview-send-title = Send it your way

how-overview-send-text = Send the link however you already talk to them: a text, an email, a chat. It holds what their browser needs to join, and a short phrase of check words. Opening it downloads the same app to their browser, from the same place.

how-overview-opened = Opened the link

how-overview-meet-title = Meet at our server

how-overview-meet-text = Both browsers connect to our server, which passes messages between them. Everything it passes is locked, and only your two browsers have the key.

how-overview-introduced-title = Get introduced

how-overview-introduced-text = The public services pass a few locked messages so the two browsers can find each other. Then they connect directly, and the services are out of the picture.

how-overview-introduced-address = Connecting directly means each browser learns the other's internet address. The hosted version passes everything through our server instead.

how-overview-pkt-hello = hello

how-overview-pkt-here = here I am

how-overview-passing = Passing messages

how-overview-connected = Connected

how-overview-connected-directly = Connected directly

how-overview-words-title = Check the words

# The claim is the create form's (create-form-code-hint-linked): matching
# words say who you're connected to by what they hold, nothing more.
how-overview-words-text = Both screens show the same check words. Your browsers confirm they hold the same words without ever sending them. Matching words mean you're connected to whoever has the same words.

how-overview-same-words = ✓ Same words

how-overview-ready-title = Ready to compare

how-overview-ready-text = You're connected, and the link has done its job. Now the numbers.

how-overview-aside-title = The public services step aside

how-overview-aside-text = You're connected directly, so the public services have done their job and step out of the picture. Now the numbers.

how-overview-numbers-title = Type your numbers

how-overview-numbers-text = Each of you types a number: the most you'd pay, or the least you'd accept. It never leaves your device in readable form.

how-overview-stays = only scrambled pieces leave

how-overview-pieces-title = Trade scrambled pieces

how-overview-pieces-text-hosted = Your browsers turn the numbers into scrambled pieces and trade them. A piece on its own means nothing, to the other browser and to anyone else, our server included.

how-overview-pieces-text-free = Your browsers turn the numbers into scrambled pieces and trade them. A piece on its own means nothing, to the other browser and to anyone else.

how-overview-their-pieces = Their pieces: { $pieces }

how-overview-work-title = Work it out together

how-overview-work-text = Following the same public recipe, the two browsers combine the pieces to answer one question: is the most one side would pay at least the least the other would accept?

how-overview-work-unscrambled = Neither browser ever unscrambles the other's number.

how-overview-working = Working it out

how-overview-answer-title = See the answer

how-overview-answer-text = You both see the answer, and only the answer: not the other number, and not how far apart you are.

how-overview-answer-server = Our server passed the messages along and never saw either number or the answer.

how-overview-saw-neither = Saw neither number

## howDetailed
## The detailed walk: every message, and who can read it. On hosted, the
## two services are one site to a browser and two compartments inside it,
## named as the site's own copy names them: the account side and the
## Soundings service, "the relay" after its first mention (privacy.*,
## security.*). The account side's separation is docs/architecture.md §1;
## the handshake and its guess budget docs/protocol.md §6; the release and
## the partial outcome §7; the free tier's pairing docs/free-tier.md. The
## frame meter's totals are docs/protocol.md §4's measurements.

how-detailed-hosted-label = A hosted Sounding from start to finish: connecting through the relay, then comparing

how-detailed-free-label = A free Sounding from start to finish: introduced, connected directly, then comparing

how-detailed-hosted-intro = A hosted Sounding from start to finish: how the two browsers connect through our server, then how they compare their numbers.

how-detailed-free-intro = A free Sounding from start to finish: public services introduce the two browsers, which connect directly and then compare their numbers. We run no server for it.

how-detailed-box-initiator = Initiator's browser

how-detailed-box-respondent = Respondent's browser

how-detailed-box-joiner = Joiner's browser

how-detailed-box-site = thesounding.site

how-detailed-box-soundings = Soundings

how-detailed-box-soundings-sub = relayd

how-detailed-box-accounts = accounts

how-detailed-box-accounts-sub = accountingd

how-detailed-box-map = tailcat.dev

how-detailed-box-map-sub = the DERP map

how-detailed-box-derp = DERP

how-detailed-box-stun = STUN

how-detailed-box-stun-sub = { $provider }: their pick

how-detailed-box-page-host = page host

how-detailed-box-page-host-sub = any static host

how-detailed-wire-https = HTTPS

how-detailed-wire-websocket = WebSocket

how-detailed-wire-own-channel = the Initiator's own channel: chat, email, text

how-detailed-wire-direct = direct data channel (WebRTC)

how-detailed-role-ceiling = Role: I have a ceiling

how-detailed-no-link = No link yet

how-detailed-check-words = Check words: { $words }

how-detailed-pkt-page = page + WebAssembly

how-detailed-make-title = Make the Sounding

how-detailed-make-text-download = The Initiator's browser loads the page from thesounding.site, along with the WebAssembly that will do the comparing. That download is the code to check: it comes from the same site that runs the Soundings service (the relay).

how-detailed-make-text-create = The Initiator picks a role and presses the button. Their browser asks the relay to create a Sounding and gets back a link and a creator key. The new Sounding is a draft: inert until it is paid for. The check words are made in the Initiator's own browser, and no server ever sees them.

how-detailed-pkt-get-root = GET /

how-detailed-pkt-create = create

how-detailed-relay-draft = Sounding { $id }: draft

how-detailed-pkt-link = link + creator key

how-detailed-link = Link: /s/{ $id }#…

how-detailed-pay-title = Pay for it

how-detailed-pay-text-one-site = To a browser, the account side and the relay are one site, thesounding.site. Inside, they are separate services with separate databases that cannot read each other.

how-detailed-pay-text-settle = The Initiator's account spends one credit. The account side then tells the relay that Sounding { $id } is paid, and that id is the only thing that crosses between them. The relay never learns who paid.

how-detailed-pay-text-respondent = The Respondent never touches the account side.

how-detailed-pkt-spend = spend 1 credit

how-detailed-ledger = Credit ledger: −1

how-detailed-pkt-settle = settle { $id }

how-detailed-relay-paid = Sounding { $id }: paid

how-detailed-send-title = Send the link

how-detailed-send-text-fragment = The Initiator sends the link however they like. The part after # carries the Respondent's join secret and the check words.

how-detailed-send-text-open = Opening the link, the Respondent's browser asks thesounding.site for /s/{ $id } and gets the same page and WebAssembly. The part after # stays in the browser: browsers never send it to any server. Before anything runs, the Respondent sees their role and what will and won't be revealed.

how-detailed-pkt-invite = /s/{ $id }#secret.words

how-detailed-opened = Opened /s/{ $id }

how-detailed-pkt-get-join = GET /s/{ $id }

how-detailed-fragment = #join secret, check words

how-detailed-role-floor = Your role: you have a floor

how-detailed-join-title = Both connect

how-detailed-join-text = Both browsers open a WebSocket to the relay, each with its own token: the Initiator's creator key, the Respondent's join secret. The relay puts them in one room and forwards whatever one sends to the other.

how-detailed-pkt-join-creator = join: creator key

how-detailed-initiator-here = Initiator: here

how-detailed-waiting = Waiting for the other person

how-detailed-pkt-join-secret = join: join secret

how-detailed-respondent-here = Respondent: here

how-detailed-both-here = Both here

how-detailed-words-title = Check the words

how-detailed-words-text-handshake = Each browser runs a password handshake (SPAKE2) with the check words as the password, then proves it got the same key. The words themselves never go over the wire.

# docs/protocol.md §6: the budget is per Sounding, held in the browser.
how-detailed-words-text-guess = Wrong words fail right here, before anyone is asked for a number. A relay trying to sit in the middle would have to guess the words, one guess per handshake, and the page locks after 10 handshakes that did not confirm.

how-detailed-checking = Checking the words…

how-detailed-pkt-spake = SPAKE2

how-detailed-pkt-key-check = key check

how-detailed-sees-opaque = Sees: 4 opaque frames

how-detailed-confirmed = ✓ Check words confirmed

how-detailed-seal-title = Seal the channel

how-detailed-seal-text-check = The handshake's key now seals every frame end to end. The first sealed frame each way is a fingerprint of the comparison circuit, so both sides know they will run the same function.

how-detailed-seal-text-relay = The relay stores and forwards. It can't read the frames, and a reordered or replayed frame is caught. Next: the numbers.

how-detailed-pkt-circuit-check = circuit check

how-detailed-sees-ciphertext = Sees: ciphertext only

how-detailed-sealed = Sealed end to end

how-detailed-aside-hosted-title = The account side steps aside

how-detailed-aside-hosted-text = The connection is ready. The account side's part ended with the payment, and the link has done its job, so both step out of the picture: thesounding.site is now just the relay.

how-detailed-aside-hosted-relay = From here on it's the two browsers and the relay, which forwards sealed frames it can't read.

how-detailed-form-title = Fill in the form

how-detailed-form-text-download = The Initiator's browser loads the free page and its WebAssembly, the code that will do the comparing, from wherever the page is hosted. Like any website, the host sees the address that asked.

how-detailed-form-text-options = The Initiator picks a role and the check words, and, under "More options", who introduces the browsers and which STUN server their own browser asks. The defaults are Tailscale's public DERP servers and Cloudflare's STUN. Apart from loading the page, nothing has left the browser yet.

how-detailed-pkt-get-page = GET the page

how-detailed-saw-address = Saw their address

how-detailed-introducer-tailscale = Introducer: Tailscale's DERP

how-detailed-stun = STUN: { $provider }

how-detailed-pick-title = Pick an introducer

how-detailed-pick-text-open = The Initiator presses Share my address and make the link. The page draws a random token, fetches the DERP map, and opens a WebSocket to a server in every region at once. It keeps the first to open and closes the rest. Every server it opened has seen the Initiator's address, not only the one it kept.

how-detailed-pick-text-login = It logs in to the kept server under a key derived from the token. DERP routes packets by key and stores nothing.

how-detailed-pkt-map-request = derpmap.json

how-detailed-pkt-map = map

how-detailed-pkt-open = open

how-detailed-kept = Kept

how-detailed-closed = Closed

how-detailed-pkt-login = login: key from token

how-detailed-free-link = Link: { $link }

how-detailed-free-send-text-link = The link names the DERP server, the token and the check words, all after the #, which browsers never send to a server. Anyone holding the link holds the token, so the page asks people to send it the way they would send anything private.

how-detailed-free-send-text-open = Opening the link loads the same page and WebAssembly from the page host; the part after # stays in the browser. The joiner's page reads the link and shows what pressing will share, and with which DERP server. Under "More options" the joiner picks their own STUN server. Apart from loading the page, nothing has left the joiner's browser.

how-detailed-opened-link = Opened the link

how-detailed-saw-both = Saw both addresses

how-detailed-free-fragment = #host/token.check words

how-detailed-introducer = Introducer: { $host }

how-detailed-nothing-shared = Nothing shared yet

how-detailed-hello-title = The joiner says hello

how-detailed-hello-text-press = The joiner presses Share my address and connect. Their page opens the one DERP server the link names, under a random key it throws away afterwards, and sends a sealed hello, repeated every 3 seconds until an offer comes back.

how-detailed-hello-text-sealed = The hello, the offer and the answer are sealed with a key derived from the token. The DERP server sees two addresses, two keys, the sizes and timing of three messages, and the app name. None of the content.

how-detailed-pressed = Pressed: share my address

how-detailed-saying-hello = Saying hello every 3 s

how-detailed-pkt-hello = hello

how-detailed-sees-sizes = Sees sizes

how-detailed-theyre-here = They're here. Connecting…

how-detailed-offer-title = Offer and answer

how-detailed-offer-text-build = Only now does the Initiator build its peer connection. Its browser asks its STUN server for its public address, gathers its network addresses, and sends them in one sealed offer, with its role and the free protocol version. The joiner does the same on receiving the offer and sends back a sealed answer.

how-detailed-offer-text-stun = A STUN server sees only the address of the browser that asks, which is why each person picks their own. The offer and the answer carry each browser's address to the other.

how-detailed-pkt-my-address = my address?

how-detailed-pkt-address = address

how-detailed-gathered = Addresses gathered

how-detailed-pkt-offer = offer

how-detailed-got-offer = Got the offer

how-detailed-pkt-answer = answer

how-detailed-direct-title = Connect directly

how-detailed-direct-text-open = The data channel opens straight between the two browsers, and both close their DERP socket. The introducer is gone, and no server of ours was ever involved.

how-detailed-direct-text-trade = Each browser now has the other's network address. That is what "Share my address" meant, and it is the trade the free tier makes: the hosted service relays every Sounding so neither side learns the other's address.

how-detailed-connected-directly = ✓ Connected directly

how-detailed-has-joiner-address = Has the joiner's address

how-detailed-has-initiator-address = Has the Initiator's address

how-detailed-free-seal-title = Check the words and seal

how-detailed-free-seal-text-same = From here the cryptography is the same as on hosted, over a different pipe: the SPAKE2 handshake on the check words, the key check, then the circuit check as the first sealed frame. The words never cross the wire, and wrong words stop everything before anyone is asked for a number.

how-detailed-free-seal-text-lockout = With no relay to keep count, the joiner's own browser caps the attempts while the page stays open. Next: the numbers, over the direct channel.

how-detailed-aside-free-title = The introducers step aside

how-detailed-aside-free-text = The connection is ready. The DERP server was closed the moment the channel opened, and the page host, the DERP map and the STUN servers were each asked once, so they all step out of the picture.

how-detailed-aside-free-alone = From here on it's just the two browsers.

how-detailed-relay-running = Sounding { $id }: running

how-detailed-meter-relay = forwarded: ≈ { $frames } frames, { $kilobytes } KB

how-detailed-meter-direct = on the wire: ≈ { $frames } frames, { $kilobytes } KB

how-detailed-numbers-title = Each enters a number

how-detailed-numbers-text = Each person types a number into their own browser. It never leaves the device as a number: only masked bits cross, and they look like coin flips. The browser turns it into 32 bits, drawn here lowest bit first.

how-detailed-your-ceiling = Your ceiling: { $number }

how-detailed-your-floor = Your floor: { $number }

how-detailed-random-title = Make shared randomness

how-detailed-random-text = Before any number is used, the two browsers make correlated randomness together: a random mask for every wire of the circuit, with MACs meant to catch either side tampering with it. There is no trusted dealer, not us and not anyone else. This is the chattiest part, about 35 round trips.

how-detailed-random-text-garble-hosted = The Respondent also garbles the circuit's 32 AND gates and sends the tables. None of this depends on the numbers.

how-detailed-random-text-garble-free = The joiner also garbles the circuit's 32 AND gates and sends the tables. None of this depends on the numbers.

how-detailed-pkt-tables = garbled AND tables

how-detailed-masks-ready = Masks and MACs: ready

how-detailed-mask-title = Mask the bits

how-detailed-mask-text-hosted = Each browser XORs every bit of its number with a mask only it can remove: Λ = x ⊕ λ. What crosses looks like coin flips, to the other browser and to the relay.

how-detailed-mask-text-free = Each browser XORs every bit of its number with a mask only it can remove: Λ = x ⊕ λ. What crosses looks like coin flips, to the other browser and to anyone watching the wire.

how-detailed-mask-simplified = Simplified: the real exchange also hands the Initiator, who evaluates, a key for each masked bit.

how-detailed-pkt-masked = masked bits

how-detailed-their-bits = Their bits, masked:

how-detailed-evaluate-title = Evaluate the circuit

how-detailed-evaluate-text-chain = The comparison is a chain of 32 AND gates, one per bit, lowest bit first. The carry that comes out of the top is the answer, and a tie counts as a deal.

how-detailed-evaluate-text-local = The Initiator evaluates the garbled gates on its own, with no network traffic at all. At each gate it holds a masked value and a key that mean nothing by themselves.

how-detailed-carry-chain = Carry chain, 32 AND gates:

how-detailed-garbled = Garbled the gates.

how-detailed-initiator-evaluates = The Initiator evaluates them.

how-detailed-open-title = Open the answer

how-detailed-open-text-hosted = The Respondent tells the relay it is about to release, then sends the shares that let the Initiator unmask the output wire. The Initiator sees the answer and sends back the one mask the Respondent needs.

# docs/protocol.md §7: the release on record, and what PARTIAL tells the
# Respondent.
how-detailed-open-text-partial = The Initiator always sees the answer first. If they vanish now, the relay has the release on record: the Sounding ends partial, and the Respondent is told exactly what the other side may have learned.

how-detailed-open-text-free = The joiner sends the shares that let the Initiator unmask the output wire. The Initiator sees the answer and sends back the one mask the joiner needs.

how-detailed-open-text-release = The Initiator always sees the answer first. With no relay to keep a record, the joiner's own browser refuses to run that Sounding again once it has released.

how-detailed-pkt-releasing = releasing

how-detailed-release-on-record = Release on record

how-detailed-pkt-shares = output shares

how-detailed-pkt-mask = output mask

how-detailed-fingerprint-title = Compare fingerprints

how-detailed-fingerprint-text = Both screens show four words made from the whole exchange. If they match, both people saw the same comparison.

how-detailed-fingerprint-text-ack = Each browser acknowledges the result to the relay, signed with its own token, and the Sounding is complete.

how-detailed-fingerprint-text-relay = What the relay saw: about 75 sealed frames, about 182 KB. Never a number, never the answer.

how-detailed-fingerprint-text-direct = No server carried any of these frames.

how-detailed-fingerprint = Fingerprint: { $words }

how-detailed-pkt-ack = ack

how-detailed-relay-completed = Sounding { $id }: completed

how-detailed-never-saw = Never saw a number

## format
## Display formatting's language half.
## app/src/format.rs keeps the logic — which duration band, where the
## digit groups fall — and takes the words from here. The countdown names
## its unit at every band because the colon forms misread ("57:07" scans
## as 57 hours); the zero-padded fields arrive pre-padded as strings,
## since padding is formatting, not language.

format-countdown-days = { $days }d { $hours }h

format-countdown-hours = { $hours }h { $minutes }m

format-countdown-minutes = { $minutes } min

format-countdown-seconds = { $seconds } s

# The byte bands the trace drawer reads sizes in (app/src/format.rs
# fmt_bytes keeps the band logic — under a thousand, whole kilobytes,
# megabytes to one decimal — and takes the unit from here). The number
# arrives already grouped or rounded, as a string.
format-bytes = { $bytes } B

format-kilobytes = { $bytes } KB

format-megabytes = { $bytes } MB

# The separator between items set on one line — the check words, and the
# policy links under a screen. Its spaces are part of it, hence the
# string literal.
format-list-separator = {" · "}


## shell
## The HTML shells' titles: app/index.html,
## app/join.html, pages/index.html, and the security swap in
## nix/pages-dist.nix. The browser reads them before any wasm runs, so the
## shells author them too — tests/shells.rs pins each file to its entry.

shell-app-title = Sounding: find out if a deal is possible

shell-join-title = Join a Sounding

shell-privacy-title = What we store

shell-security-title = Security model


## locale
## The language control at the top of the page: its accessible
## name. The locales' own names are not here by design — each is written in
## its own language whatever the page speaks (Locale::native_name in
## src/lib.rs).

locale-switch-label = Language

# The mark beside an offered-but-unreviewed locale's name in the control:
# rendered in that locale's own language, like the name, whatever the
# page speaks. Pinned.
locale-unreviewed-mark = unreviewed

# The caveat with the reader: one line under the control while the page
# speaks a catalog no reviewer who reads the language has signed off. Names
# English as what we mean where the two differ. Pinned (tests/pins.rs).
locale-unreviewed-notice = This translation is automatic and has not yet been checked by someone who reads the language. Where it differs from the English, the English is what we mean.

# Why the control is disabled while a Sounding is in flight: switching
# reloads the page, and a reload on
# the link page or in the session would lose the invite or abandon the
# run. The control's title while it is held.
locale-switch-locked = Finish this Sounding first: changing the language reloads the page


## theme
## The appearance control beside the language one at the top of the page:
## three states (pinned wording: changing them needs copy review), and the system's own
## preference is the default — the state a person has to be able to get
## back to, which is why it is named rather than implied by "neither".

theme-label = Appearance

# The default: whatever the browser reports the system is set to. Named
# for what it does, not for the machinery behind it.
theme-auto = Auto

theme-light = Light

theme-dark = Dark


## footer
## The links at the foot of every Sounding site — the product and its How
## it works page, the free version, the pricing demo, the blog and the
## source — and the AI:X badge
## (0rwx.com). The blog and the demo paste the English render
## (web-rs/prefs/footer.html), so these say the same on all four.

# The name a screen reader gives the row of links.
footer-label = Sounding sites

# thesounding.site, the hub. The product's name, untranslated.
footer-home = Sounding

# thesounding.site/about/how, the animated walk through a Sounding: the
# page's own title (how-page-title).
footer-how = How it works

# free.thesounding.site.
footer-free = Free version

# pricing.thesounding.site, the house price probe.
footer-pricing = Pricing demo

# blog.thesounding.site.
footer-blog = Blog

# The source repository.
footer-source = Source

# The third-party notices the bundles ship (web/THIRD-PARTY.md, served as
# about/third-party.txt).
footer-licenses = Licenses

# The badge's title: what AI:X means for this site (0rwx.com defines the levels).
footer-ai-badge = AI:X: written with Claude Code; I review it, but haven't read every line.


## free
## The free tier's page (docs/free-tier.md). The address disclosures
## are pinned wording (tests/pins.rs: changing them needs copy review),
## and they rest on one rule: the button is the consent, and nothing
## leaves the joiner's browser before it. Run screens reuse paid's strings.
free-create-title = Start a free Sounding

free-create-disclosure = A free Sounding connects your browser directly to theirs. To do that, the person you invite gets your IP address, which can show roughly where you are and who your internet provider is, and may get your local network address. Your address goes to whoever opens the link first and presses the button, who may not be the person you meant if the link is passed on. The servers that introduce your browsers and tell yours its public address see your IP address too, and so does the site the default server list comes from (tailcat.dev).

free-create-submit = Share my address and make the link

free-create-paid = Want to keep your address from them? In a hosted Sounding, on thesounding.site, neither of you sees the other's address.

# The create form's choice of who introduces the two browsers.
free-create-servers-legend = Who introduces your browsers (a DERP server; keep the default unless you run your own)

free-create-servers-public = Tailscale's public DERP servers, listed at tailcat.dev (default)

free-create-servers-map = The DERP servers listed in a map at this web address

free-create-servers-host = One DERP server, at this host name

# The STUN server choice, on the create form and the joiner's screen alike.
free-create-stun-legend = Who tells your browser its public address (a STUN server)

free-create-stun-cloudflare = Cloudflare's STUN server

free-create-stun-nextcloud = Nextcloud's STUN server

free-create-stun-stunprotocol = The STUN server at stunprotocol.org

free-link-title = Send this link

free-link-hint = The first person to open it joins, so send it only to the person you mean, the way you'd send anything private. Keep this tab open until you're done.

free-waiting-for-joiner = Waiting for them to open the link…

free-joiner-arrived = They're here. Connecting…

free-disclosure-title = Before you connect

free-disclosure-body = This is a free Sounding: your browser connects directly to theirs. If you continue, the person who sent this link gets your IP address, which can show roughly where you are and who your internet provider is, and may get your local network address. If the link was passed on, someone else who has it could get your address instead. The server that introduces your browsers and the STUN server you pick see your IP address too. None of that has happened yet.

free-disclosure-submit = Share my address and connect

free-disclosure-paid = Rather not? Ask them for a hosted Sounding instead: there, neither of you sees the other's address.

# The server this link names, shown before the press.
free-disclosure-server = The server this link uses to introduce your browsers: { $host }

free-connecting = Connecting to them…

free-still-waiting = Still waiting. If they closed their tab, or someone else opened this link first, it won't connect. Ask them for a new one.

free-result-retention = Computed in your two browsers. We keep no record of it, and the answer went nowhere else; the servers that introduced you saw your IP addresses and that two browsers met.

free-no-path-title = Your browsers couldn't reach each other

free-no-path-hint = Some networks block direct connections between browsers, and a free Sounding has no fallback. A hosted Sounding runs through our server, so it works where this can't.

free-no-relay-title = Couldn't reach the servers that introduce your browsers

free-no-relay-hint = Try again in a moment. A hosted Sounding doesn't depend on them.

free-left-title = They ended the Sounding

free-left-hint = No numbers were compared. Start a new one to try again.

free-dropped-title = The connection dropped

free-dropped-hint = No numbers were compared. A free link works only once, so start a new one to try again.

free-ended-comparing-title = The connection ended during the comparison

free-ended-comparing-hint-creator = The connection ended before the comparison finished, so no answer was produced on either side. Your number was not revealed.

free-privacy-title = What a free Sounding shares

free-privacy-one-liner = Your number stays secret, as in a hosted Sounding. Your address doesn't: that's the trade a free Sounding makes.

free-privacy-other-party = The other person gets: your IP address, and your local network address if your browser exposes it, once you press the button that says so.

# The DERP server's line, and the traffic view's server wording below.
free-privacy-relays = The DERP servers that introduce your browsers get: your IP address, and that two browsers met, without knowing whose. The person who makes the link connects to one server in each region on the list and keeps the first that answers, so each of those sees their address; the person who opens the link connects only to the one named in it. The list comes from tailcat.dev, unless the person who made the link typed another address, and that host sees their IP address too.

free-privacy-stun = The STUN server you choose gets: your IP address. Unless you pick another, it is Cloudflare's.

free-privacy-host = The host of this page (GitHub Pages) gets: your IP address and that the page was fetched; assume it keeps a log of both. Never the part of the link after the #.

free-privacy-forwarded = Anyone you or they forward the link to, and any chat app that carries it, can read the link's connection key and its check words, if it has them. Send it the way you'd send anything private.

free-privacy-no-server = We run no server for a free Sounding and keep no record of it. The answer is computed in the two browsers and stays there.

free-privacy-repeat = Each free Sounding gives one yes or no. Someone who keeps sending you new links, changing their number each time, can narrow yours down; if you're asked to do it again, ask why.

# The free security-model page (about/security/), the free privacy page's
# companion; its entries are drawn from docs/free-tier.md. It reuses the hosted page's entries where they hold for free
# too (security-threat-counterparty, -address, -repeat, -words-explainer,
# the fairness and claims titles, -claims-no-simultaneous); these are the
# places the free tier differs: no server of ours, DERP introduces the
# browsers, no reconnect.
free-security-title = Security model

free-security-intro = A free Sounding runs the same comparison as a hosted one: your browsers compare the two numbers using a cryptographic protocol (garbled circuits) that keeps each number private from everyone else. What differs is the path: your browsers connect to each other directly, and we run no server for it. This page says what the design guarantees, what it doesn't, and what happens when something goes wrong.

# docs/free-tier.md "Signaling: DERP": three sealed messages, keyed by the token.
free-security-threat-introducers = The servers that introduce your browsers (DERP servers). They carry three short messages, sealed with a key that comes from your link, so they see your IP address, when you connected and how much was sent, but not what the messages say. Anyone who has the link has that key too, which is one more reason to send it privately.

# WebRTC data channels are always encrypted (DTLS); the engine's frames are sealed inside, as on paid.
free-security-threat-network = Someone listening on the network between your two browsers. The direct connection is encrypted, and the comparison's messages inside it are sealed again against reading and tampering.

free-security-words-title = How your check words protect the connection

# The hosted page's security-honest-limitation, for a link with no server
# of ours behind it; plus docs/free-tier.md's "the first joiner wins".
free-security-honest-limitation = By default the check words travel in your invite link, in the part after the #, which browsers never send to any server, including the one this page came from. That doesn't keep them from anyone who can read the message the link travelled in: a mail provider, a workspace admin, someone it was forwarded to. The first person to open the link is the one connected. Only words said out loud, on a call or in person, close that gap, which is why you can leave them out of the link.

# docs/protocol.md §7 as on the hosted page, with free's own ending:
# docs/free-tier.md "Over the data channel": no reconnect, no rerun.
free-security-fairness-explainer = In a two-party computation like this one, one side always gets the answer a moment before the other, and could leave without passing it on. We can't promise a simultaneous reveal, so we tell you which side it is: the person who created the Sounding always learns first. If they leave without passing the answer on, you're told that they may have seen it and you haven't. A free Sounding doesn't reconnect: if the connection drops, start again with a new link.

free-security-claims-no-interception = That the check words are kept from everyone. In the default setup they're kept from the servers, not from anyone who can already read the message your invite link travelled in; only words said out loud close that gap.

# docs/free-tier.md: the session fingerprint is the cross-check.
free-security-claims-fingerprint = That the two of you saw the same exchange without checking. At the end of each Sounding both browsers show a result fingerprint; if the words on the two screens don't match, don't rely on the answer.


## freeTrace
## The free page's traffic view (docs/free-tier.md "The traffic view"),
## parts of it pinned in tests/pins.rs: changing them needs copy review. The
## drawer's other strings are paid's `trace-*`, unchanged. The STUN lines
## keep "asked" (the deployment's list) apart from "answered" (what the
## browser's stats name), which can be fewer.
free-trace-transport = In this Sounding, every message went straight between your two browsers, encrypted.

free-trace-dir-ctl-send = you ▶ them

free-trace-dir-ctl-recv = them ▶ you

free-trace-control-note = {" — a control message, never the check words"}

free-trace-layer0 = message number, read first by each browser: seq={ $seq } from={ $from } (+{ $header_bytes } B header)

free-trace-layer1-tag = layer 1 · what crosses the connection

free-trace-layer1 = ChaCha20-Poly1305 under the key from your check words — noise to anyone watching the connection ({ $bytes })

free-trace-tally-seen-title = What the connection carried

free-trace-tally-seen-frames = { $frames } frames of ciphertext, { $bytes }, sealed again by the browsers' own connection encryption

free-trace-tally-never-title = What it can never show

free-trace-report-heading = How your browsers met

free-trace-relays-heading = DERP servers

free-trace-relay-connecting = connecting

free-trace-relay-connected = connected

free-trace-relay-refused = refused

free-trace-relay-closed = closed

free-trace-introductions-heading = Introductions

free-trace-message-hello = hello

free-trace-message-offer = offer

free-trace-message-answer = answer

free-trace-flow-sent = you ▶ server

free-trace-flow-received = server ▶ you

free-trace-sealed = sealed, { $bytes } · ×{ $count }

free-trace-addresses-heading = Addresses you shared

free-trace-address-row = { $address } · { $kind }

free-trace-candidate-host = this device on its network

free-trace-candidate-srflx = your public address

free-trace-candidate-prflx = an address they saw you from

free-trace-candidate-hidden = a random name your browser used to hide its local address

free-trace-their-candidate-host = their device on its network

free-trace-their-candidate-srflx = their public address

free-trace-their-candidate-prflx = an address you saw them from

free-trace-offered-heading = What they offered

free-trace-offered-row = { $kind }, { $family }

free-trace-family-ipv4 = IPv4

free-trace-family-ipv6 = IPv6

free-trace-not-reported = not reported

free-trace-stun-heading = STUN servers

free-trace-stun-asked = Asked (each may see your address): { $servers }

free-trace-stun-answered = Answered, as this browser reports it: { $servers }

free-trace-not-reported-by-browser = not reported by this browser

free-trace-not-connected-yet = not connected yet

free-trace-path-heading = The connection in use

free-trace-path = you: { $ours } · them: { $theirs } · { $family } · { $protocol }

free-trace-copy = Copy this report (no addresses)

free-trace-copied = Copied

free-trace-privacy-servers = The servers this page uses

free-trace-privacy-derpmap = The list of DERP servers offered by default
