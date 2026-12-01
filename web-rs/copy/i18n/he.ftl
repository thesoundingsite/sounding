### Hebrew, drafted by the agent, UNREVIEWED: carried, compiled, tested,
### and OFFERED marked unreviewed until a reviewer who reads Hebrew has
### signed off (the `reviewed` row in src/lib.rs).
### Every message carries `# source-hash:` — the English message it was
### translated from — and tests/translations.rs fails the moment English
### moves under it.
###
### Drafting decisions, for the reviewer:
### "Sounding" is the product's name and stays in Latin letters; the reader
### is addressed in the masculine singular ("אתה"), the common Hebrew UI
### default — a reviewer may prefer plural or impersonal forms; the two
### roles are "תקרה" and "רצפה" (מחיר תקרה / מחיר רצפה); "check words" is
### "מילות האימות"; "Bound" is "הגבול"; "deal" is "עסקה"; the relay is
### "השרת". The trace's direction arrows are mirrored for right-to-left
### reading: an arrow from you to them points left, toward "them". Plural
### selects use the CLDR category arms [one] and [two]. Quotation marks
### are „ ” ; the stub price is left as written (currency formatting is out of scope).
###
### The appearance control: "מראה" with "אוטומטי",
### "בהיר" and "כהה". Reviewer question: unvocalised "מראה" is also
### "mirror", and the round trip read it that way — it is the standard
### Hebrew UI word for Appearance, but a reviewer may prefer "תצוגה".
###
### Signup code: the code that admits a person
### and carries credits is "קוד הרשמה" — kept apart from this catalog's word
### for the Respondent's invite link, which is a different thing.

# Display names for the two Bound roles (docs/product.md §2.1/§2.8).
-role-label = { $role ->
        [ceiling] תקרה
       *[floor] רצפה
    }

-role-hint = { $role ->
        [ceiling] המחיר הגבוה ביותר שתשלם
       *[floor] המחיר הנמוך ביותר שתקבל
    }

# The stub checkout's displayed price — display copy only.
-stub-price = $19

## createForm

# source-hash: 238e65191316c1ff
create-form-title = Sounding

# source-hash: 70f3b0c64efa4150
create-form-tagline = גלה אם עסקה אפשרית בלי שאף צד יחשוף את המספר שלו.

# source-hash: 30de5a1fd119509b
create-form-heading = הגדר את ה־Sounding שלך

# source-hash: 8e8091fca4932b99
create-form-suggest-words = הצע מילים

# source-hash: a109314e9a7c1950
create-form-submit = יצירת Sounding

# source-hash: 7680152a3e87486b
create-form-submitting = יוצר…

# source-hash: 49905c7500e2d3de
create-form-error-create = לא ניתן היה ליצור Sounding. נסה שוב.

# source-hash: 697f473fa02c4eff
create-form-error-network = לא ניתן היה להתחבר לשרת. בדוק את החיבור שלך ונסה שוב.


## landing

# source-hash: 3807ca3e82c74d42
landing-how-it-works-heading = איך Sounding עובד

# source-hash: 5041a851a8e0bbb9
landing-how-it-works-lede = אתה מנהל משא ומתן על מחיר — שכר, תעריף יומי, מכונית משומשת. יש לך גבול שאינך רוצה לומר ראשון. גם לצד השני.

# source-hash: 1b169bc4017b6b07
landing-step1-lead = צור Sounding ושלח את קישור ההזמנה.

# source-hash: 593facc20e6a6553
landing-step2-lead = אשרו יחד את מילות האימות.

# source-hash: f0ca5126c4d76540
landing-step3-lead = כל אחד מכם מזין את המספר שלו, בפרטיות.

# source-hash: 43219f9c5eb2e525
landing-step4-lead = שניכם מקבלים את אותה תשובה אחת: האם עסקה אפשרית?

# source-hash: b54c17f217fa7626
landing-how-it-works-footer = איך זה עובד מבפנים, ומה אנחנו שומרים:

# source-hash: a1c2666e79340577
landing-resume-banner-line = יש לך Sounding שעדיין לא סיימת להגדיר.

# source-hash: 39afb882d6816898
landing-resume-banner-finish = סיים את ההגדרה

# source-hash: 3093d931cb918bcb
landing-resume-banner-discard = בטל

# source-hash: 5ff30f4d97bc01ec
landing-back = חזרה


## checkout

# source-hash: 7b4899764ee8b854
checkout-title = השלמת התשלום

# source-hash: ec4bbf545167f151
checkout-price = { -stub-price } לכל Sounding

# source-hash: 7a9cd5e5c8c5f820
checkout-stub-notice = לא ייגבה תשלום אמיתי. זהו תשלום לצורכי בדיקה של התהליך — בחר את התוצאה שברצונך לדמות.

# source-hash: 34f98db448394976
checkout-succeed = התשלום הצליח

# source-hash: eb9a61cb4240334c
checkout-fail = התשלום נכשל

# source-hash: c46583d2c2f27baf
checkout-submitting = שולח…

# source-hash: d5b4b302c5ac917e
checkout-error-settle = לא ניתן היה לרשום את תוצאת התשלום. נסה שוב.


## paymentFailed

# source-hash: d0c015b2a1c84672
payment-failed-title = התשלום נכשל


## accounting

# source-hash: 2034d2efc4d2c4c1
accounting-email-label = כתובת דוא״ל

# source-hash: f03278cb11c4a8bd
accounting-email-submit = שלח קישור

# source-hash: b341e372075df727
accounting-email-submitting = שולח…

# source-hash: 0764c1e3b72e767f
accounting-error-email = לא ניתן היה לשלוח קישור לכתובת הזאת. בדוק אותה ונסה שוב.

# source-hash: 1c8ebe77391881ad
accounting-error-network = לא ניתן היה להתחבר לשרת. בדוק את החיבור שלך ונסה שוב.

# source-hash: 5914739d6525adc3
accounting-check-email-title = בדוק את הדוא״ל שלך

# source-hash: c8cc640cb1dd68be
accounting-check-email-hint = שלחנו קישור לכתובת הזאת. פתח אותו בדפדפן הזה כדי להמשיך.

# source-hash: 1dc211352fbb2c3c
accounting-verifying = מאמת את כתובת הדוא״ל שלך…

# source-hash: ab839f0d69fa799f
accounting-request-new-link = בקש קישור חדש

# source-hash: 93ba388b4dcd7d61
accounting-authorizing = מכין את ה־Sounding שלך…

# source-hash: 40724288871827ba
accounting-loading-account = בודק את החשבון שלך…

# source-hash: ec6717ed94ee23d5
accounting-retry = נסה שוב

# source-hash: fee7b03e7e91dd26
accounting-error-authorize = לא ניתן היה להתחבר לשרת כדי לסיים את הכנת ה־Sounding שלך. טען מחדש את הדף כדי לנסות שוב.

# source-hash: 0e7c4703c02e9d88
accounting-redeem-heading = יש לך קוד הרשמה?

# source-hash: fa8827bdfb6e6cfc
accounting-redeem-label = קוד הרשמה

# source-hash: 0d54d5cd2f54c343
accounting-redeem-button = מימוש

# source-hash: be740fa67cd62cf7
accounting-redeem-submitting = מממש…

# source-hash: 4da813e27ce754d4
accounting-feedback-submit = שלח

# source-hash: f93eb1d8a3a5db00
accounting-feedback-submitting = שולח…

# source-hash: 76f1f9e8469d3d10
accounting-error-feedback = לא ניתן היה לשלוח. נסה שוב.

# source-hash: fddc63bc8f784d1b
accounting-error-feedback-throttled = לא נשלח — ההודעה הקודמת שלך עדיין בתור.

# source-hash: c5a4c8f69118ea26
accounting-signed-in-as = מחובר בתור { $email }

# source-hash: 31228ad081ff04f1
accounting-sign-out = התנתקות

# source-hash: a5fbc0edebeff3e9
accounting-signing-out = מתנתק…


## linkPage

# source-hash: 76ad27e59ebfbda8
link-page-title = שלח את קישור ההזמנה הזה

# source-hash: 257d654257078a71
link-page-copy-button = העתק את קישור ההזמנה

# source-hash: a80d82b6d7e8f20d
link-page-copied = הקישור הועתק

# source-hash: 9f9210b57e1f9407
link-page-copy-failed = לא ניתן היה להעתיק את הקישור — סמן אותו והעתק אותו בעצמך.

# source-hash: 327ba3b53fc38dcb
link-page-share-button = שתף את קישור ההזמנה


## consent

# source-hash: 32ce02654b907e5d
consent-loading = טוען את ההזמנה שלך…

# source-hash: 39f02c05153b649c
consent-error-invalid = קישור ההזמנה הזה כבר אינו תקף.

# source-hash: 4e0597a2458c5a5c
consent-error-network = לא ניתן היה להתחבר לשרת. נסה שוב.

# source-hash: 71889f6f2055507e
consent-retry = נסה שוב

# source-hash: 823eddb9b4bf1fca
consent-not-ready-hint = מי שהזמין אותך עדיין לא סיים להגדיר אותו. שמור את הקישור — הוא יעבוד ברגע שיסיים.

# source-hash: 6903bc9c40807a1a
consent-title = הוזמנת ל־Sounding

# source-hash: 834ae117289e91f6
consent-join = הצטרף ל־Sounding הזה

# source-hash: abe94579b8d7b18b
consent-decline = דחייה

# source-hash: a63ff685373e118d
consent-declining = דוחה…


## links

# source-hash: 3d6999260952f510
links-what-we-store = מה אנחנו שומרים

# source-hash: 339f416749083ac2
links-how-this-works = איך זה עובד

# source-hash: b3d038420e885639
links-what-is-this = מה זה?


## respondentApp

# source-hash: 731f569c9bcc1bf1
respondent-app-incomplete-hint = בקש ממי שהזמין אותך לשלוח את הקישור שוב.


## codeBox

# source-hash: 093774a907367a25
code-box-heading = לפני שמתחילים

# source-hash: b2afb5b5ce84c0fd
code-box-label = מילות האימות


## confirmStep

# source-hash: 9d58b96661a3cdc8
confirm-step-confirm = אישור


## banner


## lobby

# source-hash: 3ffb2ab9d91d5f79
lobby-expires-in = תוקף ה־Sounding הזה יפוג בעוד { $remaining }.


## status

# source-hash: bf2fe7242f99383a
status-connecting = מתחבר ל־Sounding שלך…

# source-hash: 447054211246f020
status-reconnecting = החיבור נותק — מתחבר מחדש ל־Sounding שלך…


## bound

# source-hash: 65f2111378fbcc43
bound-empty = הזן מספר שלם.


## boundEntry

# source-hash: 96dd59d49672f5c4
bound-entry-title = הזן את ה{ -role-label($role) } שלך

# source-hash: 3df564b0854d6327
bound-entry-label = ה{ -role-label($role) } שלך ({ -role-hint($role) })


## result


## outcomes

# source-hash: 2bfcb2593d71a011
outcomes-restart = התחל Sounding חדש

# source-hash: d2d85c28d5975508
outcomes-mismatch-retry = נסה שוב


## trace

# source-hash: d6cc4741cae27217
trace-narration-sealed = מפתח ההפעלה נגזר מקומית — כל מסגרת מכאן ואילך חתומה

# source-hash: c15459533297589c
trace-phase-handshake = לחיצת יד — מוכיחים שיש לנו אותן מילים

# source-hash: b2845bb9d2d79b08
trace-phase-check = בדיקת מעגל — מוודאים שאנחנו מריצים את אותו המעגל

# source-hash: 428cd248f47dac8b
trace-phase-input = קלט והערכה — המספרים נכנסים

# source-hash: 5bd92689a3a0c989
trace-phase-output = פלט — שני הצדדים פותחים את הביט היחיד

# source-hash: 314c19c62b199215
trace-phase-engine = חילופי המנוע

# source-hash: 8e70bd55572ad8a7
trace-dir-send = אתה ◀◀ הם

# source-hash: f17669eef33b2e3b
trace-dir-recv = אתה ▶▶ הם

# source-hash: 72311e32f1637b11
trace-dir-both = אתה ◀▶ הם

# source-hash: 2f757c6ea93bd35d
trace-handshake-frame = מסגרת לחיצת יד

# source-hash: c35c3e65f2a5de13
trace-sealed-frame = מסגרת חתומה

# source-hash: 66e63ff8c07f80ac
trace-handshake-detail = seq { $seq } · { $bytes } · שכבה אחת בלבד — המסגרת הזאת היא עצמה חילופי המפתחות, ולכן עדיין אין מפתח לחתום בו. החתימה מתחילה ב־seq { $first_sealed_seq }.

# source-hash: 191500ba8d991da2
trace-layer0-tag = שכבה 0 · מעטפה

# source-hash: 423dd53b9b9f4281
trace-layer2-tag = שכבה 2 · מה שהמנוע שלהם קורא

# source-hash: ae1da2b90437e085
trace-layer2 = { $phase } ({ $plain_bytes } B, − { $tag_bytes } B תג)

# source-hash: e28ecb6c608ee0db
trace-burst-row-label = מסגרות { $phase }

# source-hash: c782dc594c85a37e
trace-burst-label = { $count } מסגרות · { $bytes }

# source-hash: 9bd8a7ea2af1944a
trace-burst-detail = { $count } מסגרות מאוחדות · { $bytes } בסך הכול

# source-hash: 2332b5d2e3628d71
trace-tally-seen-title = מה השרת שלנו ראה

# source-hash: 573f0f19ec3ebc0b
trace-tally-seen-frames = { $frames } מסגרות של טקסט מוצפן, { $bytes }

# source-hash: 1ef7dc7203713500
trace-tally-never-title = מה הוא לעולם אינו יכול לראות

# source-hash: 121223d18361f40f
trace-tally-never-code = מילות האימות, או המפתח שהן יצרו

# source-hash: 0f815a69c030af50
trace-tally-never-result = התשובה — מחושבת בתוך כל דפדפן


## privacy

# source-hash: 3f77256d34ae4afa
privacy-title = מה אנחנו שומרים

# source-hash: 961176d81cdcf7bc
privacy-never-title = מה שלעולם אין לנו

# source-hash: cf028bae9c03f4cd
privacy-never-bound = המספר שלך. הוא יוצא מהמכשיר שלך רק בתוך החישוב המוצפן — לעולם לא בצורה שאנחנו יכולים לקרוא.

# source-hash: 7138777736a43ef9
privacy-never-code = מילות האימות. הן לעולם אינן מגיעות אלינו בשום צורה — אפילו לא כגיבוב.

# source-hash: f253bfce4aff986b
privacy-never-result = התשובה. מחושבת בתוך כל דפדפן, לעולם לא נשלחת אלינו. הרשומות שלנו אומרות ש־Sounding הושלם — לעולם לא מה הוא אמר.

# source-hash: 6010700c0ec978d4
privacy-passing-title = בזמן ש־Sounding רץ

# source-hash: 700a3ccb4695e236
privacy-passing-no-analytics = דפי ההפעלה אינם כוללים ניתוח נתונים של צד שלישי או דיווח שגיאות.

# source-hash: 8c739b96b4bd2cd1
privacy-store-title = מה אנחנו כן שומרים, ולכמה זמן

# source-hash: 3eb6de328b1cd0f3
privacy-sign-in-title = אם אתה מתחבר

# source-hash: bb66b7335e556ae4
privacy-deletion-title = איך המחיקה עובדת



## security

# source-hash: 37db194c2dff5450
security-title = מודל האבטחה

# source-hash: 66b7df41f146e76c
security-threat-title = מי יכול לראות מה


## format

# source-hash: 0c1851cf0b803f27
format-countdown-days = { $days } ימ׳ { $hours } שע׳

# source-hash: 10b87dab79bb85fe
format-countdown-hours = { $hours } שע׳ { $minutes } דק׳

# source-hash: 206719d3a06a8ff2
format-countdown-minutes = { $minutes } דק׳

# source-hash: 2bd1e95ad347b689
format-countdown-seconds = { $seconds } שנ׳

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
shell-join-title = הצטרפות ל־Sounding

# source-hash: 089888d542c1e28b
shell-privacy-title = מה אנחנו שומרים

# source-hash: a890fd5b3e49f8c5
shell-security-title = מודל האבטחה


## locale

# source-hash: d3d641bd2c5ac58a
locale-switch-label = שפה

# source-hash: 3806c3dec896c9f9
locale-unreviewed-mark = טרם נבדק

# source-hash: 95f98cb8e61920c6
locale-unreviewed-notice = תרגום זה אוטומטי ועדיין לא נבדק על ידי מי שקורא עברית. במקום שבו הוא שונה מהאנגלית, האנגלית היא הקובעת.


## theme

# source-hash: fc7c8d4db751fb56
theme-label = מראה

# source-hash: 8c0f696513021422
theme-auto = אוטומטי

# source-hash: 23427bb933f75602
theme-light = בהיר

# source-hash: 34abd699f38d31d4
theme-dark = כהה
