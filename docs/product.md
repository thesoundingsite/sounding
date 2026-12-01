# Product: who it is for, the flow, the lifecycle, the edge cases

What a Sounding looks like from the two people running one. The terms
(Sounding, Initiator, Respondent, Bound, Result bit, Outcome) are defined in
[overview.md](overview.md); the cryptography behind each step is
[protocol.md](protocol.md); what is stored, and for how long, is
[privacy.md](privacy.md).

## 1. Who it is for

- **A candidate** in early interviews who wants to know whether an employer
  can meet their floor, without anchoring low or scaring them off by
  anchoring high. Privacy-minded, moderately technical, uses it once.
  Usually the Respondent (the recruiter starts it), sometimes the Initiator.
- **A recruiter or hiring manager** who wants to stop spending interview
  loops on candidates they cannot afford, without disclosing the ceiling
  approved for the role. The natural Initiator, and a repeat one.
- **A freelancer and a client** pricing a project. The same shape.

## 2. The flow

```
Initiator                         Service                        Respondent
   |-- create Sounding ------------->|
   |   (role: ceiling or floor,      |
   |    expiry)                      |
   |<-- Sounding link + creator key--|
   |    (DRAFT: inert until it is    |
   |     paid for)                   |
   |-- send link (their own channel) ----------------------------->|
   |                                 |<-- open link, see terms ----|
   |<== both browsers connect to the relay; the wasm loads ======> |
   |                                                               |
   |  --- Step 1: Before you begin -------------------------------  |
   |   both see the same check words in an editable box: from the  |
   |   link by default, or typed after being spoken. Each confirms.|
   |<== handshake over the check words (no Bound involved) =====>  |
   |         BOTH see: check words confirmed                       |
   |                                                               |
   |  --- Step 2: Your number ------------------------------------  |
   |-- enter Bound locally           |            enter Bound locally
   |<== two-party computation via the relay (opaque frames) ====>  |
   |<-- result bit + ack             |            result bit + ack-|
   |         BOTH see: "Deal possible" / "No deal in range"        |
   |                                 |-- outcome recorded; session |
   |                                 |   records scheduled for     |
   |                                 |   deletion (privacy.md)     |
```

What each step must get right:

1. **Creation is short.** The Initiator picks a role (*I have a ceiling*,
   the buyer side, or *I have a floor*, the seller side) and presses the
   button. The check words, the spoken-words choice and a note about the
   link's channel sit under one closed "More options" disclosure. The words
   are a means, not an end, so they stay out of the way. The form offers no
   expiry choice: every Sounding it creates expires one hour after
   creation, because a Sounding is made for the conversation already under
   way. (The API accepts up to 7 days, and headless clients default to 72
   hours; see `DEFAULT_EXPIRY_SECONDS` in `crates/protocol`.)
   There is no transport choice: every paid Sounding runs over our relay,
   so neither party learns the other's network address. There is no
   label, no self-declared name and no currency field. Context travels out
   of band with the link, on a channel that already carries who and what,
   and Bounds are whole numbers in whatever unit the two have in mind.
   What we do not collect, we cannot leak, store or be asked for.
2. **Paid before it is live.** The create call returns the link at once,
   but a `DRAFT` Sounding is inert: a link-holder sees a not-ready screen
   and the relay refuses the join until the Sounding is paid for. Nothing
   runs unpaid.
3. **The invite link is the capability.** Anyone holding the link can join
   as the Respondent. The link carries the session id and the join secret
   in the URL fragment, which browsers never send to a server.
4. **The Respondent consents before anything runs.** The consent screen
   states their role, exactly what will and will not be revealed, and the
   retention policy in one sentence with a link to `/about/privacy` (whose
   content is [privacy.md](privacy.md) §1–§4). It names no inviter and no
   deal, and says so: whoever sent the link is who they said they were in
   the message that carried it; we were never told and cannot vouch for
   it. A self-declared name on an unauthenticated invite is a spoofing
   surface dressed up as trust.
5. **Both present, then compute.** The computation needs both browsers
   online at once, for seconds. The waiting screen says who it is waiting
   for: "Waiting for the other person to join."
6. **Step 1: the check words.** Before anyone is asked for a number, both
   sides confirm they hold the same short phrase. It is one editable box
   on both screens, under a "Before you begin" heading, with a confirm
   control beside it. It never gets a jargon name in anything a user
   reads.
   - **Default.** The creator's page generates the words and carries them
     in the link; the joiner's box is pre-filled, and neither has to do
     anything.
   - **Spoken.** The creator ticks *Leave the check words out of the link (I'll tell them
     myself)*, and the
     link goes out without them. The joiner's box starts empty and the
     start control stays off until they type what they were told. A
     **Suggest words** helper helps someone invent a phrase on a call;
     anything non-empty is accepted.

   The words in a link are private **from us** and from anyone who can
   read our servers, but not from whoever can read the message the link
   travelled in. The page says so where the choice is made, and nudges
   *adding* to the words rather than replacing them, so a spoken addition
   composes with the link's.

   Each party presses confirm; the two clients then check the words
   against each other without putting the words on the wire. While one
   side waits, the screen says what it is waiting for ("Waiting for the
   other party to confirm the check words"), never "connecting".

   A confirmed check is a banner on the next screen, not an interstitial.
   Its copy claims exactly this: "same words on both screens means you're
   talking to the same counterparty." That is a claim about the channel,
   not about who holds the other end ([protocol.md](protocol.md) §6). No
   copy may claim more.

   Wrong words are not a network error and do not look like one. The
   client stops (no Bound has been asked for yet), says the words did not
   match, and offers the retry on every mismatch until one budget is
   spent: a single count of failed confirmations for the whole Sounding,
   after which the client locks and says someone may be guessing at the
   session ([protocol.md](protocol.md) §6). Retyping never costs one of
   the three protocol attempts.
7. **The result fingerprint.** The result screen shows a 4-word
   fingerprint of the transcript under the result: "Result fingerprint:
   these words should match the ones on the other person's screen. If they
   don't, you didn't both see the same comparison, so don't rely on this
   answer." It is worded differently from the check-words banner on
   purpose, because the two describe different mechanisms. It is a
   confirmation, rendered at receipt weight; the check words already did
   the protecting.
8. **Step 2: the Bound, entered locally.** A number-only screen that exists
   only behind a confirmed channel, with the confirmed banner at its top.
   Bounds are validated in the browser (a positive whole number, at most
   10^9, no currency) and never sent anywhere in plaintext. The page has no
   analytics, the field has `autocomplete=off`, and the page says the
   number never leaves the device. The waiting states say which wait it
   is: "waiting for the other party's number", then "computing". The check
   words are treated like a Bound: never logged, never stored
   ([privacy.md](privacy.md) §1).

   A connection dropped between the two steps spends a protocol attempt
   like any other disconnect from `RUNNING` (§3). The client re-confirms
   silently on the new attempt with whatever is in the box, then puts the
   user back where they were. The mismatch screen appears only if that
   re-confirm fails.
9. **The result** is one of exactly two states, with the same layout
   whatever the role, because an asymmetric layout leaks inference:
   - **"Yes: a deal is possible."** (ceiling ≥ floor)
   - **"No: a deal isn't possible at the numbers you entered."** (ceiling < floor)

   The screen also says what happens next (only the outcome record both
   parties can see is kept, for a bounded time) and offers a new Sounding
   for when the numbers move.
10. **Both-acked completion.** Each client acknowledges the result; when
    both acknowledgements land, the Outcome is `COMPLETED`. §3 covers the
    failures.
11. **The protocol trace drawer.** From the confirm-waiting screen through
    the result, a collapsed "show me what's happening" disclosure lets a
    curious party watch the actual frames: what our server sees (sealed
    ciphertext) beside what it never sees (a bounded, at most 32-byte
    pre-seal prefix, shown as hex, held in browser memory only,
    [privacy.md](privacy.md) §1). It is a dim text link that never opens on
    its own: it exists to be checked, not to perform.

## 3. The Sounding lifecycle

```
DRAFT --paid--> READY --respondent joins--> LOBBY --both connected--> RUNNING
RUNNING --both acked--> COMPLETED
RUNNING --one acked, other gone > grace--> PARTIAL
RUNNING --dropped after the Respondent released its output, no ack--> PARTIAL
RUNNING --check words didn't match, client disconnected--> LOBBY (same attempt)
READY/LOBBY --TTL--> EXPIRED
RUNNING, nobody connected --TTL--> EXPIRED
DRAFT --abandoned or payment failed--> VOID
any pre-RUNNING --initiator cancels--> CANCELLED
```

- `RUNNING` lasts seconds. A disconnect mid-protocol, before any output,
  returns the Sounding to `LOBBY` and allows a retry (a fresh protocol
  instance, at no extra cost), up to 3 attempts.
- **"Before any output" ends when the Respondent releases.** The
  Respondent's client says so (`output_released`) just before it sends the
  frame that lets the Initiator compute the result, and the relay writes it
  down before forwarding that frame. From then on a run that dies without an
  ack ends `PARTIAL`, never back in `LOBBY`: a fresh attempt would be a second
  comparison against the same Respondent, whose number the Initiator could
  then probe. The same holds after a relay restart and at the TTL. The
  Respondent's client also refuses any further attempt in that Sounding on
  its own ([protocol.md](protocol.md) §7).
- **A run nobody is holding expires.** A relay that dies mid-attempt leaves
  the Sounding in `RUNNING` with no one connected. A pair that comes back
  within the TTL resumes on a fresh attempt; past the TTL the sweeper ends
  it as `EXPIRED`, as it would a `LOBBY` (or `PARTIAL`, if the Respondent
  had released its output in that attempt; above). It never does so while either
  party is connected, or once a result-ack exists: then the grace timer
  decides between `COMPLETED` and `PARTIAL`.
- **Mistyped check words are not one of those attempts.** A client whose
  words did not match says so before it leaves, and the return to `LOBBY`
  leaves the attempt counter alone, so the pair retypes within the same
  attempt. The relay tolerates this only within a bound and cannot verify
  the claim; the guessing budget that protects the session is enforced in
  the client ([protocol.md](protocol.md) §6). The `LOBBY` arrow is the
  shape of a client that disconnects (headless clients, or a browser whose
  socket died). The browser stays connected and retries over the same
  socket, so the room stays in `RUNNING`, and the user sees the mismatch
  screen rather than a waiting screen. [protocol.md](protocol.md) §6
  describes both shapes and how each is counted.
- `PARTIAL` is the fairness edge: one side learned the result and the
  other did not. The side that did not gets an explicit screen: the other
  party ended the session after the result was computed, they may have
  seen it, you have not. `PARTIAL` is final. There is no rerun: the side
  that may have seen the result could change its own number and run
  again, and each run would show it one more yes/no about the other
  side's number ([protocol.md](protocol.md) §7). Someone who comes back
  later by reopening the invite link sees a plain "ended" screen.
- `EXPIRED` or `CANCELLED` before the Respondent ever connected: the
  Initiator is owed what they paid. Today that refund is recorded and
  returned by hand; an automatic refund for a no-show is not built yet.

## 4. Edge cases

- **Phone and desktop.** The Respondent opens the link on a phone while the
  Initiator is at a desktop. It must work: the wasm bundle has to run on
  mobile Safari and stay small (under 3 MB; [architecture.md](architecture.md)
  has the measured size).
- **A forwarded link, or the same link opened twice.** The first join binds
  the Respondent slot and gets a resumable client token; a second
  concurrent join is refused with "this Sounding already has a respondent".
- **A link reopened after the Sounding finished.** The consent screen never
  offers to join a finished Sounding. It goes straight to an honest final
  screen: `COMPLETED` says it completed; `PARTIAL` gets a plain "ended"
  screen (§3); `EXPIRED`, `CANCELLED` and
  `ABANDONED` say what happened; `VOID` says the Sounding was never live.
  A link to a `DRAFT` Sounding gets a not-ready screen that says to keep
  the link, because payment may still land; it never offers a join the
  relay would refuse.
- **One person as both parties** (two tabs): allowed. Useless, harmless, not
  detected.
- **Expiry.** Both sides see the countdown.
- **Ties.** `ceiling == floor` means a deal is possible, and the fine print
  says so ("meeting exactly at your number counts as a deal").
- **Currency and unit** are the two parties' business: we ask for neither
  and show neither, so both enter whole numbers in whatever they agreed.
  A pair who disagree about the unit get a meaningless answer; the fix is
  the one we ask of them for everything else, which is to say what they
  mean on the channel they already share. A currency field would prevent
  nothing, since nobody could check it either.
- **Accessibility.** The two results differ in text, not only in colour.
- **Abuse.** A link sent to a stranger is stopped by the consent screen; a
  Respondent who declines marks the Sounding `ABANDONED` and nothing leaks.
  There is no report link: with no names or descriptions held by the
  server, the only user content in an invite is the URL itself, on a
  channel we do not control, so there is nothing of ours to report and no
  account to act against. If we ever send invite email, that becomes a
  reportable surface and a report path comes with it.

## 5. Out of scope

Negotiating several issues at once (salary, equity, start date), more than
two parties, ranges and counteroffers, "closeness" bands (a ± threshold),
accounts for Respondents, and native apps.
