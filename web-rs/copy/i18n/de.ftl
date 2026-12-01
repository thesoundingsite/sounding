### German, drafted by the agent, UNREVIEWED: carried, compiled, tested,
### and OFFERED marked unreviewed until a reviewer who reads German
### has signed off (the `reviewed` row in src/lib.rs). Every message carries
### `# source-hash:` — the English message it was translated from — and
### tests/translations.rs fails the moment English moves under it.
###
### Drafting decisions, for the reviewer: the voice is "Sie" throughout —
### the neutral register for a service handling salaries and prices, and
### the one a stranger's invite link should arrive in; "Sounding" is the
### product's name and stays untranslated (neuter, like other -ing
### loanwords: "das Sounding", plural "Soundings"); the two roles are
### "Obergrenze" and "Untergrenze" (a negotiator's own limits, unit-neutral
### where "Höchstpreis"/"Mindestpreis" would tie them to prices — both
### feminine, so "Ihre { -role-label }" agrees either way); "check words"
### is "Prüfwörter"; "Bound" is "Grenze"; "deal" is "Einigung"; a credit is
### "Credit" (der, plural "Credits" — counted, so not the mass noun
### "Guthaben"); the Initiator is "die einladende Person/Seite" and the
### Respondent "die eingeladene Person/Seite"; the other party is "die
### Gegenseite"; the relay is "unser Server" in prose and "Relay" (das) in
### the trace's direction labels; "garbled circuits" is left as "Garbled
### Circuits", the term the German literature uses. Quotation marks are
### „ “; digit grouping on the spec row is "." (1.000.000 — Swiss usage
### would be ’, a reviewer question only if it matters). The stub price is
### left as written (currency formatting is out of scope). The countdown
### uses the DIN unit symbols "d", "h", "min", "s" ("3 d 4 h", "4 h 12 min"),
### which sidestep "1 Tage"; a reviewer may prefer "Std."/"Min.". CLDR de is
### one/other like English — the two count selects keep the exact [1] arm,
### so 0 reads "Sie haben 0 Soundings" / "Noch 0 Soundings", 2 and up
### "Noch 2 Soundings". Trace vocabulary (Frame, Handshake, Engine, Hash,
### Token, Tag) stays in the English loanwords German developers use.
###
### The appearance control: "Erscheinungsbild" with
### "Automatisch", "Hell" and "Dunkel". "Erscheinungsbild" is long for a
### control label; a reviewer may prefer "Darstellung" or "Aussehen".
###
### Signup code: the code that admits a person
### and carries credits is "Registrierungscode" — kept apart from this catalog's word
### for the Respondent's invite link, which is a different thing.

# Display names for the two Bound roles (docs/product.md §2.1/§2.8).
-role-label = { $role ->
        [ceiling] Obergrenze
       *[floor] Untergrenze
    }

-role-hint = { $role ->
        [ceiling] das Höchste, was Sie zahlen würden
       *[floor] das Mindeste, was Sie akzeptieren würden
    }

# The stub checkout's displayed price — display copy only.
-stub-price = $19

## createForm

# source-hash: 238e65191316c1ff
create-form-title = Sounding

# source-hash: 70f3b0c64efa4150
create-form-tagline = Finden Sie heraus, ob eine Einigung möglich ist, ohne dass eine der beiden Seiten ihre Zahl preisgibt.

# source-hash: 30de5a1fd119509b
create-form-heading = Richten Sie Ihr Sounding ein

# source-hash: 8e8091fca4932b99
create-form-suggest-words = Wörter vorschlagen

# source-hash: a109314e9a7c1950
create-form-submit = Sounding erstellen

# source-hash: 7680152a3e87486b
create-form-submitting = Wird erstellt…

# source-hash: 49905c7500e2d3de
create-form-error-create = Das Sounding konnte nicht erstellt werden. Versuchen Sie es erneut.

# source-hash: 697f473fa02c4eff
create-form-error-network = Der Server war nicht erreichbar. Prüfen Sie Ihre Verbindung und versuchen Sie es erneut.


## landing

# source-hash: 3807ca3e82c74d42
landing-how-it-works-heading = So funktioniert ein Sounding

# source-hash: 5041a851a8e0bbb9
landing-how-it-works-lede = Sie verhandeln einen Preis — ein Gehalt, einen Tagessatz, einen Gebrauchtwagen. Sie haben eine Grenze, die Sie nicht als Erstes nennen wollen. Die Gegenseite auch.

# source-hash: 1b169bc4017b6b07
landing-step1-lead = Erstellen Sie ein Sounding und schicken Sie den Einladungslink.

# source-hash: 593facc20e6a6553
landing-step2-lead = Bestätigen Sie gemeinsam die Prüfwörter.

# source-hash: f0ca5126c4d76540
landing-step3-lead = Jede Seite gibt ihre Zahl ein — vertraulich.

# source-hash: 43219f9c5eb2e525
landing-step4-lead = Beide bekommen dieselbe eine Antwort: Ist eine Einigung möglich?

# source-hash: b54c17f217fa7626
landing-how-it-works-footer = Wie das im Inneren funktioniert und was wir speichern:

# source-hash: a1c2666e79340577
landing-resume-banner-line = Sie haben ein Sounding, dessen Einrichtung noch nicht abgeschlossen ist.

# source-hash: 39afb882d6816898
landing-resume-banner-finish = Einrichtung abschließen

# source-hash: 3093d931cb918bcb
landing-resume-banner-discard = Verwerfen

# source-hash: 5ff30f4d97bc01ec
landing-back = Zurück


## checkout

# source-hash: 7b4899764ee8b854
checkout-title = Zahlung abschließen

# source-hash: ec4bbf545167f151
checkout-price = { -stub-price } pro Sounding

# source-hash: 7a9cd5e5c8c5f820
checkout-stub-notice = Es wird keine echte Zahlung ausgeführt. Dies ist ein Platzhalter-Checkout zum Testen des Ablaufs — wählen Sie das Ergebnis, das simuliert werden soll.

# source-hash: 34f98db448394976
checkout-succeed = Zahlung erfolgreich

# source-hash: eb9a61cb4240334c
checkout-fail = Zahlung fehlgeschlagen

# source-hash: c46583d2c2f27baf
checkout-submitting = Wird gesendet…

# source-hash: d5b4b302c5ac917e
checkout-error-settle = Das Zahlungsergebnis konnte nicht erfasst werden. Versuchen Sie es erneut.


## paymentFailed

# source-hash: d0c015b2a1c84672
payment-failed-title = Zahlung fehlgeschlagen


## accounting

# source-hash: 2034d2efc4d2c4c1
accounting-email-label = E-Mail-Adresse

# source-hash: f03278cb11c4a8bd
accounting-email-submit = Link senden

# source-hash: b341e372075df727
accounting-email-submitting = Wird gesendet…

# source-hash: 0764c1e3b72e767f
accounting-error-email = An diese Adresse konnte kein Link gesendet werden. Prüfen Sie sie und versuchen Sie es erneut.

# source-hash: 1c8ebe77391881ad
accounting-error-network = Der Server war nicht erreichbar. Prüfen Sie Ihre Verbindung und versuchen Sie es erneut.

# source-hash: 5914739d6525adc3
accounting-check-email-title = Sehen Sie in Ihrem Postfach nach

# source-hash: c8cc640cb1dd68be
accounting-check-email-hint = Wir haben einen Link an diese Adresse geschickt. Öffnen Sie ihn in diesem Browser, um fortzufahren.

# source-hash: 1dc211352fbb2c3c
accounting-verifying = Ihre E-Mail-Adresse wird bestätigt…

# source-hash: ab839f0d69fa799f
accounting-request-new-link = Neuen Link anfordern

# source-hash: 93ba388b4dcd7d61
accounting-authorizing = Ihr Sounding wird eingerichtet…

# source-hash: 40724288871827ba
accounting-loading-account = Ihr Konto wird geprüft…

# source-hash: ec6717ed94ee23d5
accounting-retry = Erneut versuchen

# source-hash: fee7b03e7e91dd26
accounting-error-authorize = Der Server war nicht erreichbar, um die Einrichtung Ihres Soundings abzuschließen. Laden Sie diese Seite neu, um es erneut zu versuchen.

# source-hash: 0e7c4703c02e9d88
accounting-redeem-heading = Haben Sie einen Registrierungscode?

# source-hash: fa8827bdfb6e6cfc
accounting-redeem-label = Registrierungscode

# source-hash: 0d54d5cd2f54c343
accounting-redeem-button = Einlösen

# source-hash: be740fa67cd62cf7
accounting-redeem-submitting = Wird eingelöst…

# source-hash: 4da813e27ce754d4
accounting-feedback-submit = Senden

# source-hash: f93eb1d8a3a5db00
accounting-feedback-submitting = Wird gesendet…

# source-hash: 76f1f9e8469d3d10
accounting-error-feedback = Das konnte nicht gesendet werden. Versuchen Sie es erneut.

# source-hash: fddc63bc8f784d1b
accounting-error-feedback-throttled = Nicht gesendet — Ihre frühere Nachricht steht noch in der Warteschlange.

# source-hash: c5a4c8f69118ea26
accounting-signed-in-as = Angemeldet als { $email }

# source-hash: 31228ad081ff04f1
accounting-sign-out = Abmelden

# source-hash: a5fbc0edebeff3e9
accounting-signing-out = Wird abgemeldet…


## linkPage

# source-hash: 76ad27e59ebfbda8
link-page-title = Schicken Sie diesen Einladungslink

# source-hash: 257d654257078a71
link-page-copy-button = Einladungslink kopieren

# source-hash: a80d82b6d7e8f20d
link-page-copied = Link kopiert

# source-hash: 9f9210b57e1f9407
link-page-copy-failed = Der Link konnte nicht kopiert werden — markieren Sie ihn und kopieren Sie ihn selbst.

# source-hash: 327ba3b53fc38dcb
link-page-share-button = Einladungslink teilen


## consent

# source-hash: 32ce02654b907e5d
consent-loading = Ihre Einladung wird geladen…

# source-hash: 39f02c05153b649c
consent-error-invalid = Dieser Einladungslink ist nicht mehr gültig.

# source-hash: 4e0597a2458c5a5c
consent-error-network = Der Server war nicht erreichbar. Versuchen Sie es erneut.

# source-hash: 71889f6f2055507e
consent-retry = Erneut versuchen

# source-hash: 823eddb9b4bf1fca
consent-not-ready-hint = Die Person, die Sie eingeladen hat, hat die Einrichtung noch nicht abgeschlossen. Behalten Sie den Link — er funktioniert, sobald sie fertig ist.

# source-hash: 6903bc9c40807a1a
consent-title = Sie wurden zu einem Sounding eingeladen

# source-hash: 834ae117289e91f6
consent-join = Diesem Sounding beitreten

# source-hash: abe94579b8d7b18b
consent-decline = Ablehnen

# source-hash: a63ff685373e118d
consent-declining = Wird abgelehnt…


## links

# source-hash: 3d6999260952f510
links-what-we-store = Was wir speichern

# source-hash: 339f416749083ac2
links-how-this-works = So funktioniert es

# source-hash: b3d038420e885639
links-what-is-this = Was ist das?


## respondentApp

# source-hash: 731f569c9bcc1bf1
respondent-app-incomplete-hint = Bitten Sie die Person, die Sie eingeladen hat, den Link noch einmal zu schicken.


## codeBox

# source-hash: 093774a907367a25
code-box-heading = Bevor Sie beginnen

# source-hash: b2afb5b5ce84c0fd
code-box-label = Prüfwörter


## confirmStep

# source-hash: 9d58b96661a3cdc8
confirm-step-confirm = Bestätigen


## banner


## lobby

# source-hash: 3ffb2ab9d91d5f79
lobby-expires-in = Dieses Sounding läuft in { $remaining } ab.


## status

# source-hash: bf2fe7242f99383a
status-connecting = Verbindung zu Ihrem Sounding wird hergestellt…

# source-hash: 447054211246f020
status-reconnecting = Verbindung abgebrochen — Ihr Sounding wird neu verbunden…


## bound

# source-hash: 65f2111378fbcc43
bound-empty = Geben Sie eine ganze Zahl ein.


## boundEntry

# source-hash: 96dd59d49672f5c4
bound-entry-title = Geben Sie Ihre { -role-label($role) } ein

# source-hash: 3df564b0854d6327
bound-entry-label = Ihre { -role-label($role) } ({ -role-hint($role) })


## result


## outcomes

# source-hash: 2bfcb2593d71a011
outcomes-restart = Neues Sounding starten

# source-hash: d2d85c28d5975508
outcomes-mismatch-retry = Erneut versuchen


## trace

# source-hash: d6cc4741cae27217
trace-narration-sealed = Sitzungsschlüssel lokal abgeleitet — ab hier ist jeder Frame versiegelt

# source-hash: c15459533297589c
trace-phase-handshake = Handshake — Nachweis, dass wir dieselben Wörter haben

# source-hash: b2845bb9d2d79b08
trace-phase-check = Schaltkreisprüfung — Sicherstellung, dass wir denselben Schaltkreis verwenden

# source-hash: 428cd248f47dac8b
trace-phase-input = Eingabe & Auswertung — die Zahlen gehen ein

# source-hash: 5bd92689a3a0c989
trace-phase-output = Ausgabe — beide Seiten öffnen das eine Bit

# source-hash: 314c19c62b199215
trace-phase-engine = Engine-Austausch

# source-hash: 8e70bd55572ad8a7
trace-dir-send = Sie ▶▶ Gegenseite

# source-hash: f17669eef33b2e3b
trace-dir-recv = Sie ◀◀ Gegenseite

# source-hash: 72311e32f1637b11
trace-dir-both = Sie ◀▶ Gegenseite

# source-hash: 2f757c6ea93bd35d
trace-handshake-frame = Handshake-Frame

# source-hash: c35c3e65f2a5de13
trace-sealed-frame = versiegelter Frame

# source-hash: 66e63ff8c07f80ac
trace-handshake-detail = seq { $seq } · { $bytes } · nur eine Schicht — dieser Frame IST der Schlüsselaustausch, es gibt also noch keinen Schlüssel zum Versiegeln. Die Versiegelung beginnt bei seq { $first_sealed_seq }.

# source-hash: 191500ba8d991da2
trace-layer0-tag = Schicht 0 · Umschlag

# source-hash: 423dd53b9b9f4281
trace-layer2-tag = Schicht 2 · was die Engine der Gegenseite liest

# source-hash: ae1da2b90437e085
trace-layer2 = { $phase } ({ $plain_bytes } B, − { $tag_bytes } B Tag)

# source-hash: e28ecb6c608ee0db
trace-burst-row-label = Frames: { $phase }

# source-hash: c782dc594c85a37e
trace-burst-label = { $count } Frames · { $bytes }

# source-hash: 9bd8a7ea2af1944a
trace-burst-detail = { $count } Frames zusammengefasst · { $bytes } insgesamt

# source-hash: 2332b5d2e3628d71
trace-tally-seen-title = Was unser Server gesehen hat

# source-hash: 573f0f19ec3ebc0b
trace-tally-seen-frames = { $frames } Frames Chiffretext, { $bytes }

# source-hash: 1ef7dc7203713500
trace-tally-never-title = Was er nie sehen kann

# source-hash: 121223d18361f40f
trace-tally-never-code = die Prüfwörter oder den Schlüssel, den sie erzeugt haben

# source-hash: 0f815a69c030af50
trace-tally-never-result = die Antwort — in jedem Browser selbst errechnet


## privacy

# source-hash: 3f77256d34ae4afa
privacy-title = Was wir speichern

# source-hash: 961176d81cdcf7bc
privacy-never-title = Was wir nie haben

# source-hash: cf028bae9c03f4cd
privacy-never-bound = Ihre Zahl. Sie verlässt Ihr Gerät nur innerhalb der verschlüsselten Berechnung — nie in einer Form, die wir lesen könnten.

# source-hash: 7138777736a43ef9
privacy-never-code = Die Prüfwörter. Sie erreichen uns in keiner Form — nicht einmal gehasht.

# source-hash: f253bfce4aff986b
privacy-never-result = Die Antwort. In jedem Browser selbst errechnet, nie an uns gesendet. Unsere Aufzeichnungen sagen, dass ein Sounding abgeschlossen wurde — nie, was dabei herauskam.

# source-hash: 6010700c0ec978d4
privacy-passing-title = Während ein Sounding läuft

# source-hash: 700a3ccb4695e236
privacy-passing-no-analytics = Sitzungsseiten enthalten keine Analyse- oder Fehlerberichtsdienste von Dritten.

# source-hash: 8c739b96b4bd2cd1
privacy-store-title = Was wir speichern, und wie lange

# source-hash: 3eb6de328b1cd0f3
privacy-sign-in-title = Wenn Sie sich anmelden

# source-hash: bb66b7335e556ae4
privacy-deletion-title = Wie das Löschen funktioniert



## security

# source-hash: 37db194c2dff5450
security-title = Sicherheitsmodell

# source-hash: 66b7df41f146e76c
security-threat-title = Wer was sehen könnte


## format

# source-hash: 0c1851cf0b803f27
format-countdown-days = { $days } d { $hours } h

# source-hash: 10b87dab79bb85fe
format-countdown-hours = { $hours } h { $minutes } min

# source-hash: 206719d3a06a8ff2
format-countdown-minutes = { $minutes } min

# source-hash: 2bd1e95ad347b689
format-countdown-seconds = { $seconds } s

# source-hash: b205660cd902cf52
format-bytes = { $bytes } B

# source-hash: 8c0f0f8df8cd4b66
format-kilobytes = { $bytes } KB

# source-hash: e44051e921e72cab
format-megabytes = { $bytes } MB

# source-hash: 264c6e1e93324dff
format-list-separator = {" · "}


## shell

# source-hash: e75e13e5e35a3ed2
shell-join-title = Einem Sounding beitreten

# source-hash: 089888d542c1e28b
shell-privacy-title = Was wir speichern

# source-hash: a890fd5b3e49f8c5
shell-security-title = Sicherheitsmodell


## locale

# source-hash: d3d641bd2c5ac58a
locale-switch-label = Sprache

# source-hash: 3806c3dec896c9f9
locale-unreviewed-mark = ungeprüft

# source-hash: 95f98cb8e61920c6
locale-unreviewed-notice = Diese Übersetzung ist automatisch erstellt und wurde noch nicht von jemandem geprüft, der Deutsch liest. Wo sie vom Englischen abweicht, gilt das Englische.


## theme

# source-hash: fc7c8d4db751fb56
theme-label = Erscheinungsbild

# source-hash: 8c0f696513021422
theme-auto = Automatisch

# source-hash: 23427bb933f75602
theme-light = Hell

# source-hash: 34abd699f38d31d4
theme-dark = Dunkel
