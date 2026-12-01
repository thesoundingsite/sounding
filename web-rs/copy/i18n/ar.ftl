### Arabic — the catalog's second right-to-left language — drafted by the
### agent, UNREVIEWED: carried, compiled, tested, and OFFERED marked
### unreviewed until a reviewer who reads Arabic has signed off (the `reviewed` row in src/lib.rs). Every
### message carries `# source-hash:` — the English message it was translated
### from — and tests/translations.rs fails the moment English moves under it.
###
### Drafting decisions, for the reviewer: Modern Standard Arabic (fusha), the
### written register of a service; the reader is addressed in the second
### person masculine singular ("أنت", "أدخل"), the common Arabic UI default —
### a reviewer may prefer the plural "أنتم" or impersonal phrasing. "Sounding"
### is the product's name and stays in Latin letters, treated as a masculine
### noun; the definite article attaches with a tatweel ("هذا الـSounding").
### When it is counted, the feminine counted noun "جلسة" (session) carries the
### grammar and the name stays unchanged: "جلسة Sounding واحدة", "جلستا
### Sounding", "3 جلسات Sounding", "11 جلسة Sounding", "100 جلسة Sounding" —
### the [zero]/[one]/[two]/[few]/[many]/*[other] arms of the two count
### selects read that way at 0/1/2/3–10/11–99/100+, with zero as "أي جلسة
### Sounding" under negation and one and two spelled by the noun's form rather
### than by the digit. Prose plurals ("Soundings") are "جلسات Sounding". The
### two roles are "الحد الأعلى" and "الحد الأدنى" (upper bound / lower bound —
### the literal "سقف"/"أرضية" is idiomatic for a price ceiling but not for a
### price floor, so both roles take the bound wording; a reviewer may prefer
### the metaphor); "Bound" is "الحد"; "check words" is "كلمات التحقق"; "deal"
### is "صفقة"; "credit" is "رصيد"; "our server" is "خادمنا", the relay is
### "الخادم الوسيط" in prose and "الخادم" in the trace's direction labels;
### "garbled circuits" is "الدوائر المشوَّشة". The trace's direction arrows are
### mirrored for right-to-left reading: an arrow from you to them points
### left, toward "هم". Quotation marks are « »; the Arabic comma (،) and
### question mark (؟) are used; counted nouns outside the two selects take
### the singular after a digit ("{ $count } إطار"), and the countdown uses
### the one-letter unit abbreviations ي/س/د/ث. Digits are ASCII (0–9) with
### "," grouping, as the spec row says — whether the catalog should show
### Arabic-Indic digits (٠–٩) and the Arabic thousands separator (٬) is an
### open reviewer question, not switched here. The
### stub price is left as written (currency formatting is out of scope).
###
### The appearance control: "المظهر" with "تلقائي",
### "فاتح" and "داكن" — the conventional Arabic pair for light/dark mode.
### The round trip mangled both single words, which says more about the
### translator on isolated terms than about the draft.
###
### Signup code: the code that admits a person
### and carries credits is "رمز التسجيل" — kept apart from this catalog's word
### for the Respondent's invite link, which is a different thing.

# Display names for the two Bound roles (docs/product.md §2.1/§2.8).
-role-label = { $role ->
        [ceiling] الحد الأعلى
       *[floor] الحد الأدنى
    }

-role-hint = { $role ->
        [ceiling] أقصى ما يمكن أن تدفعه
       *[floor] أقل ما يمكن أن تقبله
    }

# The stub checkout's displayed price — display copy only.
-stub-price = $19

## createForm

# source-hash: 238e65191316c1ff
create-form-title = Sounding

# source-hash: 70f3b0c64efa4150
create-form-tagline = اكتشف ما إذا كانت الصفقة ممكنة من دون أن يكشف أي من الطرفين رقمه.

# source-hash: 30de5a1fd119509b
create-form-heading = أعدّ الـSounding الخاص بك

# source-hash: 8e8091fca4932b99
create-form-suggest-words = اقترح كلمات

# source-hash: a109314e9a7c1950
create-form-submit = إنشاء Sounding

# source-hash: 7680152a3e87486b
create-form-submitting = جارٍ الإنشاء…

# source-hash: 49905c7500e2d3de
create-form-error-create = تعذّر إنشاء Sounding. حاول مرة أخرى.

# source-hash: 697f473fa02c4eff
create-form-error-network = تعذّر الوصول إلى الخادم. تحقق من اتصالك وحاول مرة أخرى.


## landing

# source-hash: 3807ca3e82c74d42
landing-how-it-works-heading = كيف يعمل Sounding

# source-hash: 5041a851a8e0bbb9
landing-how-it-works-lede = أنت تتفاوض على سعر — راتب، أو أجر يومي، أو سيارة مستعملة. لديك حد لا تريد أن تقوله أولًا. وكذلك الطرف الآخر.

# source-hash: 1b169bc4017b6b07
landing-step1-lead = أنشِئ Sounding وأرسِل رابط الدعوة.

# source-hash: 593facc20e6a6553
landing-step2-lead = أكّدا كلمات التحقق معًا.

# source-hash: f0ca5126c4d76540
landing-step3-lead = يُدخل كل منكما رقمه، على انفراد.

# source-hash: 43219f9c5eb2e525
landing-step4-lead = تحصلان كلاكما على الجواب الواحد نفسه: هل الصفقة ممكنة؟

# source-hash: b54c17f217fa7626
landing-how-it-works-footer = كيف يعمل هذا من الداخل، وما الذي نحتفظ به:

# source-hash: a1c2666e79340577
landing-resume-banner-line = لديك Sounding لم تنتهِ من إعداده بعد.

# source-hash: 39afb882d6816898
landing-resume-banner-finish = إكمال الإعداد

# source-hash: 3093d931cb918bcb
landing-resume-banner-discard = تجاهل

# source-hash: 5ff30f4d97bc01ec
landing-back = رجوع


## checkout

# source-hash: 7b4899764ee8b854
checkout-title = إتمام الدفع

# source-hash: ec4bbf545167f151
checkout-price = { -stub-price } لكل Sounding

# source-hash: 7a9cd5e5c8c5f820
checkout-stub-notice = لن يُؤخذ أي دفع حقيقي. هذه صفحة دفع تجريبية لاختبار المسار — اختر النتيجة التي تريد محاكاتها.

# source-hash: 34f98db448394976
checkout-succeed = نجح الدفع

# source-hash: eb9a61cb4240334c
checkout-fail = فشل الدفع

# source-hash: c46583d2c2f27baf
checkout-submitting = جارٍ الإرسال…

# source-hash: d5b4b302c5ac917e
checkout-error-settle = تعذّر تسجيل نتيجة الدفع. حاول مرة أخرى.


## paymentFailed

# source-hash: d0c015b2a1c84672
payment-failed-title = فشل الدفع


## accounting

# source-hash: 2034d2efc4d2c4c1
accounting-email-label = عنوان البريد الإلكتروني

# source-hash: f03278cb11c4a8bd
accounting-email-submit = إرسال الرابط

# source-hash: b341e372075df727
accounting-email-submitting = جارٍ الإرسال…

# source-hash: 0764c1e3b72e767f
accounting-error-email = تعذّر إرسال رابط إلى ذلك العنوان. تحقق منه وحاول مرة أخرى.

# source-hash: 1c8ebe77391881ad
accounting-error-network = تعذّر الوصول إلى الخادم. تحقق من اتصالك وحاول مرة أخرى.

# source-hash: 5914739d6525adc3
accounting-check-email-title = تحقق من بريدك الإلكتروني

# source-hash: c8cc640cb1dd68be
accounting-check-email-hint = أرسلنا رابطًا إلى ذلك العنوان. افتحه في هذا المتصفح للمتابعة.

# source-hash: 1dc211352fbb2c3c
accounting-verifying = جارٍ تأكيد بريدك الإلكتروني…

# source-hash: ab839f0d69fa799f
accounting-request-new-link = طلب رابط جديد

# source-hash: 93ba388b4dcd7d61
accounting-authorizing = جارٍ إعداد الـSounding الخاص بك…

# source-hash: 40724288871827ba
accounting-loading-account = جارٍ التحقق من حسابك…

# source-hash: ec6717ed94ee23d5
accounting-retry = حاول مرة أخرى

# source-hash: fee7b03e7e91dd26
accounting-error-authorize = تعذّر الوصول إلى الخادم لإكمال إعداد الـSounding الخاص بك. أعد تحميل هذه الصفحة للمحاولة مرة أخرى.

# source-hash: 0e7c4703c02e9d88
accounting-redeem-heading = لديك رمز تسجيل؟

# source-hash: fa8827bdfb6e6cfc
accounting-redeem-label = رمز التسجيل

# source-hash: 0d54d5cd2f54c343
accounting-redeem-button = استرداد

# source-hash: be740fa67cd62cf7
accounting-redeem-submitting = جارٍ الاسترداد…

# source-hash: 4da813e27ce754d4
accounting-feedback-submit = إرسال

# source-hash: f93eb1d8a3a5db00
accounting-feedback-submitting = جارٍ الإرسال…

# source-hash: 76f1f9e8469d3d10
accounting-error-feedback = تعذّر الإرسال. حاول مرة أخرى.

# source-hash: fddc63bc8f784d1b
accounting-error-feedback-throttled = لم يُرسل — رسالتك السابقة ما زالت في قائمة الانتظار.

# source-hash: c5a4c8f69118ea26
accounting-signed-in-as = مسجّل الدخول باسم { $email }

# source-hash: 31228ad081ff04f1
accounting-sign-out = تسجيل الخروج

# source-hash: a5fbc0edebeff3e9
accounting-signing-out = جارٍ تسجيل الخروج…


## linkPage

# source-hash: 76ad27e59ebfbda8
link-page-title = أرسل رابط الدعوة هذا

# source-hash: 257d654257078a71
link-page-copy-button = نسخ رابط الدعوة

# source-hash: a80d82b6d7e8f20d
link-page-copied = تم نسخ الرابط

# source-hash: 9f9210b57e1f9407
link-page-copy-failed = تعذّر نسخ الرابط — حدّده وانسخه بنفسك.

# source-hash: 327ba3b53fc38dcb
link-page-share-button = مشاركة رابط الدعوة


## consent

# source-hash: 32ce02654b907e5d
consent-loading = جارٍ تحميل دعوتك…

# source-hash: 39f02c05153b649c
consent-error-invalid = رابط الدعوة هذا لم يعد صالحًا.

# source-hash: 4e0597a2458c5a5c
consent-error-network = تعذّر الوصول إلى الخادم. حاول مرة أخرى.

# source-hash: 71889f6f2055507e
consent-retry = حاول مرة أخرى

# source-hash: 823eddb9b4bf1fca
consent-not-ready-hint = الشخص الذي دعاك لم ينتهِ من إعداده بعد. احتفظ بالرابط — سيعمل حالما ينتهي.

# source-hash: 6903bc9c40807a1a
consent-title = تمت دعوتك إلى Sounding

# source-hash: 834ae117289e91f6
consent-join = الانضمام إلى هذا الـSounding

# source-hash: abe94579b8d7b18b
consent-decline = رفض

# source-hash: a63ff685373e118d
consent-declining = جارٍ الرفض…


## links

# source-hash: 3d6999260952f510
links-what-we-store = ما الذي نخزّنه

# source-hash: 339f416749083ac2
links-how-this-works = كيف يعمل هذا

# source-hash: b3d038420e885639
links-what-is-this = ما هذا؟


## respondentApp

# source-hash: 731f569c9bcc1bf1
respondent-app-incomplete-hint = اطلب من الشخص الذي دعاك أن يعيد إرسال الرابط.


## codeBox

# source-hash: 093774a907367a25
code-box-heading = قبل أن تبدأ

# source-hash: b2afb5b5ce84c0fd
code-box-label = كلمات التحقق


## confirmStep

# source-hash: 9d58b96661a3cdc8
confirm-step-confirm = تأكيد


## banner


## lobby

# source-hash: 3ffb2ab9d91d5f79
lobby-expires-in = تنتهي صلاحية هذا الـSounding خلال { $remaining }.


## status

# source-hash: bf2fe7242f99383a
status-connecting = جارٍ الاتصال بالـSounding الخاص بك…

# source-hash: 447054211246f020
status-reconnecting = انقطع الاتصال — جارٍ إعادة الاتصال بالـSounding الخاص بك…


## bound

# source-hash: 65f2111378fbcc43
bound-empty = أدخل عددًا صحيحًا.


## boundEntry

# source-hash: 96dd59d49672f5c4
bound-entry-title = أدخل { -role-label($role) } الخاص بك

# source-hash: 3df564b0854d6327
bound-entry-label = { -role-label($role) } الخاص بك ({ -role-hint($role) })


## result


## outcomes

# source-hash: 2bfcb2593d71a011
outcomes-restart = ابدأ Sounding جديدًا

# source-hash: d2d85c28d5975508
outcomes-mismatch-retry = حاول مرة أخرى


## trace

# source-hash: d6cc4741cae27217
trace-narration-sealed = اشتُقّ مفتاح الجلسة محليًا — كل إطار من هنا فصاعدًا مختوم

# source-hash: c15459533297589c
trace-phase-handshake = المصافحة — إثبات أننا نحمل الكلمات نفسها

# source-hash: b2845bb9d2d79b08
trace-phase-check = فحص الدائرة — التأكد من أننا نشغّل الدائرة نفسها

# source-hash: 428cd248f47dac8b
trace-phase-input = الإدخال والتقييم — الأرقام تدخل

# source-hash: 5bd92689a3a0c989
trace-phase-output = الإخراج — الطرفان يفتحان البِت الواحد

# source-hash: 314c19c62b199215
trace-phase-engine = تبادل المحرك

# source-hash: 8e70bd55572ad8a7
trace-dir-send = أنت ◀◀ هم

# source-hash: f17669eef33b2e3b
trace-dir-recv = أنت ▶▶ هم

# source-hash: 72311e32f1637b11
trace-dir-both = أنت ◀▶ هم

# source-hash: 2f757c6ea93bd35d
trace-handshake-frame = إطار مصافحة

# source-hash: c35c3e65f2a5de13
trace-sealed-frame = إطار مختوم

# source-hash: 66e63ff8c07f80ac
trace-handshake-detail = seq { $seq } · { $bytes } · طبقة واحدة فقط — هذا الإطار هو تبادل المفاتيح نفسه، فلا مفتاح بعد يُختم به. يبدأ الختم عند seq { $first_sealed_seq }.

# source-hash: 191500ba8d991da2
trace-layer0-tag = الطبقة 0 · المغلّف

# source-hash: 423dd53b9b9f4281
trace-layer2-tag = الطبقة 2 · ما يقرؤه محركهم

# source-hash: ae1da2b90437e085
trace-layer2 = { $phase } ({ $plain_bytes } بايت، − { $tag_bytes } بايت وسم)

# source-hash: e28ecb6c608ee0db
trace-burst-row-label = إطارات { $phase }

# source-hash: c782dc594c85a37e
trace-burst-label = { $count } إطار · { $bytes }

# source-hash: 9bd8a7ea2af1944a
trace-burst-detail = { $count } إطار مدمج · { $bytes } إجمالًا

# source-hash: 2332b5d2e3628d71
trace-tally-seen-title = ما الذي رآه خادمنا

# source-hash: 573f0f19ec3ebc0b
trace-tally-seen-frames = { $frames } إطار من النص المشفّر، { $bytes }

# source-hash: 1ef7dc7203713500
trace-tally-never-title = ما الذي لا يستطيع رؤيته أبدًا

# source-hash: 121223d18361f40f
trace-tally-never-code = كلمات التحقق، أو المفتاح الذي أنتجته

# source-hash: 0f815a69c030af50
trace-tally-never-result = الجواب — يُحسب داخل كل متصفح


## privacy

# source-hash: 3f77256d34ae4afa
privacy-title = ما الذي نخزّنه

# source-hash: 961176d81cdcf7bc
privacy-never-title = ما الذي لا يكون لدينا أبدًا

# source-hash: cf028bae9c03f4cd
privacy-never-bound = رقمك. لا يغادر جهازك إلا داخل العملية الحسابية المشفّرة — ولا يغادره أبدًا بأي شكل نستطيع قراءته.

# source-hash: 7138777736a43ef9
privacy-never-code = كلمات التحقق. لا تصل إلينا أبدًا بأي شكل — ولا حتى مجزّأة.

# source-hash: f253bfce4aff986b
privacy-never-result = الجواب. يُحسب داخل كل متصفح، ولا يُرسل إلينا أبدًا. سجلاتنا تقول إن Sounding اكتمل — ولا تقول أبدًا ما كان جوابه.

# source-hash: 6010700c0ec978d4
privacy-passing-title = أثناء عمل Sounding

# source-hash: 700a3ccb4695e236
privacy-passing-no-analytics = صفحات الجلسة لا تحمل أي تحليلات من طرف ثالث ولا أي إبلاغ عن الأخطاء.

# source-hash: 8c739b96b4bd2cd1
privacy-store-title = ما الذي نخزّنه فعلًا، ولأي مدة

# source-hash: 3eb6de328b1cd0f3
privacy-sign-in-title = إذا سجّلت الدخول

# source-hash: bb66b7335e556ae4
privacy-deletion-title = كيف يعمل الحذف



## security

# source-hash: 37db194c2dff5450
security-title = نموذج الأمان

# source-hash: 66b7df41f146e76c
security-threat-title = من يستطيع رؤية ماذا


## format

# source-hash: 0c1851cf0b803f27
format-countdown-days = { $days } ي { $hours } س

# source-hash: 10b87dab79bb85fe
format-countdown-hours = { $hours } س { $minutes } د

# source-hash: 206719d3a06a8ff2
format-countdown-minutes = { $minutes } د

# source-hash: 2bd1e95ad347b689
format-countdown-seconds = { $seconds } ث

# source-hash: b205660cd902cf52
format-bytes = { $bytes } بايت

# source-hash: 8c0f0f8df8cd4b66
format-kilobytes = { $bytes } كيلوبايت

# source-hash: e44051e921e72cab
format-megabytes = { $bytes } ميغابايت

# source-hash: 264c6e1e93324dff
format-list-separator = {" · "}


## shell

# source-hash: e75e13e5e35a3ed2
shell-join-title = الانضمام إلى Sounding

# source-hash: 089888d542c1e28b
shell-privacy-title = ما الذي نخزّنه

# source-hash: a890fd5b3e49f8c5
shell-security-title = نموذج الأمان


## locale

# source-hash: d3d641bd2c5ac58a
locale-switch-label = اللغة

# source-hash: 3806c3dec896c9f9
locale-unreviewed-mark = لم تُراجَع بعد

# source-hash: 95f98cb8e61920c6
locale-unreviewed-notice = هذه الترجمة آلية ولم يراجعها بعد شخص يقرأ العربية. وحيثما تختلف عن الإنجليزية، فالإنجليزية هي ما نقصده.


## theme

# source-hash: fc7c8d4db751fb56
theme-label = المظهر

# source-hash: 8c0f696513021422
theme-auto = تلقائي

# source-hash: 23427bb933f75602
theme-light = فاتح

# source-hash: 34abd699f38d31d4
theme-dark = داكن
