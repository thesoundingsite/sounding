### French, drafted by the agent, UNREVIEWED: carried, compiled, tested,
### and OFFERED marked unreviewed until a reviewer who reads French
### has signed off (the `reviewed` row in src/lib.rs). Every message carries
### `# source-hash:` — the English message it was translated from — and
### tests/translations.rs fails the moment English moves under it.
###
### Drafting decisions, for the reviewer: the voice is "vous" (the neutral
### register for a service handling salaries and prices); "Sounding" is the
### product's name and stays untranslated (masculine: "un Sounding"); the two
### roles are "Plafond" and "Plancher" (prix plafond / prix plancher); "check
### words" is "mots de contrôle"; "Bound" is "limite"; "deal" is "accord";
### the relay is "notre serveur" in prose and "relais" in the trace's
### direction labels; "garbled circuits" is "circuits brouillés". French
### punctuation spacing uses the narrow no-break space (U+202F) before ; : ! ?
### and inside « »; digit grouping is the same narrow no-break space. The stub
### price is left as written (currency formatting is out of scope). CLDR fr
### treats 0 and 1 as `one` — the two count selects use a [one] arm with the
### number spelled out, so "0 Sounding restant" reads as CLDR says it should.
###
### The appearance control: "Apparence" with "Auto",
### "Clair" and "Sombre". "Auto" is kept short to sit in a three-button
### group; a reviewer may prefer "Automatique" or "Système".
###
### Signup code: the code that admits a person
### and carries credits is "code d’inscription" — kept apart from this catalog's word
### for the Respondent's invite link, which is a different thing.

# Display names for the two Bound roles (docs/product.md §2.1/§2.8).
-role-label = { $role ->
        [ceiling] Plafond
       *[floor] Plancher
    }

-role-hint = { $role ->
        [ceiling] le maximum que vous paieriez
       *[floor] le minimum que vous accepteriez
    }

# The stub checkout's displayed price — display copy only.
-stub-price = $19

## createForm

# source-hash: 238e65191316c1ff
create-form-title = Sounding

# source-hash: 70f3b0c64efa4150
create-form-tagline = Découvrez si un accord est possible sans qu’aucune des deux parties ne révèle son chiffre.

# source-hash: 30de5a1fd119509b
create-form-heading = Configurez votre Sounding

# source-hash: 8e8091fca4932b99
create-form-suggest-words = Suggérer des mots

# source-hash: a109314e9a7c1950
create-form-submit = Créer un Sounding

# source-hash: 7680152a3e87486b
create-form-submitting = Création…

# source-hash: 49905c7500e2d3de
create-form-error-create = Impossible de créer un Sounding. Réessayez.

# source-hash: 697f473fa02c4eff
create-form-error-network = Impossible de joindre le serveur. Vérifiez votre connexion et réessayez.


## landing

# source-hash: 3807ca3e82c74d42
landing-how-it-works-heading = Comment fonctionne un Sounding

# source-hash: 5041a851a8e0bbb9
landing-how-it-works-lede = Vous négociez un prix — un salaire, un tarif journalier, une voiture d’occasion. Vous avez une limite que vous ne voulez pas dire en premier. L’autre aussi.

# source-hash: 1b169bc4017b6b07
landing-step1-lead = Créez un Sounding et envoyez le lien d’invitation.

# source-hash: 593facc20e6a6553
landing-step2-lead = Confirmez ensemble les mots de contrôle.

# source-hash: f0ca5126c4d76540
landing-step3-lead = Chacun de vous saisit son chiffre, en privé.

# source-hash: 43219f9c5eb2e525
landing-step4-lead = Vous recevez tous deux la même et unique réponse : un accord est-il possible ?

# source-hash: b54c17f217fa7626
landing-how-it-works-footer = Comment cela fonctionne sous le capot, et ce que nous conservons :

# source-hash: a1c2666e79340577
landing-resume-banner-line = Vous avez un Sounding dont la configuration n’est pas terminée.

# source-hash: 39afb882d6816898
landing-resume-banner-finish = Terminer la configuration

# source-hash: 3093d931cb918bcb
landing-resume-banner-discard = Abandonner

# source-hash: 5ff30f4d97bc01ec
landing-back = Retour


## checkout

# source-hash: 7b4899764ee8b854
checkout-title = Finaliser le paiement

# source-hash: ec4bbf545167f151
checkout-price = { -stub-price } par Sounding

# source-hash: 7a9cd5e5c8c5f820
checkout-stub-notice = Aucun paiement réel ne sera prélevé. Ceci est un paiement fictif pour tester le parcours — choisissez le résultat que vous voulez simuler.

# source-hash: 34f98db448394976
checkout-succeed = Paiement réussi

# source-hash: eb9a61cb4240334c
checkout-fail = Paiement échoué

# source-hash: c46583d2c2f27baf
checkout-submitting = Envoi…

# source-hash: d5b4b302c5ac917e
checkout-error-settle = Impossible d’enregistrer le résultat du paiement. Réessayez.


## paymentFailed

# source-hash: d0c015b2a1c84672
payment-failed-title = Paiement échoué


## accounting

# source-hash: 2034d2efc4d2c4c1
accounting-email-label = Adresse e-mail

# source-hash: f03278cb11c4a8bd
accounting-email-submit = Envoyer le lien

# source-hash: b341e372075df727
accounting-email-submitting = Envoi…

# source-hash: 0764c1e3b72e767f
accounting-error-email = Impossible d’envoyer un lien à cette adresse. Vérifiez-la et réessayez.

# source-hash: 1c8ebe77391881ad
accounting-error-network = Impossible de joindre le serveur. Vérifiez votre connexion et réessayez.

# source-hash: 5914739d6525adc3
accounting-check-email-title = Consultez votre e-mail

# source-hash: c8cc640cb1dd68be
accounting-check-email-hint = Nous avons envoyé un lien à cette adresse. Ouvrez-le dans ce navigateur pour continuer.

# source-hash: 1dc211352fbb2c3c
accounting-verifying = Confirmation de votre e-mail…

# source-hash: ab839f0d69fa799f
accounting-request-new-link = Demander un nouveau lien

# source-hash: 93ba388b4dcd7d61
accounting-authorizing = Préparation de votre Sounding…

# source-hash: 40724288871827ba
accounting-loading-account = Vérification de votre compte…

# source-hash: ec6717ed94ee23d5
accounting-retry = Réessayer

# source-hash: fee7b03e7e91dd26
accounting-error-authorize = Impossible de joindre le serveur pour finir de préparer votre Sounding. Rechargez cette page pour réessayer.

# source-hash: 0e7c4703c02e9d88
accounting-redeem-heading = Vous avez un code d’inscription ?

# source-hash: fa8827bdfb6e6cfc
accounting-redeem-label = Code d’inscription

# source-hash: 0d54d5cd2f54c343
accounting-redeem-button = Utiliser

# source-hash: be740fa67cd62cf7
accounting-redeem-submitting = Validation…

# source-hash: 4da813e27ce754d4
accounting-feedback-submit = Envoyer

# source-hash: f93eb1d8a3a5db00
accounting-feedback-submitting = Envoi…

# source-hash: 76f1f9e8469d3d10
accounting-error-feedback = Impossible d’envoyer cela. Réessayez.

# source-hash: fddc63bc8f784d1b
accounting-error-feedback-throttled = Non envoyé — votre message précédent est encore dans la file.

# source-hash: c5a4c8f69118ea26
accounting-signed-in-as = Connecté en tant que { $email }

# source-hash: 31228ad081ff04f1
accounting-sign-out = Se déconnecter

# source-hash: a5fbc0edebeff3e9
accounting-signing-out = Déconnexion…


## linkPage

# source-hash: 76ad27e59ebfbda8
link-page-title = Envoyez ce lien d’invitation

# source-hash: 257d654257078a71
link-page-copy-button = Copier le lien d’invitation

# source-hash: a80d82b6d7e8f20d
link-page-copied = Lien copié

# source-hash: 9f9210b57e1f9407
link-page-copy-failed = Impossible de copier le lien — sélectionnez-le et copiez-le vous-même.

# source-hash: 327ba3b53fc38dcb
link-page-share-button = Partager le lien d’invitation


## consent

# source-hash: 32ce02654b907e5d
consent-loading = Chargement de votre invitation…

# source-hash: 39f02c05153b649c
consent-error-invalid = Ce lien d’invitation n’est plus valide.

# source-hash: 4e0597a2458c5a5c
consent-error-network = Impossible de joindre le serveur. Réessayez.

# source-hash: 71889f6f2055507e
consent-retry = Réessayer

# source-hash: 823eddb9b4bf1fca
consent-not-ready-hint = La personne qui vous a invité n’a pas fini de le configurer. Gardez le lien — il fonctionnera dès qu’elle aura terminé.

# source-hash: 6903bc9c40807a1a
consent-title = Vous êtes invité à un Sounding

# source-hash: 834ae117289e91f6
consent-join = Rejoindre ce Sounding

# source-hash: abe94579b8d7b18b
consent-decline = Refuser

# source-hash: a63ff685373e118d
consent-declining = Refus…


## links

# source-hash: 3d6999260952f510
links-what-we-store = Ce que nous conservons

# source-hash: 339f416749083ac2
links-how-this-works = Comment cela fonctionne

# source-hash: b3d038420e885639
links-what-is-this = Qu’est-ce que c’est ?


## respondentApp

# source-hash: 731f569c9bcc1bf1
respondent-app-incomplete-hint = Demandez à la personne qui vous a invité de renvoyer le lien.


## codeBox

# source-hash: 093774a907367a25
code-box-heading = Avant de commencer

# source-hash: b2afb5b5ce84c0fd
code-box-label = Mots de contrôle


## confirmStep

# source-hash: 9d58b96661a3cdc8
confirm-step-confirm = Confirmer


## banner


## lobby

# source-hash: 3ffb2ab9d91d5f79
lobby-expires-in = Ce Sounding expire dans { $remaining }.


## status

# source-hash: bf2fe7242f99383a
status-connecting = Connexion à votre Sounding…

# source-hash: 447054211246f020
status-reconnecting = Connexion perdue — reconnexion à votre Sounding…


## bound

# source-hash: 65f2111378fbcc43
bound-empty = Saisissez un nombre entier.


## boundEntry

# source-hash: 96dd59d49672f5c4
bound-entry-title = Saisissez votre { -role-label($role) }

# source-hash: 3df564b0854d6327
bound-entry-label = Votre { -role-label($role) } ({ -role-hint($role) })


## result


## outcomes

# source-hash: 2bfcb2593d71a011
outcomes-restart = Lancer un nouveau Sounding

# source-hash: d2d85c28d5975508
outcomes-mismatch-retry = Réessayer


## trace

# source-hash: d6cc4741cae27217
trace-narration-sealed = clé de session dérivée localement — à partir d’ici, chaque trame est scellée

# source-hash: c15459533297589c
trace-phase-handshake = poignée de main — preuve que nous détenons les mêmes mots

# source-hash: b2845bb9d2d79b08
trace-phase-check = vérification du circuit — s’assurer que nous utilisons le même circuit

# source-hash: 428cd248f47dac8b
trace-phase-input = saisie et évaluation — les chiffres entrent

# source-hash: 5bd92689a3a0c989
trace-phase-output = sortie — les deux côtés ouvrent l’unique bit

# source-hash: 314c19c62b199215
trace-phase-engine = échange du moteur

# source-hash: 8e70bd55572ad8a7
trace-dir-send = vous ▶▶ eux

# source-hash: f17669eef33b2e3b
trace-dir-recv = vous ◀◀ eux

# source-hash: 72311e32f1637b11
trace-dir-both = vous ◀▶ eux

# source-hash: 2f757c6ea93bd35d
trace-handshake-frame = trame de poignée de main

# source-hash: c35c3e65f2a5de13
trace-sealed-frame = trame scellée

# source-hash: 66e63ff8c07f80ac
trace-handshake-detail = seq { $seq } · { $bytes } · une seule couche — cette trame EST l’échange de clés, il n’y a donc pas encore de clé pour sceller. Le scellement commence à la seq { $first_sealed_seq }.

# source-hash: 191500ba8d991da2
trace-layer0-tag = couche 0 · enveloppe

# source-hash: 423dd53b9b9f4281
trace-layer2-tag = couche 2 · ce que leur moteur lit

# source-hash: ae1da2b90437e085
trace-layer2 = { $phase } ({ $plain_bytes } o, − { $tag_bytes } o d’étiquette)

# source-hash: e28ecb6c608ee0db
trace-burst-row-label = trames de { $phase }

# source-hash: c782dc594c85a37e
trace-burst-label = { $count } trames · { $bytes }

# source-hash: 9bd8a7ea2af1944a
trace-burst-detail = { $count } trames regroupées · { $bytes } au total

# source-hash: 2332b5d2e3628d71
trace-tally-seen-title = Ce que notre serveur a vu

# source-hash: 573f0f19ec3ebc0b
trace-tally-seen-frames = { $frames } trames de chiffré, { $bytes }

# source-hash: 1ef7dc7203713500
trace-tally-never-title = Ce qu’il ne peut jamais voir

# source-hash: 121223d18361f40f
trace-tally-never-code = les mots de contrôle, ou la clé qu’ils ont produite

# source-hash: 0f815a69c030af50
trace-tally-never-result = la réponse — calculée à l’intérieur de chaque navigateur


## privacy

# source-hash: 3f77256d34ae4afa
privacy-title = Ce que nous conservons

# source-hash: 961176d81cdcf7bc
privacy-never-title = Ce que nous n’avons jamais

# source-hash: cf028bae9c03f4cd
privacy-never-bound = Votre chiffre. Il ne quitte votre appareil qu’à l’intérieur du calcul chiffré — jamais sous une forme que nous pourrions lire.

# source-hash: 7138777736a43ef9
privacy-never-code = Les mots de contrôle. Ils ne nous parviennent jamais sous aucune forme — pas même hachés.

# source-hash: f253bfce4aff986b
privacy-never-result = La réponse. Calculée à l’intérieur de chaque navigateur, jamais envoyée chez nous. Nos enregistrements disent qu’un Sounding s’est terminé — jamais ce qu’il a dit.

# source-hash: 6010700c0ec978d4
privacy-passing-title = Pendant qu’un Sounding s’exécute

# source-hash: 700a3ccb4695e236
privacy-passing-no-analytics = Les pages de session n’embarquent aucun outil tiers d’analyse d’audience ni de rapport d’erreurs.

# source-hash: 8c739b96b4bd2cd1
privacy-store-title = Ce que nous conservons bel et bien, et pour combien de temps

# source-hash: 3eb6de328b1cd0f3
privacy-sign-in-title = Si vous vous connectez

# source-hash: bb66b7335e556ae4
privacy-deletion-title = Comment fonctionne la suppression



## security

# source-hash: 37db194c2dff5450
security-title = Modèle de sécurité

# source-hash: 66b7df41f146e76c
security-threat-title = Qui pourrait voir quoi


## format

# source-hash: 0c1851cf0b803f27
format-countdown-days = { $days } j { $hours } h

# source-hash: 10b87dab79bb85fe
format-countdown-hours = { $hours } h { $minutes } min

# source-hash: 206719d3a06a8ff2
format-countdown-minutes = { $minutes } min

# source-hash: 2bd1e95ad347b689
format-countdown-seconds = { $seconds } s

# source-hash: b205660cd902cf52
format-bytes = { $bytes } o

# source-hash: 8c0f0f8df8cd4b66
format-kilobytes = { $bytes } Ko

# source-hash: e44051e921e72cab
format-megabytes = { $bytes } Mo

# source-hash: 264c6e1e93324dff
format-list-separator = {" · "}


## shell

# source-hash: e75e13e5e35a3ed2
shell-join-title = Rejoindre un Sounding

# source-hash: 089888d542c1e28b
shell-privacy-title = Ce que nous conservons

# source-hash: a890fd5b3e49f8c5
shell-security-title = Modèle de sécurité


## locale

# source-hash: d3d641bd2c5ac58a
locale-switch-label = Langue

# source-hash: 3806c3dec896c9f9
locale-unreviewed-mark = non relu

# source-hash: 95f98cb8e61920c6
locale-unreviewed-notice = Cette traduction est automatique et n’a pas encore été vérifiée par quelqu’un qui lit le français. Là où elle diffère de l’anglais, c’est l’anglais qui fait foi.


## theme

# source-hash: fc7c8d4db751fb56
theme-label = Apparence

# source-hash: 8c0f696513021422
theme-auto = Auto

# source-hash: 23427bb933f75602
theme-light = Clair

# source-hash: 34abd699f38d31d4
theme-dark = Sombre
