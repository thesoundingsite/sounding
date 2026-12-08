### The pseudo-locale (the round-trip proof): mechanically
### derived from en.ftl by the emitter's accent map. Do not edit —
### regenerate with the emit bin.

-role-label =
    { $role ->
        [ceiling] céïlïng
       *[floor] fløør
    }
-role-hint =
    { $role ->
        [ceiling] thé møst yøü wøüld påy
       *[floor] thé léåst yøü wøüld åccépt
    }
-stub-price = $19

## createForm

create-form-title = Søündïng
create-form-tagline = Fïnd øüt ïf å déål ïs pøssïblé wïthøüt éïthér sïdé révéålïng théïr nümbér.
create-form-heading = Sét üp yøür Søündïng
create-form-role-prompt = Åré yøü påyïng ør béïng påïd?
create-form-role-ceiling = Ï'm påyïng: Ï'll éntér thé møst Ï'd påy (my céïlïng)
create-form-role-floor = Ï'm béïng påïd: Ï'll éntér thé léåst Ï'd åccépt (my fløør)
create-form-code-hint-linked = Chéck wørds åré å féw wørds yøü bøth cønfïrm béføré cømpårïng nümbérs, sø yøü knøw yøü'ré cønnéctéd tø whøévér hås thé såmé wørds. Yøürs åré ïn thé lïnk ånd wïll fïll ïn før thé pérsøn yøü sénd ït tø. Ånyøné whø cån réåd thé méssågé yøü sénd ït ïn cån séé thém tøø.
create-form-code-hint-spoken = Yøü'll téll thé øthér pérsøn thésé chéck wørds yøürsélf. Théy wøn't bé ïn thé lïnk.
create-form-spoken-toggle = Léåvé thé chéck wørds øüt øf thé lïnk (Ï'll téll thém mysélf)
create-form-suggest-words = Süggést wørds
create-form-link-privacy = Wé névér récéïvé thé chéck wørds ïn thé lïnk, büt ånyøné whø cån réåd thé méssågé yøü sénd thé lïnk ïn cån. Før møré prïvåcy, øncé yøü'vé bøth øpénéd thé Søündïng, ådd å wørd ør twø tø thé chéck wørds øn bøth scrééns, såïd øüt løüd råthér thån wrïttén døwn.
create-form-more-options = Chéck wørds ånd øthér øptïøns
create-form-submit = Créåté å Søündïng
create-form-submitting = Créåtïng…
create-form-error-create = Cøüld nøt créåté å Søündïng. Try ågåïn.
create-form-error-network = Cøüld nøt réåch thé sérvér. Chéck yøür cønnéctïøn ånd try ågåïn.
create-form-error-rate-limited = Tøø måny åttémpts frøm yøür nétwørk. Try ågåïn ïn å féw mïnütés.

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

landing-how-it-works-heading = Høw å Søündïng wørks
landing-how-it-works-lede = Yøü'ré négøtïåtïng å prïcé — å sålåry, å dåy råté, å üséd cår. Yøü håvé å lïmït yøü døn't wånt tø såy fïrst. Sø dø théy.
landing-step1-lead = Créåté å Søündïng ånd sénd thé ïnvïté lïnk.
landing-step1-rest = Ït tåkés åbøüt å mïnüté, ånd yøü bøth nééd thé pågé øpén åt thé såmé tïmé, wïthïn thé høür, sø dø ït whïlé yøü'ré ålréådy tålkïng. Yøü'll nééd ån åccøünt (før nøw, wïth å sïgnüp cødé); thé pérsøn yøü ïnvïté nééds nøthïng ånd påys nøthïng. Søündïng døésn't chårgé mønéy yét: éåch Søündïng üsés øné crédït.
landing-step2-lead = Cønfïrm thé chéck wørds tøgéthér.
landing-step2-rest = Chéck wørds åré å féw wørds yøü bøth cønfïrm béføré yøü cømpåré. Ïf théy måtch, yøü'ré cønnéctéd tø whøévér hølds thé såmé wørds. By défåült théy tråvél ïnsïdé thé lïnk, sø sénd ït prïvåtély, ør léåvé thém øüt ånd såy thém øüt løüd.
landing-step3-lead = Éåch øf yøü éntérs yøür nümbér, ïn prïvåté.
landing-step3-rest = Ågréé øn thé ünït fïrst (såy, thøüsånds øf døllårs å yéår): thé pågé døésn't knøw ït, ånd dïfférént ünïts gïvé å wrøng ånswér. Yøür brøwsérs thén cømpåré thé nümbérs üsïng cryptøgråphy. Thé méssågés théy éxchångé cån't bé türnéd båck ïntø éïthér nümbér, by üs ør ånyøné élsé, ånd ønly thé yés ør nø cømés øüt.
landing-step4-lead = Yøü bøth gét thé såmé øné ånswér: ïs å déål pøssïblé?
landing-step4-rest = Yés méåns thé céïlïng (thé møst øné øf yøü wøüld påy) ïs åt léåst thé fløør (thé léåst thé øthér wøüld åccépt); å tïé cøünts ås yés. Nøbødy léårns thé øthér's nümbér ør thé sïzé øf thé gåp, jüst yés ør nø.
landing-how-it-works-footer = Høw thïs wørks ündér thé høød, ånd whåt wé kéép:
landing-resume-banner-line = Yøü håvé å Søündïng yøü håvén't fïnïshéd séttïng üp.
landing-resume-banner-finish = Fïnïsh sétüp
landing-resume-banner-discard = Dïscård
landing-back = Båck
landing-get-more = Gét møré crédïts

## checkout
## The stub checkout: entered iff the create
## response's `state` is DRAFT. Exactly two buttons, no abandon control
## — an abandoned checkout rots to VOID via the existing sweeper instead.

checkout-title = Cømplété påymént
checkout-price = { -stub-price } pér Søündïng
checkout-stub-notice = Nø réål påymént wïll bé tåkén. Thïs ïs å stüb chéckøüt før téstïng thé fløw — pïck thé øütcømé yøü wånt tø sïmülåté.
checkout-succeed = Påymént süccéédéd
checkout-fail = Påymént fåïléd
checkout-submitting = Séndïng…
checkout-error-settle = Cøüld nøt récørd thé påymént øütcømé. Try ågåïn.

## paymentFailed

payment-failed-title = Påymént fåïléd
payment-failed-explanation = Thé påymént dïdn't gø thrøügh. Thïs Søündïng wås névér lïvé — nøthïng tø réfünd, nøthïng wås shåréd.

## accounting
## The accounting flow: entered instead
## of the stub checkout above, on the same DRAFT branch, iff
## VITE_ACCOUNTING_BASE is configured. email entry -> check-your-email ->
## verify (the magic link's token, read from the URL fragment) -> session
## in localStorage -> authorize the DRAFT Sounding. The out-of-credits
## fields below (outOfCredits.../redeem.../requestMore.../feedback...) are
## the screen's settled wording, most of it pinned in tests/pins.rs:
## changing it needs copy review.

accounting-email-title = Sïgn ïn wïth yøür émåïl
accounting-email-hint = Tø stårt å Søündïng yøü nééd ån åccøünt. Éntér yøür émåïl ånd wé'll sénd yøü å sïgn-ïn lïnk. Thé pérsøn yøü ïnvïté névér nééds ån åccøünt.
accounting-email-label = Émåïl åddréss
accounting-email-submit = Sénd lïnk
accounting-email-submitting = Séndïng…
accounting-signup-code-hint = Néw åccøünts nééd å sïgnüp cødé før nøw: éntér yøürs héré. Tø åsk før øné, wrïté tø süppørt@thésøündïng.sïté. Ålréådy håvé ån åccøünt? Léåvé thïs blånk.
accounting-error-email = Cøüld nøt sénd å lïnk tø thåt åddréss. Chéck ït ånd try ågåïn.
accounting-error-network = Cøüld nøt réåch thé sérvér. Chéck yøür cønnéctïøn ånd try ågåïn.
accounting-error-rate-limited = Tøø måny åttémpts frøm yøür nétwørk. Try ågåïn ïn å féw mïnütés.
accounting-check-email-title = Chéck yøür émåïl
accounting-check-email-hint = Wé sént å lïnk tø thåt åddréss. Øpén ït ïn thïs brøwsér tø cøntïnüé.
accounting-check-email-junk = Nøt théré ïn å féw mïnütés? Chéck yøür jünk ør spåm føldér.
accounting-check-email-new-here = Ïf yøü'ré néw ånd dïdn't éntér å sïgnüp cødé, wé dïdn't sénd ån émåïl: néw åccøünts nééd øné før nøw. Tø åsk før øné, wrïté tø süppørt@thésøündïng.sïté.
accounting-verifying = Cønfïrmïng yøür émåïl…
accounting-error-verify = Thåt lïnk dïdn't wørk — ït måy håvé éxpïréd ør ålréådy béén üséd.
accounting-signup-code-not-applied = Yøü'ré sïgnéd ïn, büt thåt sïgnüp cødé håd ålréådy béén üséd, sø ït åddéd nø crédïts.
accounting-request-new-link = Réqüést å néw lïnk
accounting-authorizing = Séttïng üp yøür Søündïng…
accounting-loading-account = Chéckïng yøür åccøünt…
accounting-confirm-title = Stårt thïs Søündïng?
accounting-confirm-balance = Crédïts: { $credits }. Stårtïng thïs Søündïng üsés 1.
accounting-confirm-button = Üsé 1 crédït ånd stårt
accounting-soundings-left = Crédïts léft: { $credits }
accounting-error-wrong-state = Thïs Søündïng cån't bé stårtéd åny møré (ït måy håvé éxpïréd ør béén cåncélléd). Nø crédït wås üséd.
accounting-error-settle-unavailable = Cøüld nøt fïnïsh séttïng üp yøür Søündïng jüst nøw. Ït's såfé tø try ågåïn: yøü wøn't üsé å sécønd crédït.
accounting-retry = Try ågåïn
accounting-error-authorize = Cøüld nøt réåch thé sérvér tø fïnïsh séttïng üp yøür Søündïng. Réløåd thïs pågé tø try ågåïn.
accounting-out-of-credits-title = Yøü'ré øüt øf crédïts
accounting-out-of-credits-body = Søündïng døésn't chårgé mønéy yét. Ïnstéåd, téll üs høw ït's wørkïng før yøü ånd høw måny møré crédïts yøü'd lïké; thé pérsøn whø rüns Søündïng réåds évéry réqüést ånd ådds crédïts by hånd. Å sïgnüp cødé ådds crédïts tøø.
accounting-redeem-heading = Håvé å sïgnüp cødé?
accounting-redeem-label = Sïgnüp cødé
accounting-redeem-button = Rédéém
accounting-redeem-submitting = Rédéémïng…
accounting-error-signup-code = Thåt sïgnüp cødé ïsn't vålïd.
accounting-request-more-heading = Réqüést møré crédïts
accounting-requested-credits-label = Høw måny møré crédïts dø yøü wånt?
accounting-error-requested-credits-required = Éntér høw måny møré crédïts yøü wånt.
accounting-feedback-message-label = Høw ïs Søündïng wørkïng før yøü, ånd whåt wøüld thåt måny møré bé wørth tø yøü?
accounting-feedback-submit = Sénd
accounting-feedback-submitting = Séndïng…
accounting-feedback-sent = Sént. Å pérsøn réåds évéry réqüést, ånd crédïts üsüålly følløw. Chéck båck héré; wé døn't émåïl åbøüt ït.
accounting-feedback-open = Wé håvé yøür réqüést. Ït's wåïtïng før thé pérsøn whø réåds thésé; crédïts üsüålly følløw.
accounting-error-feedback = Cøüld nøt sénd thåt. Try ågåïn.
accounting-error-feedback-throttled = Nøt sént — yøür éårlïér méssågé ïs stïll ïn thé qüéüé.
accounting-signed-in-as = Sïgnéd ïn ås { $email }
accounting-sign-out = Sïgn øüt
accounting-signing-out = Sïgnïng øüt…
accounting-account-open = Åccøünt
accounting-account-title = Yøür åccøünt
accounting-keys-title = ÅPÏ kéys
accounting-keys-intro = Ån ÅPÏ kéy léts å prøgråm åct ås yøür åccøünt: ït cån stårt Søündïngs, spénd yøür crédïts, ånd måké ør révøké kéys. Yøü ønly nééd øné ïf yøü'ré cønnéctïng yøür øwn søftwåré. Kéép ït lïké å påsswørd.
accounting-keys-loading = Løådïng yøür kéys…
accounting-keys-none = Yøü håvé nø ÅPÏ kéys.
accounting-error-keys-load = Cøüld nøt løåd yøür kéys. Réløåd thïs pågé tø try ågåïn.
accounting-key-made = Mådé { $date }
accounting-key-last-used = Låst üséd { $date }
accounting-key-never-used = Névér üséd
accounting-key-revoked = Révøkéd { $date }
accounting-key-revoke = Révøké
accounting-key-revoke-confirm = Révøké "{ $name }"? Ånythïng üsïng ït støps wørkïng åt øncé.
accounting-key-revoke-yes = Révøké ït
accounting-key-revoke-no = Kéép ït
accounting-key-name-label = Nåmé før å néw kéy
accounting-key-mint = Måké å kéy
accounting-key-minting = Måkïng…
accounting-key-secret-title = Yøür néw kéy: { $name }
accounting-key-secret-warning = Cøpy ït nøw: ït wøn't bé shøwn ågåïn. Ånyøné whø hås ït cån spénd yøür crédïts.
accounting-key-secret-done = Ï'vé cøpïéd ït
accounting-error-key-name = Gïvé thé kéy å nåmé, üp tø 100 chåråctérs.
accounting-error-key-too-many = Yøü ålréådy håvé 10 lïvé kéys, thé møst ålløwéd. Révøké øné fïrst.
accounting-error-key = Cøüld nøt dø thåt. Try ågåïn.
accounting-delete-open = Délété my åccøünt…
accounting-delete-title = Délété yøür åccøünt?
accounting-delete-body = Thïs cån't bé ündøné. Wé délété yøür émåïl åddréss ånd sïgn-ïns nøw, révøké yøür ÅPÏ kéys ånd éråsé théïr nåmés, ånd éråsé thé wørds øf ånythïng yøü wrøté tø üs. Åny crédïts léft øn yøür åccøünt åré gïvén üp. Wé kéép thé récørd øf crédïts gråntéd ånd üséd, ündér ån åccøünt ïd wïth nø åddréss åttåchéd; éncryptéd båcküps thåt stïll høld yøür åddréss åré délétéd wïthïn 14 dåys.
accounting-delete-confirm = Délété my åccøünt
accounting-delete-keep = Kéép my åccøünt
accounting-deleting = Délétïng…
accounting-deleted = Yøür åccøünt ïs délétéd.
accounting-delete-error = Yøür åccøünt cøüld nøt bé délétéd. Try ågåïn, ør wrïté tø prïvåcy@thésøündïng.sïté.

## linkPage

link-page-title = Sénd thïs ïnvïté lïnk
link-page-copy-button = Cøpy ïnvïté lïnk
link-page-copied = Lïnk cøpïéd
link-page-copy-failed = Cøüld nøt cøpy thé lïnk — séléct ït ånd cøpy ït yøürsélf.
link-page-share-button = Shåré ïnvïté lïnk
link-page-link-omits-code = Thïs lïnk døésn't cårry yøür chéck wørds. Téll thém tø thé øthér pérsøn øüt løüd, øn å cåll ør ïn pérsøn, nøt ïn thé såmé méssågé ås thé lïnk.
link-page-refresh-warning = Kéép thïs tåb øpén, ånd døn't réløåd ït, üntïl thé Søündïng hås fïnïshéd. Ït hølds yøür åccéss kéy, thé ønly thïng thåt léts yøü tåké pårt, ånd wé cån't sénd ït ågåïn; wïthøüt ït thïs Søündïng cån't gø åhéåd.
link-page-continue-button = Cøntïnüé tø yøür Søündïng

## consent

consent-loading = Løådïng yøür ïnvïté…
consent-error-title = Cøüldn't øpén thïs ïnvïté
consent-error-invalid = Thïs ïnvïté lïnk ïs nø løngér vålïd.
consent-error-network = Cøüld nøt réåch thé sérvér. Try ågåïn.
consent-error-rate-limited = Tøø måny åttémpts frøm yøür nétwørk. Try ågåïn ïn å féw mïnütés.
consent-retry = Try ågåïn
consent-not-ready-title = Thïs Søündïng ïsn't réådy yét
consent-not-ready-hint = Thé pérsøn whø ïnvïtéd yøü håsn't fïnïshéd séttïng ït üp. Kéép thé lïnk — ït wïll wørk øncé théy håvé.
consent-title = Yøü'vé béén ïnvïtéd tø å Søündïng
consent-no-vouch = Wé håvé thé émåïl åddréss øf thé åccøünt thåt créåtéd thïs Søündïng, büt wé cån't téll whø sént yøü thïs lïnk. Chéck thåt ït cåmé frøm søméøné yøü éxpéct.
consent-intro = Å Søündïng télls twø péøplé whéthér å déål ïs pøssïblé wïthøüt éïthér øf thém såyïng théïr nümbér. Yøü'll éntér yøür { -role-label($mine) } ({ -role-hint($mine) }); thé øthér pérsøn éntérs théïr { -role-label($theirs) }. Néïthér øf yøü séés thé øthér's nümbér ør thé gåp, ønly yés ør nø. Thïs pågé døésn't knøw whåt thé déål ïs åbøüt ør whåt ünït yøü'ré üsïng, sø ågréé øn bøth wïth thé pérsøn whø sént thé lïnk béføré yøü jøïn.
consent-retention = Øür récørds øf å Søündïng åré délétéd 30 dåys åftér ït énds.
consent-expires-in = Thïs Søündïng éxpïrés ïn { $remaining }. Yøü'll bøth nééd thé pågé øpén åt thé såmé tïmé béføré thén.
consent-repeat-caution = Éåch Søündïng télls thé øthér pérsøn øné yés ør nø åbøüt yøür nümbér. Søméøné whø åsks før Søündïng åftér Søündïng, chångïng théïr nümbér éåch tïmé, cån nårrøw yøürs døwn, sø ïf yøü'ré åskéd tø répéåt øné, åsk why.
consent-join = Jøïn thïs Søündïng
consent-decline = Déclïné
consent-declining = Déclïnïng…

## links
## The quiet link-out labels — the app shows, the static pages tell.

links-what-we-store = Whåt wé støré
links-how-this-works = Høw thïs wørks
links-what-is-this = Whåt ïs thïs?

## respondentApp

respondent-app-incomplete-title = Thïs ïnvïté lïnk løøks ïncømplété
respondent-app-incomplete-hint = Åsk thé pérsøn whø ïnvïtéd yøü tø résénd thé lïnk.

## codeBox

code-box-heading = Béføré yøü bégïn
code-box-label = Chéck wørds

## confirmStep

confirm-step-confirm = Cønfïrm
confirm-step-hint-from-link = Thésé chéck wørds cåmé frøm yøür ïnvïté lïnk. Bøth øf yøü cønfïrm thém béføré cømpårïng, sø yøü knøw yøü'ré cønnéctéd tø whøévér hås thé såmé wørds. Ïf thé pérsøn whø ïnvïtéd yøü tøld yøü dïfférént wørds, üsé théïrs.
confirm-step-hint-ask = Åsk thé pérsøn whø ïnvïtéd yøü før thé chéck wørds, ør typé thé ønés théy tøld yøü. Bøth øf yøü cønfïrm thém béføré cømpårïng, sø yøü knøw yøü'ré cønnéctéd tø whøévér hås thé såmé wørds.

## banner

banner-confirmed = Chéck wørds cønfïrméd: thé øthér brøwsér ïn thïs Søündïng hås thé såmé wørds yøü dø.

## lobby

lobby-both-connected = Yøü'ré bøth cønnéctéd.
lobby-waiting-for-peer = Wåïtïng før thé øthér pérsøn tø jøïn.
lobby-expires-in = Thïs Søündïng éxpïrés ïn { $remaining }.

## status

status-connecting = Cønnéctïng tø yøür Søündïng…
status-reconnecting = Cønnéctïøn drøppéd — récønnéctïng tø yøür Søündïng…
status-confirm-waiting = Wåïtïng før thé øthér pérsøn tø cønfïrm thé chéck wørds…
status-computing = Cømpårïng yøür nümbérs… Kéép thïs tåb øpén.

## bound

bound-empty = Éntér å whølé nümbér.
bound-not-integer = Üsé å whølé nümbér: dïgïts ønly, nø décïmål pøïnt ør cürréncy sïgn.
bound-out-of-range = Éntér å whølé nümbér bétwéén { $min } ånd { $max }.

## boundEntry

bound-entry-title = Éntér yøür { -role-label($role) }
bound-entry-privacy = Yøür nümbér léåvés thïs dévïcé ønly ïn éncryptéd førm, ïnsïdé thé cømpårïsøn.
bound-entry-label = Yøür { -role-label($role) } ({ -role-hint($role) })
bound-entry-hint = Å whølé nümbér ïn thé ünït yøü bøth ågrééd øn (før éxåmplé, thøüsånds øf døllårs å yéår). Ïf yøü üséd dïfférént ünïts, thé ånswér wïll bé wrøng.
bound-entry-submit = Sübmït yøür { -role-label($role) }
bound-entry-tie-fine-print = Ïf yøür nümbérs åré éxåctly éqüål, thåt cøünts ås å déål.
bound-entry-retry-note = Thé cønnéctïøn drøppéd béføré thé cømpårïsøn fïnïshéd, sø ït's stårtïng ågåïn. Nøthïng wås révéåléd.

## result

result-deal-possible = Yés: å déål ïs pøssïblé.
result-no-deal = Nø: å déål ïsn't pøssïblé åt thé nümbérs yøü éntéréd.
result-based-on-inputs = Thïs ånswér cømés ønly frøm thé nümbérs yøü éåch éntéréd. Nøthïng élsé wås révéåléd: nøt thé gåp, nøt thé øthér pérsøn's nümbér.
result-sas-caption = Résült fïngérprïnt: thésé wørds shøüld måtch thé ønés øn thé øthér pérsøn's scréén. Ïf théy døn't, yøü dïdn't bøth séé thé såmé cømpårïsøn, sø døn't rély øn thïs ånswér.
result-retention = Cømpütéd ïn yøür twø brøwsérs ånd névér sént tø üs. Wé kéép å nøté thåt thïs Søündïng fïnïshéd, nøt thé ånswér, sø ït cån't bé shøwn ågåïn; thé nøté ïs délétéd åftér 30 dåys.
result-next-yes = Whåt nøw: søméøné stïll hås tø nåmé å prïcé, büt yøü bøth knøw å déål éxïsts, sø néïthér øf yøü hås tø øpén wïth yøür lïmït. Åny prïcé bétwéén yøür twø nümbérs wørks før bøth øf yøü.
result-next-no = Whåt nøw: åt thésé nümbérs, thé møst øné øf yøü wøüld påy ïs béløw thé léåst thé øthér wøüld åccépt, ånd néïthér øf yøü knøws by høw müch. Tålk åbøüt whéthér éïthér øf yøü cån møvé. Ånøthér Søündïng wïth å dïfférént nümbér télls thé øthér pérsøn møré åbøüt yøürs.
result-rerun-cta = Stårt ånøthér Søündïng

## outcomes

outcomes-restart = Stårt å néw Søündïng
outcomes-partial-title = Thé øthér pérsøn léft béføré thé ånswér réåchéd yøü
outcomes-partial-hint = Théy måy håvé séén thé ånswér; yøü håvén't. Øné sïdé ålwåys géts thé ånswér å mømént béføré thé øthér, ånd ït's ålwåys thé pérsøn whø créåtéd thé Søündïng. Léåvïng cån bé ån åccïdént ør délïbéråté. Yøür nümbér ïtsélf wås nøt révéåléd, ånd thïs Søündïng ïs øvér.
outcomes-partial-initiator-title = Thé cømpårïsøn støppéd béføré éïthér øf yøü gøt thé ånswér
outcomes-partial-initiator-hint = Thé cønnéctïøn éndéd béføré yøür brøwsér récéïvéd thé øthér sïdé's låst pårt øf thé cømpårïsøn, sø néïthér øf yøü hås thé yés ør nø. Yøür nümbér ïtsélf wås nøt révéåléd, ånd thïs Søündïng ïs øvér.
outcomes-withheld-initiator-title = Thé ånswér dïdn't réåch yøü
outcomes-withheld-initiator-hint = Yøür brøwsér håd sént ïts låst pårt øf thé cømpårïsøn whén thé cønnéctïøn éndéd, sø thé øthér pérsøn måy håvé thé ånswér; yøü døn't. Ït cån't bé rün ågåïn: å sécønd rün cøüld téll thém møré åbøüt yøür nümbér. Yøür nümbér ïtsélf wås nøt révéåléd, ånd thïs Søündïng ïs øvér.
outcomes-ended-after-release-title = Thé cømpårïsøn støppéd béføré thé ånswér réåchéd yøü
outcomes-ended-after-release-hint = Yøür brøwsér håd ålréådy sént ïts låst pårt øf thé cømpårïsøn whén ït støppéd, sø thé øthér pérsøn måy håvé thé ånswér; yøü døn't. Thåt cån bé ån åccïdént ør délïbéråté. Yøür nümbér ïtsélf wås nøt révéåléd, ånd thïs Søündïng ïs øvér.
outcomes-completed-title = Thïs Søündïng hås ålréådy fïnïshéd
outcomes-completed-hint = Cømpütéd ïn yøür twø brøwsérs ånd névér sént tø üs. Wé kéép å nøté thåt thïs Søündïng fïnïshéd, nøt thé ånswér, sø ït cån't bé shøwn ågåïn; thé nøté ïs délétéd åftér 30 dåys.
outcomes-partial-ended-title = Thïs Søündïng hås éndéd
outcomes-partial-ended-hint = Ït éndéd béføré thé ånswér réåchéd bøth øf yøü.
outcomes-expired-title = Thïs Søündïng éxpïréd béføré ït fïnïshéd
outcomes-expired-hint = Néïthér nümbér wås révéåléd. Ïf å crédït wås üséd ånd thé cømpårïsøn névér rån, wrïté tø süppørt@thésøündïng.sïté ånd wé'll réstøré ït.
outcomes-abandoned-title = Thïs Søündïng éndéd wïthøüt ån ånswér
outcomes-abandoned-hint = Thé øthér pérsøn déclïnéd, ør thé cønnéctïøn képt fåïlïng béføré thé cømpårïsøn cøüld fïnïsh. Yøür nümbér wås nøt révéåléd.
outcomes-cancelled-title = Thïs Søündïng wås cåncélléd
outcomes-cancelled-hint = Thé pérsøn whø créåtéd ït cåncélléd ït béføré ït rån. Ïf å crédït wås üséd øn ït, théy cån wrïté tø süppørt@thésøündïng.sïté tø håvé ït réstøréd.
outcomes-void-title = Thïs Søündïng wås névér stårtéd
outcomes-void-hint = Ïts sétüp wås névér fïnïshéd, sø nøthïng rån ånd nøthïng wås shåréd.
outcomes-deviation-title = Thé cømpårïsøn wås støppéd
outcomes-deviation-hint = Yøür brøwsér récéïvéd méssågés frøm thé øthér sïdé thåt dïdn't følløw thé rülés øf thé cømpårïsøn, sø ït støppéd, ånd yøü gøt nø ånswér. Thåt cån bé å büg ør délïbéråté tåmpérïng. Yøür nümbér wås nøt révéåléd.
outcomes-mismatch-title = Thé chéck wørds dïdn't måtch
outcomes-mismatch-hint = Nøthïng wås révéåléd: yøür brøwsér støps béføré éïthér nümbér ïs üséd. Chéck thé wørds wïth thé øthér pérsøn, thén try ågåïn.
outcomes-mismatch-retry = Try ågåïn
outcomes-mismatch-budget-spent = Tøø måny chéck-wørd åttémpts øn thïs Søündïng dïdn't måtch, sø thïs brøwsér tåb wøn't stårt ït ågåïn. Tø try ågåïn, stårt å néw Søündïng ånd ågréé øn thé chéck wørds øüt løüd.
outcomes-locked-title = Thïs Søündïng ïs løckéd
outcomes-locked-hint = Tøø måny chéck-wørd åttémpts dïdn't måtch. Søméøné måy bé güéssïng thé wørds, sø thïs brøwsér tåb wøn't stårt thïs Søündïng ågåïn. Tø try ågåïn, stårt å néw Søündïng ånd ågréé øn thé chéck wørds øüt løüd.
outcomes-fatal-title = Søméthïng wént wrøng
outcomes-fatal-hint = Thé cønnéctïøn tø yøür Søündïng fåïléd ånd cøüldn't bé récøvéréd. Yøür nümbér wås nøt révéåléd.
outcomes-out-of-date-title = Thïs pågé ïs øüt øf dåté
outcomes-out-of-date-hint = Yøü ånd thé øthér pérsøn åré rünnïng dïfférént vérsïøns øf thïs pågé, sø thé cømpårïsøn dïdn't stårt. Nøthïng yøü éntéréd wås révéåléd. Thïs Søündïng cån't cøntïnüé: yøü shøüld bøth réløåd thé pågé tø üpdåté ït, ånd thé pérsøn whø créåtéd thé Søündïng cån thén stårt å néw øné.

## trace

trace-show = Shøw mé whåt's håppénïng
trace-hide = Hïdé whåt's håppénïng
trace-hint = Å lïvé løg øf thé méssågés yøür brøwsér sénds ånd récéïvés dürïng thïs Søündïng.
trace-narration-sealed = séssïøn kéy dérïvéd løcålly — évéry fråmé frøm héré ïs séåléd
trace-narration-input = yøür nümbér éntéréd thé éngïné — ås måskéd wïré låbéls
trace-narration-output = thé ånswér cømpütéd ïn thïs brøwsér: øné yés/nø bït, ånd nøthïng élsé
trace-phase-handshake = håndshåké — prøvïng wé høld thé såmé wørds
trace-phase-check = cïrcüït chéck — måkïng süré wé rün thé såmé cïrcüït
trace-phase-fpre = préprøcéssïng — møst øf thé tråffïc
trace-phase-input = ïnpüt & évålüåtïøn — thé nümbérs éntér
trace-phase-output = øütpüt — bøth sïdés øpén thé øné bït
trace-phase-engine = éngïné éxchångé
trace-dir-send = yøü ▶▶ thém
trace-dir-recv = yøü ◀◀ thém
trace-dir-both = yøü ◀▶ thém
trace-dir-ctl-send = yøü ▶ sérvér
trace-dir-ctl-recv = sérvér ▶ yøü
trace-handshake-frame = håndshåké fråmé
trace-sealed-frame = séåléd fråmé
trace-handshake-detail = séq { $seq } · { $bytes } · øné låyér ønly — thïs fråmé ÏS thé kéy éxchångé, sø théré ïs nø kéy yét tø séål ündér. Séålïng stårts åt séq { $first_sealed_seq }.
trace-layer0-tag = låyér 0 · énvéløpé
trace-layer0 = thé ønly pårt øür sérvér réåds: séq={ $seq } frøm={ $from } (+{ $header_bytes } B héådér)
trace-layer1-tag = låyér 1 · whåt øür sérvér cårrïés
trace-layer1 = ChåChå20-Pøly1305 ündér thé kéy frøm yøür chéck wørds — nøïsé tø øür sérvér ({ $bytes })
trace-layer2-tag = låyér 2 · whåt théïr éngïné réåds
trace-layer2 = { $phase } ({ $plain_bytes } B, − { $tag_bytes } B tåg)
trace-burst-row-label = { $phase } fråmés
trace-burst-label = { $count } fråmés · { $bytes }
trace-burst-detail = { $count } fråmés cøåléscéd · { $bytes } tøtål
trace-burst-prose = Tøø måny tø réåd ås ïndïvïdüål røws. Évéry øné øf thém hås thé såmé twø låyérs ås thé røws årøünd ït: måskéd vålüés ånd råndømnéss ïnsïdé, éncryptéd øn thé wïré.
trace-control-note = { " — å ståtüs répørt tø øür sérvér, névér thé chéck wørds" }
trace-transport-relay = Ïn thïs Søündïng, évéry méssågé crøsséd øür sérvér éncryptéd.
trace-tally-seen-title = Whåt øür sérvér såw
trace-tally-seen-frames = { $frames } fråmés øf cïphértéxt, { $bytes }
trace-tally-seen-meta = whø cønnéctéd, whén, éåch méssågé's sïzé, høw får éåch cømpårïsøn gøt, ånd whéthér yøür brøwsérs répørtéd måtchïng chéck wørds
trace-tally-seen-tokens = thé åccéss kéys, støréd ønly ås håshés
trace-tally-never-title = Whåt ït cån névér séé
trace-tally-never-bound = yøür nümbér, ïn åny réådåblé førm
trace-tally-never-code = thé chéck wørds, ør thé kéy théy mådé
trace-tally-never-result = thé ånswér — cømpütéd ïnsïdé éåch brøwsér

## privacy
## The public "what we store" page at /about/privacy — the consent screen's
## retention link lands here (docs/product.md §2.4). Every line is drawn from
## docs/privacy.md: §1's table, §3's one-liner, §4's claims discipline.

privacy-title = Whåt wé støré
privacy-one-liner = Yøür nümbér léåvés yøür dévïcé ønly ïnsïdé ån éncryptéd cømpårïsøn thåt rüns bétwéén yøür brøwsér ånd théïrs. Øür sérvér påssés åløng éncryptéd méssågés ït cån't réåd, ånd thé yés/nø ånswér ïs yøürs: wé névér séé ït. Øür récørds øf å Søündïng åré délétéd 30 dåys åftér ït énds. Whåt wé kéép før løngér ïs øn thé åccøünt sïdé: whïch åccøünt stårtéd éåch Søündïng, ånd whén.
privacy-never-title = Whåt wé névér håvé
privacy-never-bound = Yøür nümbér. Ït léåvés yøür dévïcé ønly ïnsïdé thé éncryptéd cømpütåtïøn — névér ïn åny førm wé cån réåd.
privacy-never-code = Thé chéck wørds. Théy névér réåch üs ïn åny førm — nøt évén håshéd.
privacy-never-result = Thé ånswér. Cømpütéd ïnsïdé éåch brøwsér, névér sént tø üs. Øür récørds såy å Søündïng cømplétéd — névér whåt ït såïd.
privacy-never-context = Whåt thé déål ïs åbøüt. Nøthïng ïn å Søündïng åsks, ånd thé ïnvïté cårrïés nøné øf ït: yøü téll thé øthér pérsøn yøürsélf, ïn thé méssågé yøü sénd thé lïnk ïn. Thé øné plåcé yøü mïght téll üs ïs å réqüést før møré crédïts; wé kéép whåt yøü wrïté théré üntïl yøü délété yøür åccøünt.
privacy-passing-title = Whïlé å Søündïng rüns
privacy-passing-relay = Øür sérvér påssés thé éncryptéd méssågés bétwéén yøür brøwsérs. Ït hølds thém ïn mémøry ønly, névér øn dïsk ør ïn å løg, ånd drøps thém wïthïn thé høür.
privacy-passing-no-analytics = Séssïøn pågés cårry nø thïrd-pårty ånålytïcs ør érrør répørtïng.
privacy-store-title = Whåt wé dø støré, ånd før høw løng
privacy-store-session = Før éåch Søündïng, øür sérvér kééps: ïts ïd ånd ståté, whïch sïdé hølds thé céïlïng, tïméståmps, høw måny åttémpts ït tøøk, whïch åttémpt (ïf åny) réåchéd thé cømpårïsøn's låst stép, sø å drøppéd øné énds ïnstéåd øf stårtïng øvér, ånd thé åccéss kéys, støréd ønly ås håshés. Délétéd 30 dåys åftér thé Søündïng énds, ør 7 dåys ïf ït éxpïréd ør wås névér sét üp. Thé åccøünt sïdé, béløw, kééps å løngér récørd øf whïch åccøünt stårtéd éåch Søündïng.
privacy-store-outcome = Å récørd øf høw éåch Søündïng éndéd: thé øütcømé, høw måny åttémpts ït tøøk, whéthér éåch sïdé cønfïrméd ït fïnïshéd, ånd å håsh øf thé méssågés (å fïngérprïnt thåt révéåls nøthïng åbøüt thé nümbérs). Képt 30 dåys, tø séttlé dïspütés ånd réfünds, thén délétéd.
privacy-store-logs = Øpéråtïønål løgs, képt 7 dåys: cønnéctïøns, chångés ïn éåch Søündïng's ståté (tåggéd wïth ïts ïd), whéthér chéck wørds wéré répørtéd ås måtchïng, érrørs, ånd øür åccøünt sérvïcé's lïnés, whïch cårry åccøünt ïds ånd Søündïng ïds tøgéthér. ÏP åddréssés åré shørténéd béføré théy åré wrïttén. Å sïgn-ïn émåïl thåt fåïls tø sénd ïs løggéd wïth thé récïpïént's måïl prøvïdér whén ït ïs å lårgé øné (gmåïl.cøm, såy), névér thé åddréss. Thé chéck wørds tråvél ïn thé pårt øf thé lïnk åftér thé #, whïch brøwsérs névér sénd, sø théy cån't åppéår héré; thé lïnk's åccéss kéy døés réåch øür sérvér, ånd ïs støréd ønly ås å håsh. Øür høst's nétwørk édgé séés yøür füll ÏP åddréss béføré ït réåchés üs, ånd wé døn't cøntrøl whåt ït kééps.
privacy-store-browser-language = Thé långüågé yøü pïck åt thé tøp øf thé pågé, ïf yøü pïck øné, ståys ïn yøür brøwsér ånd névér réåchés üs. Cléår thïs sïté's dåtå ånd ït ïs gøné.
privacy-store-browser-appearance = Yøür lïght ør dårk mødé chøïcé ïs képt thé såmé wåy, ïn yøür brøwsér ønly, ïf yøü pïck øné ïnstéåd øf léåvïng ït tø yøür systém.
privacy-store-browser-setup = Whïlé yøü'ré séttïng üp å Søündïng, yøür brøwsér kééps ïts détåïls (ïts lïnk ånd åccéss kéys, thé chéck wørds, ånd whéthér yøü chøsé céïlïng ør fløør) ïn thïs sïté's størågé, sø sïgnïng ïn døésn't løsé thém. Théy'ré délétéd whén sétüp fïnïshés ør whén yøü dïscård ït frøm thé måïn pågé; ïf yøü léåvé sétüp ünfïnïshéd, théy ståy üntïl thén. Thé chéck wørds ïn ït névér réåch üs. Ïf yøü tåké pårt ïn å Søündïng, yøür brøwsér tåb kééps twø thïngs før ït üntïl thé tåb ïs cløséd: høw måny tïmés thé chéck wørds fåïléd, ånd whéthér ït ålréådy sént ïts pårt øf thé ånswér, sø réløådïng thé pågé cån't stårt thé cømpårïsøn øvér.
privacy-sign-in-title = Ïf yøü sïgn ïn
privacy-sign-in-only-creator = Ønly thé pérsøn whø créåtés å Søündïng sïgns ïn. Thé pérsøn théy ïnvïté névér døés: théy øpén thé lïnk ånd gø, ånd wé névér åsk whø théy åré.
privacy-sign-in-email = Yøür émåïl åddréss, øncé yøü sénd ït frøm thé sïgn-ïn bøx. Wé üsé ït tø sénd yøü sïgn-ïn lïnks ånd tø kéép yøür crédïts wïth yøür åccøünt, ånd wé sénd nøthïng élsé tø ït. Sïgn-ïn émåïls gø øüt thrøügh Résénd, thé cømpåny thåt délïvérs øür måïl, sø Résénd håndlés yøür åddréss ånd thé lïnk ïn thåt émåïl. Wé gïvé thém tø nø øné élsé.
privacy-sign-in-ledger = Å crédït lédgér: øné lïné éåch tïmé crédïts åré åddéd tø yøür åccøünt, ånd øné éåch tïmé å Søündïng üsés å crédït, nåmïng thåt Søündïng (ånd thé ÅPÏ kéy, ïf å prøgråm stårtéd ït). Sø thé lédgér lïnks yøür åccøünt tø évéry Søündïng ït stårtéd. Ït névér récørds whåt å Søündïng wås åbøüt, whø élsé wås ïn ït, ør thé ånswér.
privacy-sign-in-tokens = Sïgn-ïn lïnks ånd séssïøns, képt ønly ås håshés wé cån't révérsé. Å lïnk éxpïrés ïn fïftéén mïnütés ånd wørks øncé; å séssïøn éxpïrés ïn thïrty dåys. Bøth åré délétéd øn å schédülé. Yøür brøwsér kééps yøür séssïøn ïn thïs sïté's størågé; sïgnïng øüt délétés ït théré ånd øn øür sïdé stråïght åwåy.
privacy-sign-in-api-keys = ÅPÏ kéys, ïf yøür åccøünt hås åny: thé nåmé ït wås gïvén, whén ït wås mådé ånd by whøm, thé låst dåy ït wås üséd, ånd whén ït wås révøkéd. Thé kéy ïtsélf ïs képt ønly ås å håsh wé cånnøt révérsé. Å kéy døés nøt éxpïré; ït støps wørkïng whén ït ïs révøkéd, ånd ït ståys øn récørd, révøkéd, ås løng ås thé åccøünt døés, bécåüsé yøür lédgér nåmés thé kéy béhïnd éåch Søündïng ït stårtéd.
privacy-sign-in-feedback = Ïf yøü åsk før møré crédïts: whåt yøü wrøté, høw måny yøü åskéd før, ånd whén. Thé pérsøn whø rüns Søündïng réåds ït; thåt ïs thé whølé systém før nøw.
privacy-sign-in-retention = Yøür åccøünt, ïts lédgér ånd ånythïng yøü sént üs åré képt ås løng ås thé åccøünt éxïsts. Tø délété ït, üsé Délété my åccøünt øn thé måïn pågé whïlé sïgnéd ïn, ør wrïté tø prïvåcy@thésøündïng.sïté frøm thé såmé åddréss. Yøür émåïl åddréss ånd sïgn-ïns åré délétéd åt øncé, yøür ÅPÏ kéys åré révøkéd ånd théïr nåmés éråséd, ånd thé wørds øf yøür méssågés åré éråséd. Thé lédgér ståys, ündér ån åccøünt ïd wïth nø åddréss åttåchéd, bécåüsé wé nééd å récørd øf crédïts gråntéd ånd üséd thåt cån't bé réwrïttén.
privacy-deletion-title = Høw délétïøn wørks
privacy-deletion-sweeper = Délétïøn ïs å schédüléd hård délété, nøt å hïddén flåg. Åccøünt récørds åré thé øné thïng nø tïmér délétés: wé kéép thém whïlé yøür åccøünt éxïsts, bécåüsé théy récørd thé crédïts wé øwé yøü. Wé båck üp åccøünt récørds, éncryptéd, ånd délété éåch båcküp åftér 14 dåys, sø å délétéd åccøünt ør ån éxpïréd sïgn-ïn récørd ïs gøné frøm évéry båcküp wïthïn 14 dåys. Séssïøn récørds åré nøt båckéd üp. Sépåråtély, øür høst cøpïés thé sérvér's dïsk før düråbïlïty, ånd wé døn't cøntrøl høw løng ït kééps thåt cøpy.
privacy-honesty-title = Whåt wé døn't clåïm
privacy-honesty-logs = Wé døn't clåïm thåt nøthïng ïs løggéd: wé løg whåt thé séctïøns åbøvé déscrïbé.
privacy-honesty-cheating = Wé døn't clåïm wé cøüldn't mïsbéhåvé. Thé cømpårïsøn rüns ïn yøür brøwsérs, nøt øn øür sérvér.

## security
## The public security-model page at /about/security — the privacy page's companion:
## design guarantees and honest limitations, from docs/protocol.md
## §3/§6/§7. Standing embargo: no "even we can't sit in the middle" claim
## anywhere before the external review (docs/protocol.md §6, §8) — the
## embargo line itself is test-pinned,
## like the vetoes (tests/vetoes.rs).

security-title = Sécürïty mødél
security-intro = Twø brøwsérs cømpåré nümbérs üsïng å cryptøgråphïc prøtøcøl (gårbléd cïrcüïts) thåt kééps éåch nümbér prïvåté frøm évéryøné élsé, ïnclüdïng üs. Thïs pågé såys whåt thé désïgn güåråntéés, whåt ït døésn't, ånd whåt håppéns whén søméthïng gøés wrøng.
security-threat-title = Whø cøüld séé whåt
security-threat-counterparty = Thé øthér pérsøn. Théy cån støp thé cømpårïsøn, ånd thé pérsøn whø créåtéd thé Søündïng cån støp ït åftér sééïng thé ånswér, béføré yøü séé ït (séé béløw). Thé cømpårïsøn ïs désïgnéd sø théy cån't léårn yøür nümbér ør chångé yøür ånswér, büt ït ïsn't yét hårdénéd ågåïnst søméøné whø chångés théïr brøwsér's cødé, sø før nøw üsé ït whéré å wrøng ånswér, ør thé øthér pérsøn léårnïng yøür nümbér, wøüld cøst lïttlé.
security-threat-relay-honest = Øür sérvér, évén ïf ït réåds évéry méssågé thåt påssés thrøügh ït. Ït séés séåléd méssågés ånd thé éxchångé thåt séåléd thém, sø ït cån't léårn éïthér nümbér ør thé ånswér; thé ånswér ïs ønly évér cømpütéd ïn yøür brøwsérs. Ït døés séé whø cønnéctéd ånd whén, méssågé sïzés, høw får éåch cømpårïsøn gøt, ånd whéthér yøür brøwsérs répørtéd thåt thé chéck wørds måtchéd.
security-threat-relay-malicious = Øür sérvér tryïng tø pøsé ås øné øf yøü tø thé øthér. Tø dø thåt ït wøüld håvé tø güéss yøür chéck wørds, lïvé, béføré éïthér øf yøü éntérs å nümbér, øné güéss pér try. Évéry try cøünts ågåïnst tén, whéthér ït fåïls vïsïbly ør jüst løøks lïké å drøppéd cønnéctïøn, ånd åftér tén yøür brøwsér tåb støps thé Søündïng. Béyønd thåt, ït cån ønly gét cåüght ør réfüsé tø cårry yøür méssågés. Thåt åssümés thé pågé's cødé ïs thé püblïshéd cødé: øür sérvér sénds yøü thé pågé tøø, ånd nøbødy øütsïdé cån chéck thåt yét.
security-threat-network = Søméøné lïsténïng øn thé nétwørk bétwéén yøür brøwsér ånd øür sérvér. Thåt cønnéctïøn ïs éncryptéd (TLS, ås øn åny sécüré wébsïté), ånd thé cømpårïsøn's méssågés ïnsïdé ït åré séåléd ågåïn ågåïnst réådïng ånd tåmpérïng.
security-threat-address = Yøür nétwørk åddréss. Ïn å høstéd Søündïng évérythïng gøés thrøügh øür sérvér, sø thé øthér pérsøn névér léårns yøür åddréss. Øür sérvér døés, ås åny wébsïté døés; thé prïvåcy pågé såys whåt wé kéép, ånd før høw løng. Å fréé Søündïng cønnécts yøür brøwsérs dïréctly, sø théré éåch øf yøü géts thé øthér's åddréss.
security-threat-repeat = Søméøné rünnïng Søündïng åftér Søündïng ågåïnst thé såmé pérsøn. Éåch yés ør nø ïs ïtsélf ïnførmåtïøn: by chångïng théïr nümbér évéry tïmé, théy cån nårrøw døwn yøürs, røüghly hålvïng thé rångé wïth éåch ånswér. Øné Søündïng gïvés øné ånswér. Ånøthér ånswér tåkés ånøthér Søündïng: å néw crédït øn thé høstéd vérsïøn, å néw lïnk øn thé fréé øné, ånd éåch tïmé yøü håvé tø éntér yøür nümbér ågåïn. Ïf søméøné kééps åskïng før ånøthér øné, åsk why.
security-words-title = Høw yøür chéck wørds kéép øür sérvér hønést
security-words-explainer = Béføré éïthér øf yøü typés å nümbér, bøth øf yøü cønfïrm thé chéck wørds. Yøür brøwsérs üsé thém, wïthøüt séndïng thém, tø ågréé øn å kéy thåt ønly søméøné wïth thé såmé wørds cån måké, ånd thåt kéy séåls évéry méssågé øf thé cømpårïsøn. Ïf thé wørds døn't måtch, thé Søündïng støps béføré åny nümbér ïs üséd. Süggéstéd wørds åré råndøm; wørds yøü måké üp yøürsélvés åré ønly ås strøng ås théy åré hård tø güéss.
security-honest-limitation = Ïn thé défåült sétüp thé chéck wørds tråvél ïn yøür ïnvïté lïnk, ïn thé pårt åftér thé #, whïch brøwsérs névér sénd tø åny sérvér. Thåt kééps thém frøm üs. Ït døésn't kéép thém frøm ånyøné whø cån réåd thé méssågé thé lïnk tråvélléd ïn: å måïl prøvïdér, å wørkspåcé ådmïn, søméøné ït wås førwårdéd tø. Ønly wørds såïd øüt løüd, øn å cåll ør ïn pérsøn, cløsé thåt gåp, whïch ïs why yøü cån léåvé thém øüt øf thé lïnk.
security-fairness-title = Ïf øné sïdé léåvés åt thé låst sécønd
security-fairness-explainer = Ïn å twø-pårty cømpütåtïøn lïké thïs øné, øné sïdé ålwåys géts thé ånswér å mømént béføré thé øthér, ånd cøüld léåvé wïthøüt påssïng ït øn. Wé cån't prømïsé å sïmültånéøüs révéål, sø wé téll yøü whïch sïdé ït ïs: thé pérsøn whø créåtéd thé Søündïng ålwåys léårns fïrst. Ïf thé cønnéctïøn fåïls béføré thé cømpårïsøn géts thåt får, ït cån stårt ågåïn, ånd yøü'll bøth bé åskéd før yøür nümbérs ågåïn; nøthïng wås révéåléd. Øncé ït géts thåt får théré åré nø møré trïés: ïf théy léåvé wïthøüt påssïng thé ånswér øn, yøü'ré tøld thåt théy måy håvé séén ït ånd yøü håvén't, ånd thåt Søündïng ïs øvér.
security-claims-title = Whåt wé døn't clåïm
security-claims-no-interception = Thåt thé chéck wørds åré képt frøm évéryøné. Ïn thé défåült sétüp théy'ré képt frøm üs (åbøvé), nøt frøm ånyøné whø cån ålréådy réåd thé méssågé yøür ïnvïté lïnk tråvélléd ïn; ønly wørds såïd øüt løüd cløsé thåt gåp.
security-claims-no-simultaneous = Å sïmültånéøüs révéål. Øné sïdé léårns fïrst (séé "Ïf øné sïdé léåvés åt thé låst sécønd" åbøvé); wé téll yøü whïch sïdé ïnstéåd øf préténdïng øthérwïsé.
security-claims-detectable-not-guaranteed = Thåt wé cøüldn't mïsbéhåvé. Åt thé énd øf éåch Søündïng bøth brøwsérs shøw å résült fïngérprïnt; ïf thé wørds øn thé twø scrééns døn't måtch, døn't rély øn thé ånswér.

## howPage
## The "How it works" page (web/how/): its shell, the walk's controls, and
## what the overview and the detailed walk share. The page is plain files
## with no wasm: the emit bin also writes the how-* entries to
## web/how/copy.en.js, which the page reads (the copy crate's currency test
## keeps it current). The walks are illustrations: what they show of the
## protocol is drawn from docs/architecture.md §1, docs/protocol.md §4, §6
## and §7, docs/product.md §2 and docs/free-tier.md; the names, words and
## numbers in them are made up, and the page says so (how-page-examples).

how-page-title = Høw ït wørks
how-page-lede = Twø péøplé éåch typé å nümbér. Théïr brøwsérs wørk øüt tøgéthér whéthér å déål ïs pøssïblé, ånd néïthér pérsøn séés thé øthér's nümbér.
how-page-view-label = Vïéw
how-page-view-overview = Øvérvïéw
how-page-view-detailed = Détåïléd
how-page-version-label = Vérsïøn
how-page-version-hosted = Høstéd
how-page-version-free = Fréé
how-page-legend-label = Légénd
how-page-legend-clear = å réqüést thé sérvér réåds (øvér HTTPS)
how-page-legend-note = å nøté tø thé sérvér, nøthïng sécrét
how-page-legend-opaque = håndshåké vålüés, üséléss wïthøüt thé wørds
how-page-legend-sealed = å løckéd méssågé: ønly thé twø brøwsérs cån øpén ït
how-page-legend-bit = å réål bït (1, 0)
how-page-legend-masked = å måskéd bït
how-page-reduced-motion = Yøür dévïcé åsks før rédücéd møtïøn, sø nøthïng ånïmåtés: Plåy ånd Néxt shøw éåch stép's énd ståté.
how-page-examples = Thé nåmés, wørds ånd nümbérs héré åré éxåmplés. Thé ørdér øf événts, ånd whø séés whåt, åré réål.
how-page-press-play = Préss Plåy, ør pïck å stép.
how-page-restart = Réstårt
how-page-restart-hint = Stårt ågåïn frøm thé fïrst stép
how-page-back = Båck
how-page-back-hint = Prévïøüs stép
how-page-play = Plåy
how-page-pause = Påüsé
how-page-replay = Réplåy
how-page-play-hint = Plåy ør påüsé
how-page-next = Néxt
how-page-next-hint = Néxt stép
how-page-speed = Spééd
how-page-step-of = stép { $step } øf { $count }
how-page-app-loaded = åpp løådéd
how-page-answer-yes = Yés: å déål ïs pøssïblé.
how-page-part-connecting = Cønnéctïng
how-page-part-comparing = Cømpårïng

## howOverview
## The overview: four plain steps per part, no protocol names, for
## someone who wants the shape rather than the mechanism. Its claims stay
## inside the detailed walk's: the check-words line is the create form's
## own claim (create-form-code-hint-linked), never a claim that nobody
## can be in between (tests/vetoes.rs).

how-overview-hosted-label = Twø péøplé géttïng cønnéctéd thrøügh øür sérvér, thén cømpårïng nümbérs
how-overview-free-label = Twø péøplé géttïng ïntrødücéd ånd cønnéctéd dïréctly, thén cømpårïng nümbérs
how-overview-hosted-intro = Høw å Søündïng wørks frøm stårt tø fïnïsh: géttïng cønnéctéd, thén cømpårïng thé nümbérs.
how-overview-free-intro = Høw å Søündïng wørks frøm stårt tø fïnïsh øn thé fréé vérsïøn: géttïng cønnéctéd, thén cømpårïng thé nümbérs.
how-overview-part-connecting = Géttïng cønnéctéd
how-overview-part-comparing = Cømpårïng thé nümbérs
how-overview-box-you = Yøü
how-overview-box-them = Thé øthér pérsøn
how-overview-box-server = Øür sérvér
how-overview-box-server-sub = thésøündïng.sïté
how-overview-box-services = Püblïc sérvïcés
how-overview-box-services-sub = thé åpp, ïntrødüctïøns
how-overview-wire-link = å téxt, ån émåïl, å chåt…
how-overview-wire-direct = dïréct cønnéctïøn
how-overview-make-title = Måké å lïnk
how-overview-make-text-hosted = Yøür brøwsér døwnløåds thé Søündïng åpp frøm øür sérvér. Thé åpp døés thé cømpårïng, rïght théré øn yøür dévïcé. Yøü såy whïch sïdé yøü'ré øn, büyïng ør séllïng, ånd øür sérvér gïvés yøü å lïnk før thïs øné Søündïng.
how-overview-make-text-free = Yøür brøwsér døwnløåds thé Søündïng åpp frøm fréé püblïc sérvïcés. Thé åpp døés thé cømpårïng, rïght théré øn yøür dévïcé. Yøü såy whïch sïdé yøü'ré øn, büyïng ør séllïng, ånd yøür brøwsér måkés thé lïnk ïtsélf, thén chécks ïn wïth thé sérvïcés thåt wïll ïntrødücé thé twø brøwsérs ïn å mømént.
how-overview-pkt-get-app = gét thé åpp
how-overview-pkt-app = åpp
how-overview-pkt-make-link = måké å lïnk
how-overview-pkt-link = lïnk
how-overview-pkt-checking-in = chéckïng ïn
how-overview-link-ready = Lïnk réådy tø sénd
how-overview-send-title = Sénd ït yøür wåy
how-overview-send-text = Sénd thé lïnk høwévér yøü ålréådy tålk tø thém: å téxt, ån émåïl, å chåt. Ït hølds whåt théïr brøwsér nééds tø jøïn, ånd å shørt phråsé øf chéck wørds. Øpénïng ït døwnløåds thé såmé åpp tø théïr brøwsér, frøm thé såmé plåcé.
how-overview-opened = Øpénéd thé lïnk
how-overview-meet-title = Méét åt øür sérvér
how-overview-meet-text = Bøth brøwsérs cønnéct tø øür sérvér, whïch påssés méssågés bétwéén thém. Évérythïng ït påssés ïs løckéd, ånd ønly yøür twø brøwsérs håvé thé kéy.
how-overview-introduced-title = Gét ïntrødücéd
how-overview-introduced-text = Thé püblïc sérvïcés påss å féw løckéd méssågés sø thé twø brøwsérs cån fïnd éåch øthér. Thén théy cønnéct dïréctly, ånd thé sérvïcés åré øüt øf thé pïctüré.
how-overview-introduced-address = Cønnéctïng dïréctly méåns éåch brøwsér léårns thé øthér's ïntérnét åddréss. Thé høstéd vérsïøn påssés évérythïng thrøügh øür sérvér ïnstéåd.
how-overview-pkt-hello = héllø
how-overview-pkt-here = héré Ï åm
how-overview-passing = Påssïng méssågés
how-overview-connected = Cønnéctéd
how-overview-connected-directly = Cønnéctéd dïréctly
how-overview-words-title = Chéck thé wørds
how-overview-words-text = Bøth scrééns shøw thé såmé chéck wørds. Yøür brøwsérs cønfïrm théy høld thé såmé wørds wïthøüt évér séndïng thém. Måtchïng wørds méån yøü'ré cønnéctéd tø whøévér hås thé såmé wørds.
how-overview-same-words = ✓ Såmé wørds
how-overview-ready-title = Réådy tø cømpåré
how-overview-ready-text = Yøü'ré cønnéctéd, ånd thé lïnk hås døné ïts jøb. Nøw thé nümbérs.
how-overview-aside-title = Thé püblïc sérvïcés stép åsïdé
how-overview-aside-text = Yøü'ré cønnéctéd dïréctly, sø thé püblïc sérvïcés håvé døné théïr jøb ånd stép øüt øf thé pïctüré. Nøw thé nümbérs.
how-overview-numbers-title = Typé yøür nümbérs
how-overview-numbers-text = Éåch øf yøü typés å nümbér: thé møst yøü'd påy, ør thé léåst yøü'd åccépt. Ït névér léåvés yøür dévïcé ïn réådåblé førm.
how-overview-stays = ønly scråmbléd pïécés léåvé
how-overview-pieces-title = Trådé scråmbléd pïécés
how-overview-pieces-text-hosted = Yøür brøwsérs türn thé nümbérs ïntø scråmbléd pïécés ånd trådé thém. Å pïécé øn ïts øwn méåns nøthïng, tø thé øthér brøwsér ånd tø ånyøné élsé, øür sérvér ïnclüdéd.
how-overview-pieces-text-free = Yøür brøwsérs türn thé nümbérs ïntø scråmbléd pïécés ånd trådé thém. Å pïécé øn ïts øwn méåns nøthïng, tø thé øthér brøwsér ånd tø ånyøné élsé.
how-overview-their-pieces = Théïr pïécés: { $pieces }
how-overview-work-title = Wørk ït øüt tøgéthér
how-overview-work-text = Følløwïng thé såmé püblïc récïpé, thé twø brøwsérs cømbïné thé pïécés tø ånswér øné qüéstïøn: ïs thé møst øné sïdé wøüld påy åt léåst thé léåst thé øthér wøüld åccépt?
how-overview-work-unscrambled = Néïthér brøwsér évér ünscråmblés thé øthér's nümbér.
how-overview-working = Wørkïng ït øüt
how-overview-answer-title = Séé thé ånswér
how-overview-answer-text = Yøü bøth séé thé ånswér, ånd ønly thé ånswér: nøt thé øthér nümbér, ånd nøt høw får åpårt yøü åré.
how-overview-answer-server = Øür sérvér påsséd thé méssågés åløng ånd névér såw éïthér nümbér ør thé ånswér.
how-overview-saw-neither = Såw néïthér nümbér

## howDetailed
## The detailed walk: every message, and who can read it. On hosted, the
## two services are one site to a browser and two compartments inside it,
## named as the site's own copy names them: the account side and the
## Soundings service, "the relay" after its first mention (privacy.*,
## security.*). The account side's separation is docs/architecture.md §1;
## the handshake and its guess budget docs/protocol.md §6; the release and
## the partial outcome §7; the free tier's pairing docs/free-tier.md. The
## frame meter's totals are docs/protocol.md §4's measurements.

how-detailed-hosted-label = Å høstéd Søündïng frøm stårt tø fïnïsh: cønnéctïng thrøügh thé rélåy, thén cømpårïng
how-detailed-free-label = Å fréé Søündïng frøm stårt tø fïnïsh: ïntrødücéd, cønnéctéd dïréctly, thén cømpårïng
how-detailed-hosted-intro = Å høstéd Søündïng frøm stårt tø fïnïsh: høw thé twø brøwsérs cønnéct thrøügh øür sérvér, thén høw théy cømpåré théïr nümbérs.
how-detailed-free-intro = Å fréé Søündïng frøm stårt tø fïnïsh: püblïc sérvïcés ïntrødücé thé twø brøwsérs, whïch cønnéct dïréctly ånd thén cømpåré théïr nümbérs. Wé rün nø sérvér før ït.
how-detailed-box-initiator = Ïnïtïåtør's brøwsér
how-detailed-box-respondent = Réspøndént's brøwsér
how-detailed-box-joiner = Jøïnér's brøwsér
how-detailed-box-site = thésøündïng.sïté
how-detailed-box-soundings = Søündïngs
how-detailed-box-soundings-sub = rélåyd
how-detailed-box-accounts = åccøünts
how-detailed-box-accounts-sub = åccøüntïngd
how-detailed-box-map = tåïlcåt.dév
how-detailed-box-map-sub = thé DÉRP måp
how-detailed-box-derp = DÉRP
how-detailed-box-stun = STÜN
how-detailed-box-stun-sub = { $provider }: théïr pïck
how-detailed-box-page-host = pågé høst
how-detailed-box-page-host-sub = åny ståtïc høst
how-detailed-wire-https = HTTPS
how-detailed-wire-websocket = WébSøckét
how-detailed-wire-own-channel = thé Ïnïtïåtør's øwn chånnél: chåt, émåïl, téxt
how-detailed-wire-direct = dïréct dåtå chånnél (WébRTC)
how-detailed-role-ceiling = Rølé: Ï håvé å céïlïng
how-detailed-no-link = Nø lïnk yét
how-detailed-check-words = Chéck wørds: { $words }
how-detailed-pkt-page = pågé + WébÅssémbly
how-detailed-make-title = Måké thé Søündïng
how-detailed-make-text-download = Thé Ïnïtïåtør's brøwsér løåds thé pågé frøm thésøündïng.sïté, åløng wïth thé WébÅssémbly thåt wïll dø thé cømpårïng. Thåt døwnløåd ïs thé cødé tø chéck: ït cømés frøm thé såmé sïté thåt rüns thé Søündïngs sérvïcé (thé rélåy).
how-detailed-make-text-create = Thé Ïnïtïåtør pïcks å rølé ånd préssés thé büttøn. Théïr brøwsér åsks thé rélåy tø créåté å Søündïng ånd géts båck å lïnk ånd å créåtør kéy. Thé néw Søündïng ïs å dråft: ïnért üntïl ït ïs påïd før. Thé chéck wørds åré mådé ïn thé Ïnïtïåtør's øwn brøwsér, ånd nø sérvér évér séés thém.
how-detailed-pkt-get-root = GÉT /
how-detailed-pkt-create = créåté
how-detailed-relay-draft = Søündïng { $id }: dråft
how-detailed-pkt-link = lïnk + créåtør kéy
how-detailed-link = Lïnk: /s/{ $id }#…
how-detailed-pay-title = Påy før ït
how-detailed-pay-text-one-site = Tø å brøwsér, thé åccøünt sïdé ånd thé rélåy åré øné sïté, thésøündïng.sïté. Ïnsïdé, théy åré sépåråté sérvïcés wïth sépåråté dåtåbåsés thåt cånnøt réåd éåch øthér.
how-detailed-pay-text-settle = Thé Ïnïtïåtør's åccøünt spénds øné crédït. Thé åccøünt sïdé thén télls thé rélåy thåt Søündïng { $id } ïs påïd, ånd thåt ïd ïs thé ønly thïng thåt crøssés bétwéén thém. Thé rélåy névér léårns whø påïd.
how-detailed-pay-text-respondent = Thé Réspøndént névér tøüchés thé åccøünt sïdé.
how-detailed-pkt-spend = spénd 1 crédït
how-detailed-ledger = Crédït lédgér: −1
how-detailed-pkt-settle = séttlé { $id }
how-detailed-relay-paid = Søündïng { $id }: påïd
how-detailed-send-title = Sénd thé lïnk
how-detailed-send-text-fragment = Thé Ïnïtïåtør sénds thé lïnk høwévér théy lïké. Thé pårt åftér # cårrïés thé Réspøndént's jøïn sécrét ånd thé chéck wørds.
how-detailed-send-text-open = Øpénïng thé lïnk, thé Réspøndént's brøwsér åsks thésøündïng.sïté før /s/{ $id } ånd géts thé såmé pågé ånd WébÅssémbly. Thé pårt åftér # ståys ïn thé brøwsér: brøwsérs névér sénd ït tø åny sérvér. Béføré ånythïng rüns, thé Réspøndént séés théïr rølé ånd whåt wïll ånd wøn't bé révéåléd.
how-detailed-pkt-invite = /s/{ $id }#sécrét.wørds
how-detailed-opened = Øpénéd /s/{ $id }
how-detailed-pkt-get-join = GÉT /s/{ $id }
how-detailed-fragment = #jøïn sécrét, chéck wørds
how-detailed-role-floor = Yøür rølé: yøü håvé å fløør
how-detailed-join-title = Bøth cønnéct
how-detailed-join-text = Bøth brøwsérs øpén å WébSøckét tø thé rélåy, éåch wïth ïts øwn tøkén: thé Ïnïtïåtør's créåtør kéy, thé Réspøndént's jøïn sécrét. Thé rélåy püts thém ïn øné røøm ånd førwårds whåtévér øné sénds tø thé øthér.
how-detailed-pkt-join-creator = jøïn: créåtør kéy
how-detailed-initiator-here = Ïnïtïåtør: héré
how-detailed-waiting = Wåïtïng før thé øthér pérsøn
how-detailed-pkt-join-secret = jøïn: jøïn sécrét
how-detailed-respondent-here = Réspøndént: héré
how-detailed-both-here = Bøth héré
how-detailed-words-title = Chéck thé wørds
how-detailed-words-text-handshake = Éåch brøwsér rüns å påsswørd håndshåké (SPÅKÉ2) wïth thé chéck wørds ås thé påsswørd, thén prøvés ït gøt thé såmé kéy. Thé wørds thémsélvés névér gø øvér thé wïré.
how-detailed-words-text-guess = Wrøng wørds fåïl rïght héré, béføré ånyøné ïs åskéd før å nümbér. Å rélåy tryïng tø sït ïn thé mïddlé wøüld håvé tø güéss thé wørds, øné güéss pér håndshåké, ånd thé pågé løcks åftér 10 håndshåkés thåt dïd nøt cønfïrm.
how-detailed-checking = Chéckïng thé wørds…
how-detailed-pkt-spake = SPÅKÉ2
how-detailed-pkt-key-check = kéy chéck
how-detailed-sees-opaque = Séés: 4 øpåqüé fråmés
how-detailed-confirmed = ✓ Chéck wørds cønfïrméd
how-detailed-seal-title = Séål thé chånnél
how-detailed-seal-text-check = Thé håndshåké's kéy nøw séåls évéry fråmé énd tø énd. Thé fïrst séåléd fråmé éåch wåy ïs å fïngérprïnt øf thé cømpårïsøn cïrcüït, sø bøth sïdés knøw théy wïll rün thé såmé fünctïøn.
how-detailed-seal-text-relay = Thé rélåy størés ånd førwårds. Ït cån't réåd thé fråmés, ånd å réørdéréd ør réplåyéd fråmé ïs cåüght. Néxt: thé nümbérs.
how-detailed-pkt-circuit-check = cïrcüït chéck
how-detailed-sees-ciphertext = Séés: cïphértéxt ønly
how-detailed-sealed = Séåléd énd tø énd
how-detailed-aside-hosted-title = Thé åccøünt sïdé stéps åsïdé
how-detailed-aside-hosted-text = Thé cønnéctïøn ïs réådy. Thé åccøünt sïdé's pårt éndéd wïth thé påymént, ånd thé lïnk hås døné ïts jøb, sø bøth stép øüt øf thé pïctüré: thésøündïng.sïté ïs nøw jüst thé rélåy.
how-detailed-aside-hosted-relay = Frøm héré øn ït's thé twø brøwsérs ånd thé rélåy, whïch førwårds séåléd fråmés ït cån't réåd.
how-detailed-form-title = Fïll ïn thé førm
how-detailed-form-text-download = Thé Ïnïtïåtør's brøwsér løåds thé fréé pågé ånd ïts WébÅssémbly, thé cødé thåt wïll dø thé cømpårïng, frøm whérévér thé pågé ïs høstéd. Lïké åny wébsïté, thé høst séés thé åddréss thåt åskéd.
how-detailed-form-text-options = Thé Ïnïtïåtør pïcks å rølé ånd thé chéck wørds, ånd, ündér "Møré øptïøns", whø ïntrødücés thé brøwsérs ånd whïch STÜN sérvér théïr øwn brøwsér åsks. Thé défåülts åré Tåïlscålé's püblïc DÉRP sérvérs ånd Cløüdflåré's STÜN. Åpårt frøm løådïng thé pågé, nøthïng hås léft thé brøwsér yét.
how-detailed-pkt-get-page = GÉT thé pågé
how-detailed-saw-address = Såw théïr åddréss
how-detailed-introducer-tailscale = Ïntrødücér: Tåïlscålé's DÉRP
how-detailed-stun = STÜN: { $provider }
how-detailed-pick-title = Pïck ån ïntrødücér
how-detailed-pick-text-open = Thé Ïnïtïåtør préssés Shåré my åddréss ånd måké thé lïnk. Thé pågé dråws å råndøm tøkén, fétchés thé DÉRP måp, ånd øpéns å WébSøckét tø å sérvér ïn évéry régïøn åt øncé. Ït kééps thé fïrst tø øpén ånd cløsés thé rést. Évéry sérvér ït øpénéd hås séén thé Ïnïtïåtør's åddréss, nøt ønly thé øné ït képt.
how-detailed-pick-text-login = Ït løgs ïn tø thé képt sérvér ündér å kéy dérïvéd frøm thé tøkén. DÉRP røütés påckéts by kéy ånd størés nøthïng.
how-detailed-pkt-map-request = dérpmåp.jsøn
how-detailed-pkt-map = måp
how-detailed-pkt-open = øpén
how-detailed-kept = Képt
how-detailed-closed = Cløséd
how-detailed-pkt-login = løgïn: kéy frøm tøkén
how-detailed-free-link = Lïnk: { $link }
how-detailed-free-send-text-link = Thé lïnk nåmés thé DÉRP sérvér, thé tøkén ånd thé chéck wørds, åll åftér thé #, whïch brøwsérs névér sénd tø å sérvér. Ånyøné høldïng thé lïnk hølds thé tøkén, sø thé pågé åsks péøplé tø sénd ït thé wåy théy wøüld sénd ånythïng prïvåté.
how-detailed-free-send-text-open = Øpénïng thé lïnk løåds thé såmé pågé ånd WébÅssémbly frøm thé pågé høst; thé pårt åftér # ståys ïn thé brøwsér. Thé jøïnér's pågé réåds thé lïnk ånd shøws whåt préssïng wïll shåré, ånd wïth whïch DÉRP sérvér. Ündér "Møré øptïøns" thé jøïnér pïcks théïr øwn STÜN sérvér. Åpårt frøm løådïng thé pågé, nøthïng hås léft thé jøïnér's brøwsér.
how-detailed-opened-link = Øpénéd thé lïnk
how-detailed-saw-both = Såw bøth åddréssés
how-detailed-free-fragment = #høst/tøkén.chéck wørds
how-detailed-introducer = Ïntrødücér: { $host }
how-detailed-nothing-shared = Nøthïng shåréd yét
how-detailed-hello-title = Thé jøïnér såys héllø
how-detailed-hello-text-press = Thé jøïnér préssés Shåré my åddréss ånd cønnéct. Théïr pågé øpéns thé øné DÉRP sérvér thé lïnk nåmés, ündér å råndøm kéy ït thrøws åwåy åftérwårds, ånd sénds å séåléd héllø, répéåtéd évéry 3 sécønds üntïl ån øffér cømés båck.
how-detailed-hello-text-sealed = Thé héllø, thé øffér ånd thé ånswér åré séåléd wïth å kéy dérïvéd frøm thé tøkén. Thé DÉRP sérvér séés twø åddréssés, twø kéys, thé sïzés ånd tïmïng øf thréé méssågés, ånd thé åpp nåmé. Nøné øf thé cøntént.
how-detailed-pressed = Présséd: shåré my åddréss
how-detailed-saying-hello = Såyïng héllø évéry 3 s
how-detailed-pkt-hello = héllø
how-detailed-sees-sizes = Séés sïzés
how-detailed-theyre-here = Théy'ré héré. Cønnéctïng…
how-detailed-offer-title = Øffér ånd ånswér
how-detailed-offer-text-build = Ønly nøw døés thé Ïnïtïåtør büïld ïts péér cønnéctïøn. Ïts brøwsér åsks ïts STÜN sérvér før ïts püblïc åddréss, gåthérs ïts nétwørk åddréssés, ånd sénds thém ïn øné séåléd øffér, wïth ïts rølé ånd thé fréé prøtøcøl vérsïøn. Thé jøïnér døés thé såmé øn récéïvïng thé øffér ånd sénds båck å séåléd ånswér.
how-detailed-offer-text-stun = Å STÜN sérvér séés ønly thé åddréss øf thé brøwsér thåt åsks, whïch ïs why éåch pérsøn pïcks théïr øwn. Thé øffér ånd thé ånswér cårry éåch brøwsér's åddréss tø thé øthér.
how-detailed-pkt-my-address = my åddréss?
how-detailed-pkt-address = åddréss
how-detailed-gathered = Åddréssés gåthéréd
how-detailed-pkt-offer = øffér
how-detailed-got-offer = Gøt thé øffér
how-detailed-pkt-answer = ånswér
how-detailed-direct-title = Cønnéct dïréctly
how-detailed-direct-text-open = Thé dåtå chånnél øpéns stråïght bétwéén thé twø brøwsérs, ånd bøth cløsé théïr DÉRP søckét. Thé ïntrødücér ïs gøné, ånd nø sérvér øf øürs wås évér ïnvølvéd.
how-detailed-direct-text-trade = Éåch brøwsér nøw hås thé øthér's nétwørk åddréss. Thåt ïs whåt "Shåré my åddréss" méånt, ånd ït ïs thé trådé thé fréé tïér måkés: thé høstéd sérvïcé rélåys évéry Søündïng sø néïthér sïdé léårns thé øthér's åddréss.
how-detailed-connected-directly = ✓ Cønnéctéd dïréctly
how-detailed-has-joiner-address = Hås thé jøïnér's åddréss
how-detailed-has-initiator-address = Hås thé Ïnïtïåtør's åddréss
how-detailed-free-seal-title = Chéck thé wørds ånd séål
how-detailed-free-seal-text-same = Frøm héré thé cryptøgråphy ïs thé såmé ås øn høstéd, øvér å dïfférént pïpé: thé SPÅKÉ2 håndshåké øn thé chéck wørds, thé kéy chéck, thén thé cïrcüït chéck ås thé fïrst séåléd fråmé. Thé wørds névér crøss thé wïré, ånd wrøng wørds støp évérythïng béføré ånyøné ïs åskéd før å nümbér.
how-detailed-free-seal-text-lockout = Wïth nø rélåy tø kéép cøünt, thé jøïnér's øwn brøwsér cåps thé åttémpts whïlé thé pågé ståys øpén. Néxt: thé nümbérs, øvér thé dïréct chånnél.
how-detailed-aside-free-title = Thé ïntrødücérs stép åsïdé
how-detailed-aside-free-text = Thé cønnéctïøn ïs réådy. Thé DÉRP sérvér wås cløséd thé mømént thé chånnél øpénéd, ånd thé pågé høst, thé DÉRP måp ånd thé STÜN sérvérs wéré éåch åskéd øncé, sø théy åll stép øüt øf thé pïctüré.
how-detailed-aside-free-alone = Frøm héré øn ït's jüst thé twø brøwsérs.
how-detailed-relay-running = Søündïng { $id }: rünnïng
how-detailed-meter-relay = førwårdéd: ≈ { $frames } fråmés, { $kilobytes } KB
how-detailed-meter-direct = øn thé wïré: ≈ { $frames } fråmés, { $kilobytes } KB
how-detailed-numbers-title = Éåch éntérs å nümbér
how-detailed-numbers-text = Éåch pérsøn typés å nümbér ïntø théïr øwn brøwsér. Ït névér léåvés thé dévïcé ås å nümbér: ønly måskéd bïts crøss, ånd théy løøk lïké cøïn flïps. Thé brøwsér türns ït ïntø 32 bïts, dråwn héré løwést bït fïrst.
how-detailed-your-ceiling = Yøür céïlïng: { $number }
how-detailed-your-floor = Yøür fløør: { $number }
how-detailed-random-title = Måké shåréd råndømnéss
how-detailed-random-text = Béføré åny nümbér ïs üséd, thé twø brøwsérs måké cørrélåtéd råndømnéss tøgéthér: å råndøm måsk før évéry wïré øf thé cïrcüït, wïth MÅCs méånt tø cåtch éïthér sïdé tåmpérïng wïth ït. Théré ïs nø trüstéd déålér, nøt üs ånd nøt ånyøné élsé. Thïs ïs thé chåttïést pårt, åbøüt 35 røünd trïps.
how-detailed-random-text-garble-hosted = Thé Réspøndént ålsø gårblés thé cïrcüït's 32 ÅND gåtés ånd sénds thé tåblés. Nøné øf thïs dépénds øn thé nümbérs.
how-detailed-random-text-garble-free = Thé jøïnér ålsø gårblés thé cïrcüït's 32 ÅND gåtés ånd sénds thé tåblés. Nøné øf thïs dépénds øn thé nümbérs.
how-detailed-pkt-tables = gårbléd ÅND tåblés
how-detailed-masks-ready = Måsks ånd MÅCs: réådy
how-detailed-mask-title = Måsk thé bïts
how-detailed-mask-text-hosted = Éåch brøwsér XØRs évéry bït øf ïts nümbér wïth å måsk ønly ït cån rémøvé: Λ = x ⊕ λ. Whåt crøssés løøks lïké cøïn flïps, tø thé øthér brøwsér ånd tø thé rélåy.
how-detailed-mask-text-free = Éåch brøwsér XØRs évéry bït øf ïts nümbér wïth å måsk ønly ït cån rémøvé: Λ = x ⊕ λ. Whåt crøssés løøks lïké cøïn flïps, tø thé øthér brøwsér ånd tø ånyøné wåtchïng thé wïré.
how-detailed-mask-simplified = Sïmplïfïéd: thé réål éxchångé ålsø hånds thé Ïnïtïåtør, whø évålüåtés, å kéy før éåch måskéd bït.
how-detailed-pkt-masked = måskéd bïts
how-detailed-their-bits = Théïr bïts, måskéd:
how-detailed-evaluate-title = Évålüåté thé cïrcüït
how-detailed-evaluate-text-chain = Thé cømpårïsøn ïs å chåïn øf 32 ÅND gåtés, øné pér bït, løwést bït fïrst. Thé cårry thåt cømés øüt øf thé tøp ïs thé ånswér, ånd å tïé cøünts ås å déål.
how-detailed-evaluate-text-local = Thé Ïnïtïåtør évålüåtés thé gårbléd gåtés øn ïts øwn, wïth nø nétwørk tråffïc åt åll. Åt éåch gåté ït hølds å måskéd vålüé ånd å kéy thåt méån nøthïng by thémsélvés.
how-detailed-carry-chain = Cårry chåïn, 32 ÅND gåtés:
how-detailed-garbled = Gårbléd thé gåtés.
how-detailed-initiator-evaluates = Thé Ïnïtïåtør évålüåtés thém.
how-detailed-open-title = Øpén thé ånswér
how-detailed-open-text-hosted = Thé Réspøndént télls thé rélåy ït ïs åbøüt tø réléåsé, thén sénds thé shårés thåt lét thé Ïnïtïåtør ünmåsk thé øütpüt wïré. Thé Ïnïtïåtør séés thé ånswér ånd sénds båck thé øné måsk thé Réspøndént nééds.
how-detailed-open-text-partial = Thé Ïnïtïåtør ålwåys séés thé ånswér fïrst. Ïf théy vånïsh nøw, thé rélåy hås thé réléåsé øn récørd: thé Søündïng énds pårtïål, ånd thé Réspøndént ïs tøld éxåctly whåt thé øthér sïdé måy håvé léårnéd.
how-detailed-open-text-free = Thé jøïnér sénds thé shårés thåt lét thé Ïnïtïåtør ünmåsk thé øütpüt wïré. Thé Ïnïtïåtør séés thé ånswér ånd sénds båck thé øné måsk thé jøïnér nééds.
how-detailed-open-text-release = Thé Ïnïtïåtør ålwåys séés thé ånswér fïrst. Wïth nø rélåy tø kéép å récørd, thé jøïnér's øwn brøwsér réfüsés tø rün thåt Søündïng ågåïn øncé ït hås réléåséd.
how-detailed-pkt-releasing = réléåsïng
how-detailed-release-on-record = Réléåsé øn récørd
how-detailed-pkt-shares = øütpüt shårés
how-detailed-pkt-mask = øütpüt måsk
how-detailed-fingerprint-title = Cømpåré fïngérprïnts
how-detailed-fingerprint-text = Bøth scrééns shøw føür wørds mådé frøm thé whølé éxchångé. Ïf théy måtch, bøth péøplé såw thé såmé cømpårïsøn.
how-detailed-fingerprint-text-ack = Éåch brøwsér åcknøwlédgés thé résült tø thé rélåy, sïgnéd wïth ïts øwn tøkén, ånd thé Søündïng ïs cømplété.
how-detailed-fingerprint-text-relay = Whåt thé rélåy såw: åbøüt 75 séåléd fråmés, åbøüt 182 KB. Névér å nümbér, névér thé ånswér.
how-detailed-fingerprint-text-direct = Nø sérvér cårrïéd åny øf thésé fråmés.
how-detailed-fingerprint = Fïngérprïnt: { $words }
how-detailed-pkt-ack = åck
how-detailed-relay-completed = Søündïng { $id }: cømplétéd
how-detailed-never-saw = Névér såw å nümbér

## format
## Display formatting's language half.
## app/src/format.rs keeps the logic — which duration band, where the
## digit groups fall — and takes the words from here. The countdown names
## its unit at every band because the colon forms misread ("57:07" scans
## as 57 hours); the zero-padded fields arrive pre-padded as strings,
## since padding is formatting, not language.

format-countdown-days = { $days }d { $hours }h
format-countdown-hours = { $hours }h { $minutes }m
format-countdown-minutes = { $minutes } mïn
format-countdown-seconds = { $seconds } s
format-bytes = { $bytes } B
format-kilobytes = { $bytes } KB
format-megabytes = { $bytes } MB
format-list-separator = { " · " }

## shell
## The HTML shells' titles: app/index.html,
## app/join.html, pages/index.html, and the security swap in
## nix/pages-dist.nix. The browser reads them before any wasm runs, so the
## shells author them too — tests/shells.rs pins each file to its entry.

shell-app-title = Søündïng: fïnd øüt ïf å déål ïs pøssïblé
shell-join-title = Jøïn å Søündïng
shell-privacy-title = Whåt wé støré
shell-security-title = Sécürïty mødél

## locale
## The language control at the top of the page: its accessible
## name. The locales' own names are not here by design — each is written in
## its own language whatever the page speaks (Locale::native_name in
## src/lib.rs).

locale-switch-label = Långüågé
locale-unreviewed-mark = ünrévïéwéd
locale-unreviewed-notice = Thïs trånslåtïøn ïs åütømåtïc ånd hås nøt yét béén chéckéd by søméøné whø réåds thé långüågé. Whéré ït dïfférs frøm thé Énglïsh, thé Énglïsh ïs whåt wé méån.
locale-switch-locked = Fïnïsh thïs Søündïng fïrst: chångïng thé långüågé réløåds thé pågé

## theme
## The appearance control beside the language one at the top of the page:
## three states (pinned wording: changing them needs copy review), and the system's own
## preference is the default — the state a person has to be able to get
## back to, which is why it is named rather than implied by "neither".

theme-label = Åppéåråncé
theme-auto = Åütø
theme-light = Lïght
theme-dark = Dårk

## footer
## The links at the foot of every Sounding site — the product and its How
## it works page, the free version, the pricing demo, the blog and the
## source — and the AI:X badge
## (0rwx.com). The blog and the demo paste the English render
## (web-rs/prefs/footer.html), so these say the same on all four.

footer-label = Søündïng sïtés
footer-home = Søündïng
footer-how = Høw ït wørks
footer-free = Fréé vérsïøn
footer-pricing = Prïcïng démø
footer-blog = Bløg
footer-source = Søürcé
footer-licenses = Lïcénsés
footer-ai-badge = ÅÏ:X: wrïttén wïth Clåüdé Cødé; Ï révïéw ït, büt håvén't réåd évéry lïné.

## free
## The free tier's page (docs/free-tier.md). The address disclosures
## are pinned wording (tests/pins.rs: changing them needs copy review),
## and they rest on one rule: the button is the consent, and nothing
## leaves the joiner's browser before it. Run screens reuse paid's strings.

free-create-title = Stårt å fréé Søündïng
free-create-disclosure = Å fréé Søündïng cønnécts yøür brøwsér dïréctly tø théïrs. Tø dø thåt, thé pérsøn yøü ïnvïté géts yøür ÏP åddréss, whïch cån shøw røüghly whéré yøü åré ånd whø yøür ïntérnét prøvïdér ïs, ånd måy gét yøür løcål nétwørk åddréss. Yøür åddréss gøés tø whøévér øpéns thé lïnk fïrst ånd préssés thé büttøn, whø måy nøt bé thé pérsøn yøü méånt ïf thé lïnk ïs påsséd øn. Thé sérvérs thåt ïntrødücé yøür brøwsérs ånd téll yøürs ïts püblïc åddréss séé yøür ÏP åddréss tøø, ånd sø døés thé sïté thé défåült sérvér lïst cømés frøm (tåïlcåt.dév).
free-create-submit = Shåré my åddréss ånd måké thé lïnk
free-create-paid = Wånt tø kéép yøür åddréss frøm thém? Ïn å høstéd Søündïng, øn thésøündïng.sïté, néïthér øf yøü séés thé øthér's åddréss.
free-create-servers-legend = Whø ïntrødücés yøür brøwsérs (å DÉRP sérvér; kéép thé défåült ünléss yøü rün yøür øwn)
free-create-servers-public = Tåïlscålé's püblïc DÉRP sérvérs, lïstéd åt tåïlcåt.dév (défåült)
free-create-servers-map = Thé DÉRP sérvérs lïstéd ïn å måp åt thïs wéb åddréss
free-create-servers-host = Øné DÉRP sérvér, åt thïs høst nåmé
free-create-stun-legend = Whø télls yøür brøwsér ïts püblïc åddréss (å STÜN sérvér)
free-create-stun-cloudflare = Cløüdflåré's STÜN sérvér
free-create-stun-nextcloud = Néxtcløüd's STÜN sérvér
free-create-stun-stunprotocol = Thé STÜN sérvér åt stünprøtøcøl.ørg
free-link-title = Sénd thïs lïnk
free-link-hint = Thé fïrst pérsøn tø øpén ït jøïns, sø sénd ït ønly tø thé pérsøn yøü méån, thé wåy yøü'd sénd ånythïng prïvåté. Kéép thïs tåb øpén üntïl yøü'ré døné.
free-waiting-for-joiner = Wåïtïng før thém tø øpén thé lïnk…
free-joiner-arrived = Théy'ré héré. Cønnéctïng…
free-disclosure-title = Béføré yøü cønnéct
free-disclosure-body = Thïs ïs å fréé Søündïng: yøür brøwsér cønnécts dïréctly tø théïrs. Ïf yøü cøntïnüé, thé pérsøn whø sént thïs lïnk géts yøür ÏP åddréss, whïch cån shøw røüghly whéré yøü åré ånd whø yøür ïntérnét prøvïdér ïs, ånd måy gét yøür løcål nétwørk åddréss. Ïf thé lïnk wås påsséd øn, søméøné élsé whø hås ït cøüld gét yøür åddréss ïnstéåd. Thé sérvér thåt ïntrødücés yøür brøwsérs ånd thé STÜN sérvér yøü pïck séé yøür ÏP åddréss tøø. Nøné øf thåt hås håppénéd yét.
free-disclosure-submit = Shåré my åddréss ånd cønnéct
free-disclosure-paid = Råthér nøt? Åsk thém før å høstéd Søündïng ïnstéåd: théré, néïthér øf yøü séés thé øthér's åddréss.
free-disclosure-server = Thé sérvér thïs lïnk üsés tø ïntrødücé yøür brøwsérs: { $host }
free-connecting = Cønnéctïng tø thém…
free-still-waiting = Stïll wåïtïng. Ïf théy cløséd théïr tåb, ør søméøné élsé øpénéd thïs lïnk fïrst, ït wøn't cønnéct. Åsk thém før å néw øné.
free-result-retention = Cømpütéd ïn yøür twø brøwsérs. Wé kéép nø récørd øf ït, ånd thé ånswér wént nøwhéré élsé; thé sérvérs thåt ïntrødücéd yøü såw yøür ÏP åddréssés ånd thåt twø brøwsérs mét.
free-no-path-title = Yøür brøwsérs cøüldn't réåch éåch øthér
free-no-path-hint = Sømé nétwørks bløck dïréct cønnéctïøns bétwéén brøwsérs, ånd å fréé Søündïng hås nø fållbåck. Å høstéd Søündïng rüns thrøügh øür sérvér, sø ït wørks whéré thïs cån't.
free-no-relay-title = Cøüldn't réåch thé sérvérs thåt ïntrødücé yøür brøwsérs
free-no-relay-hint = Try ågåïn ïn å mømént. Å høstéd Søündïng døésn't dépénd øn thém.
free-left-title = Théy éndéd thé Søündïng
free-left-hint = Nø nümbérs wéré cømpåréd. Stårt å néw øné tø try ågåïn.
free-dropped-title = Thé cønnéctïøn drøppéd
free-dropped-hint = Nø nümbérs wéré cømpåréd. Å fréé lïnk wørks ønly øncé, sø stårt å néw øné tø try ågåïn.
free-ended-comparing-title = Thé cønnéctïøn éndéd dürïng thé cømpårïsøn
free-ended-comparing-hint-creator = Thé cønnéctïøn éndéd béføré thé cømpårïsøn fïnïshéd, sø nø ånswér wås prødücéd øn éïthér sïdé. Yøür nümbér wås nøt révéåléd.
free-privacy-title = Whåt å fréé Søündïng shårés
free-privacy-one-liner = Yøür nümbér ståys sécrét, ås ïn å høstéd Søündïng. Yøür åddréss døésn't: thåt's thé trådé å fréé Søündïng måkés.
free-privacy-other-party = Thé øthér pérsøn géts: yøür ÏP åddréss, ånd yøür løcål nétwørk åddréss ïf yøür brøwsér éxpøsés ït, øncé yøü préss thé büttøn thåt såys sø.
free-privacy-relays = Thé DÉRP sérvérs thåt ïntrødücé yøür brøwsérs gét: yøür ÏP åddréss, ånd thåt twø brøwsérs mét, wïthøüt knøwïng whøsé. Thé pérsøn whø måkés thé lïnk cønnécts tø øné sérvér ïn éåch régïøn øn thé lïst ånd kééps thé fïrst thåt ånswérs, sø éåch øf thøsé séés théïr åddréss; thé pérsøn whø øpéns thé lïnk cønnécts ønly tø thé øné nåméd ïn ït. Thé lïst cømés frøm tåïlcåt.dév, ünléss thé pérsøn whø mådé thé lïnk typéd ånøthér åddréss, ånd thåt høst séés théïr ÏP åddréss tøø.
free-privacy-stun = Thé STÜN sérvér yøü chøøsé géts: yøür ÏP åddréss. Ünléss yøü pïck ånøthér, ït ïs Cløüdflåré's.
free-privacy-host = Thé høst øf thïs pågé (GïtHüb Pågés) géts: yøür ÏP åddréss ånd thåt thé pågé wås fétchéd; åssümé ït kééps å løg øf bøth. Névér thé pårt øf thé lïnk åftér thé #.
free-privacy-forwarded = Ånyøné yøü ør théy førwård thé lïnk tø, ånd åny chåt åpp thåt cårrïés ït, cån réåd thé lïnk's cønnéctïøn kéy ånd ïts chéck wørds, ïf ït hås thém. Sénd ït thé wåy yøü'd sénd ånythïng prïvåté.
free-privacy-no-server = Wé rün nø sérvér før å fréé Søündïng ånd kéép nø récørd øf ït. Thé ånswér ïs cømpütéd ïn thé twø brøwsérs ånd ståys théré.
free-privacy-repeat = Éåch fréé Søündïng gïvés øné yés ør nø. Søméøné whø kééps séndïng yøü néw lïnks, chångïng théïr nümbér éåch tïmé, cån nårrøw yøürs døwn; ïf yøü'ré åskéd tø dø ït ågåïn, åsk why.
free-security-title = Sécürïty mødél
free-security-intro = Å fréé Søündïng rüns thé såmé cømpårïsøn ås å høstéd øné: yøür brøwsérs cømpåré thé twø nümbérs üsïng å cryptøgråphïc prøtøcøl (gårbléd cïrcüïts) thåt kééps éåch nümbér prïvåté frøm évéryøné élsé. Whåt dïfférs ïs thé påth: yøür brøwsérs cønnéct tø éåch øthér dïréctly, ånd wé rün nø sérvér før ït. Thïs pågé såys whåt thé désïgn güåråntéés, whåt ït døésn't, ånd whåt håppéns whén søméthïng gøés wrøng.
free-security-threat-introducers = Thé sérvérs thåt ïntrødücé yøür brøwsérs (DÉRP sérvérs). Théy cårry thréé shørt méssågés, séåléd wïth å kéy thåt cømés frøm yøür lïnk, sø théy séé yøür ÏP åddréss, whén yøü cønnéctéd ånd høw müch wås sént, büt nøt whåt thé méssågés såy. Ånyøné whø hås thé lïnk hås thåt kéy tøø, whïch ïs øné møré réåsøn tø sénd ït prïvåtély.
free-security-threat-network = Søméøné lïsténïng øn thé nétwørk bétwéén yøür twø brøwsérs. Thé dïréct cønnéctïøn ïs éncryptéd, ånd thé cømpårïsøn's méssågés ïnsïdé ït åré séåléd ågåïn ågåïnst réådïng ånd tåmpérïng.
free-security-words-title = Høw yøür chéck wørds prøtéct thé cønnéctïøn
free-security-honest-limitation = By défåült thé chéck wørds tråvél ïn yøür ïnvïté lïnk, ïn thé pårt åftér thé #, whïch brøwsérs névér sénd tø åny sérvér, ïnclüdïng thé øné thïs pågé cåmé frøm. Thåt døésn't kéép thém frøm ånyøné whø cån réåd thé méssågé thé lïnk tråvélléd ïn: å måïl prøvïdér, å wørkspåcé ådmïn, søméøné ït wås førwårdéd tø. Thé fïrst pérsøn tø øpén thé lïnk ïs thé øné cønnéctéd. Ønly wørds såïd øüt løüd, øn å cåll ør ïn pérsøn, cløsé thåt gåp, whïch ïs why yøü cån léåvé thém øüt øf thé lïnk.
free-security-fairness-explainer = Ïn å twø-pårty cømpütåtïøn lïké thïs øné, øné sïdé ålwåys géts thé ånswér å mømént béføré thé øthér, ånd cøüld léåvé wïthøüt påssïng ït øn. Wé cån't prømïsé å sïmültånéøüs révéål, sø wé téll yøü whïch sïdé ït ïs: thé pérsøn whø créåtéd thé Søündïng ålwåys léårns fïrst. Ïf théy léåvé wïthøüt påssïng thé ånswér øn, yøü'ré tøld thåt théy måy håvé séén ït ånd yøü håvén't. Å fréé Søündïng døésn't récønnéct: ïf thé cønnéctïøn drøps, stårt ågåïn wïth å néw lïnk.
free-security-claims-no-interception = Thåt thé chéck wørds åré képt frøm évéryøné. Ïn thé défåült sétüp théy'ré képt frøm thé sérvérs, nøt frøm ånyøné whø cån ålréådy réåd thé méssågé yøür ïnvïté lïnk tråvélléd ïn; ønly wørds såïd øüt løüd cløsé thåt gåp.
free-security-claims-fingerprint = Thåt thé twø øf yøü såw thé såmé éxchångé wïthøüt chéckïng. Åt thé énd øf éåch Søündïng bøth brøwsérs shøw å résült fïngérprïnt; ïf thé wørds øn thé twø scrééns døn't måtch, døn't rély øn thé ånswér.

## freeTrace
## The free page's traffic view (docs/free-tier.md "The traffic view"),
## parts of it pinned in tests/pins.rs: changing them needs copy review. The
## drawer's other strings are paid's `trace-*`, unchanged. The STUN lines
## keep "asked" (the deployment's list) apart from "answered" (what the
## browser's stats name), which can be fewer.

free-trace-transport = Ïn thïs Søündïng, évéry méssågé wént stråïght bétwéén yøür twø brøwsérs, éncryptéd.
free-trace-dir-ctl-send = yøü ▶ thém
free-trace-dir-ctl-recv = thém ▶ yøü
free-trace-control-note = { " — å cøntrøl méssågé, névér thé chéck wørds" }
free-trace-layer0 = méssågé nümbér, réåd fïrst by éåch brøwsér: séq={ $seq } frøm={ $from } (+{ $header_bytes } B héådér)
free-trace-layer1-tag = låyér 1 · whåt crøssés thé cønnéctïøn
free-trace-layer1 = ChåChå20-Pøly1305 ündér thé kéy frøm yøür chéck wørds — nøïsé tø ånyøné wåtchïng thé cønnéctïøn ({ $bytes })
free-trace-tally-seen-title = Whåt thé cønnéctïøn cårrïéd
free-trace-tally-seen-frames = { $frames } fråmés øf cïphértéxt, { $bytes }, séåléd ågåïn by thé brøwsérs' øwn cønnéctïøn éncryptïøn
free-trace-tally-never-title = Whåt ït cån névér shøw
free-trace-report-heading = Høw yøür brøwsérs mét
free-trace-relays-heading = DÉRP sérvérs
free-trace-relay-connecting = cønnéctïng
free-trace-relay-connected = cønnéctéd
free-trace-relay-refused = réfüséd
free-trace-relay-closed = cløséd
free-trace-introductions-heading = Ïntrødüctïøns
free-trace-message-hello = héllø
free-trace-message-offer = øffér
free-trace-message-answer = ånswér
free-trace-flow-sent = yøü ▶ sérvér
free-trace-flow-received = sérvér ▶ yøü
free-trace-sealed = séåléd, { $bytes } · ×{ $count }
free-trace-addresses-heading = Åddréssés yøü shåréd
free-trace-address-row = { $address } · { $kind }
free-trace-candidate-host = thïs dévïcé øn ïts nétwørk
free-trace-candidate-srflx = yøür püblïc åddréss
free-trace-candidate-prflx = ån åddréss théy såw yøü frøm
free-trace-candidate-hidden = å råndøm nåmé yøür brøwsér üséd tø hïdé ïts løcål åddréss
free-trace-their-candidate-host = théïr dévïcé øn ïts nétwørk
free-trace-their-candidate-srflx = théïr püblïc åddréss
free-trace-their-candidate-prflx = ån åddréss yøü såw thém frøm
free-trace-offered-heading = Whåt théy øfféréd
free-trace-offered-row = { $kind }, { $family }
free-trace-family-ipv4 = ÏPv4
free-trace-family-ipv6 = ÏPv6
free-trace-not-reported = nøt répørtéd
free-trace-stun-heading = STÜN sérvérs
free-trace-stun-asked = Åskéd (éåch måy séé yøür åddréss): { $servers }
free-trace-stun-answered = Ånswéréd, ås thïs brøwsér répørts ït: { $servers }
free-trace-not-reported-by-browser = nøt répørtéd by thïs brøwsér
free-trace-not-connected-yet = nøt cønnéctéd yét
free-trace-path-heading = Thé cønnéctïøn ïn üsé
free-trace-path = yøü: { $ours } · thém: { $theirs } · { $family } · { $protocol }
free-trace-copy = Cøpy thïs répørt (nø åddréssés)
free-trace-copied = Cøpïéd
free-trace-privacy-servers = Thé sérvérs thïs pågé üsés
free-trace-privacy-derpmap = Thé lïst øf DÉRP sérvérs øfféréd by défåült
