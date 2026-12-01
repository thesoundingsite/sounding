### Russian, drafted by the agent, UNREVIEWED: carried, compiled, tested,
### and OFFERED marked unreviewed until a reviewer who reads Russian
### has signed off (the `reviewed` row in src/lib.rs). Every message carries
### `# source-hash:` — the English message it was translated from — and
### tests/translations.rs fails the moment English moves under it.
###
### Drafting decisions, for the reviewer: the voice is "вы" (lowercase — the
### neutral polite form for a service handling salaries and prices; the
### capitalised "Вы" of business letters would read stiff on a screen), and
### the product avoids gendered first-person forms ("Я передам слова
### самостоятельно", not "сам/сама"). "Sounding" is the product's name and
### stays in Latin letters, treated as a masculine indeclinable noun ("один
### Sounding", "этот Sounding", "у вас 5 Sounding") — a reviewer may prefer
### a declined Cyrillic form. "Bound" is "предел", and the two roles are its
### halves: "верхний предел" (ceiling) and "нижний предел" (floor), both
### masculine so nominative and accusative coincide wherever the term is
### spliced in ("Ваш верхний предел", "Отправить нижний предел"); the more
### idiomatic "потолок"/"пол" pair was passed over because "пол" also means
### gender. The terms are lowercase because every use is mid-sentence.
### "Check words" is "контрольные слова"; "deal" is "сделка"; the relay is
### "наш сервер" in prose and "сервер" in the trace's direction labels (no
### "ретранслятор" anywhere); "garbled circuits" is "искажённые схемы",
### with the English term kept in parentheses on /about/security. The letter "ё"
### is written throughout. Quotation marks are « » with „ “ inside them;
### the stub price is left as written (currency formatting is out of
### scope). CLDR ru: 1, 21, 31 → one; 2–4, 22–24 → few; 0, 5–20, 25–30 → many;
### `other` is fractions only and never reached for whole numbers — its arm
### mirrors [many]. With the name indeclinable the arms differ only in the
### verb: "Остался 1 Sounding" / "Осталось 2 Sounding" / "Осталось 5
### Sounding", and "У вас 21 Sounding. Запуск этого использует его." reads
### as CLDR says it should. The countdown units are "дн." "ч" "мин" "сек" ("с" alone
### round-trips as the preposition "with"; "сек" is the everyday UI form).
### Reviewer question: the spec row groups digits with the narrow no-break
### space (U+202F); CLDR ru uses the ordinary no-break space (U+00A0) —
### visually close, and not this catalog's to change (src/lib.rs).
###
### The appearance control: "Оформление" with
### "Системная", "Светлая" and "Тёмная" — the three feminine to agree
### with «тема». "Системная" rather than "Авто", which the round trip read
### as "automobile": beside two colour words it is genuinely ambiguous. A
### reviewer may still prefer "Авто", or "Как в системе".
###
### Signup code: the code that admits a person
### and carries credits is "регистрационный код" — kept apart from this catalog's word
### for the Respondent's invite link, which is a different thing.

# Display names for the two Bound roles (docs/product.md §2.1/§2.8).
-role-label = { $role ->
        [ceiling] верхний предел
       *[floor] нижний предел
    }

-role-hint = { $role ->
        [ceiling] максимум, который вы заплатили бы
       *[floor] минимум, который вы приняли бы
    }

# The stub checkout's displayed price — display copy only.
-stub-price = $19


## createForm

# source-hash: 238e65191316c1ff
create-form-title = Sounding

# source-hash: 70f3b0c64efa4150
create-form-tagline = Узнайте, возможна ли сделка, — и ни одной из сторон не придётся раскрывать своё число.

# source-hash: 30de5a1fd119509b
create-form-heading = Настройте свой Sounding

# source-hash: 8e8091fca4932b99
create-form-suggest-words = Предложить слова

# source-hash: a109314e9a7c1950
create-form-submit = Создать Sounding

# source-hash: 7680152a3e87486b
create-form-submitting = Создание…

# source-hash: 49905c7500e2d3de
create-form-error-create = Не удалось создать Sounding. Попробуйте ещё раз.

# source-hash: 697f473fa02c4eff
create-form-error-network = Не удалось связаться с сервером. Проверьте подключение и попробуйте ещё раз.


## landing

# source-hash: 3807ca3e82c74d42
landing-how-it-works-heading = Как работает Sounding

# source-hash: 5041a851a8e0bbb9
landing-how-it-works-lede = Вы договариваетесь о цене — зарплате, дневной ставке, подержанной машине. У вас есть предел, который вы не хотите называть первым. У другой стороны — тоже.

# source-hash: 1b169bc4017b6b07
landing-step1-lead = Создайте Sounding и отправьте ссылку-приглашение.

# source-hash: 593facc20e6a6553
landing-step2-lead = Вместе подтвердите контрольные слова.

# source-hash: f0ca5126c4d76540
landing-step3-lead = Каждый из вас вводит своё число — приватно.

# source-hash: 43219f9c5eb2e525
landing-step4-lead = Вы оба получаете один и тот же единственный ответ: возможна ли сделка?

# source-hash: b54c17f217fa7626
landing-how-it-works-footer = Как это устроено изнутри и что мы храним:

# source-hash: a1c2666e79340577
landing-resume-banner-line = У вас есть Sounding, настройку которого вы не завершили.

# source-hash: 39afb882d6816898
landing-resume-banner-finish = Завершить настройку

# source-hash: 3093d931cb918bcb
landing-resume-banner-discard = Отказаться

# source-hash: 5ff30f4d97bc01ec
landing-back = Назад


## checkout

# source-hash: 7b4899764ee8b854
checkout-title = Завершите оплату

# source-hash: ec4bbf545167f151
checkout-price = { -stub-price } за один Sounding

# source-hash: 7a9cd5e5c8c5f820
checkout-stub-notice = Реальная оплата не будет списана. Это тестовая заглушка для проверки процесса — выберите исход, который хотите смоделировать.

# source-hash: 34f98db448394976
checkout-succeed = Оплата прошла

# source-hash: eb9a61cb4240334c
checkout-fail = Оплата не прошла

# source-hash: c46583d2c2f27baf
checkout-submitting = Отправка…

# source-hash: d5b4b302c5ac917e
checkout-error-settle = Не удалось записать результат оплаты. Попробуйте ещё раз.


## paymentFailed

# source-hash: d0c015b2a1c84672
payment-failed-title = Оплата не прошла


## accounting

# source-hash: 2034d2efc4d2c4c1
accounting-email-label = Адрес электронной почты

# source-hash: f03278cb11c4a8bd
accounting-email-submit = Отправить ссылку

# source-hash: b341e372075df727
accounting-email-submitting = Отправка…

# source-hash: 0764c1e3b72e767f
accounting-error-email = Не удалось отправить ссылку на этот адрес. Проверьте его и попробуйте ещё раз.

# source-hash: 1c8ebe77391881ad
accounting-error-network = Не удалось связаться с сервером. Проверьте подключение и попробуйте ещё раз.

# source-hash: 5914739d6525adc3
accounting-check-email-title = Проверьте почту

# source-hash: c8cc640cb1dd68be
accounting-check-email-hint = Мы отправили ссылку на этот адрес. Откройте её в этом браузере, чтобы продолжить.

# source-hash: 1dc211352fbb2c3c
accounting-verifying = Подтверждаем вашу почту…

# source-hash: ab839f0d69fa799f
accounting-request-new-link = Запросить новую ссылку

# source-hash: 93ba388b4dcd7d61
accounting-authorizing = Настраиваем ваш Sounding…

# source-hash: 40724288871827ba
accounting-loading-account = Проверяем ваш аккаунт…

# source-hash: ec6717ed94ee23d5
accounting-retry = Попробовать ещё раз

# source-hash: fee7b03e7e91dd26
accounting-error-authorize = Не удалось связаться с сервером, чтобы завершить настройку вашего Sounding. Перезагрузите страницу и попробуйте ещё раз.

# source-hash: 0e7c4703c02e9d88
accounting-redeem-heading = Есть регистрационный код?

# source-hash: fa8827bdfb6e6cfc
accounting-redeem-label = Регистрационный код

# source-hash: 0d54d5cd2f54c343
accounting-redeem-button = Активировать

# source-hash: be740fa67cd62cf7
accounting-redeem-submitting = Активация…

# source-hash: 4da813e27ce754d4
accounting-feedback-submit = Отправить

# source-hash: f93eb1d8a3a5db00
accounting-feedback-submitting = Отправка…

# source-hash: 76f1f9e8469d3d10
accounting-error-feedback = Не удалось отправить. Попробуйте ещё раз.

# source-hash: fddc63bc8f784d1b
accounting-error-feedback-throttled = Не отправлено — ваше предыдущее сообщение всё ещё в очереди.

# source-hash: c5a4c8f69118ea26
accounting-signed-in-as = Вы вошли как { $email }

# source-hash: 31228ad081ff04f1
accounting-sign-out = Выйти

# source-hash: a5fbc0edebeff3e9
accounting-signing-out = Выход…


## linkPage

# source-hash: 76ad27e59ebfbda8
link-page-title = Отправьте эту ссылку-приглашение

# source-hash: 257d654257078a71
link-page-copy-button = Скопировать ссылку-приглашение

# source-hash: a80d82b6d7e8f20d
link-page-copied = Ссылка скопирована

# source-hash: 9f9210b57e1f9407
link-page-copy-failed = Не удалось скопировать ссылку — выделите её и скопируйте сами.

# source-hash: 327ba3b53fc38dcb
link-page-share-button = Поделиться ссылкой-приглашением


## consent

# source-hash: 32ce02654b907e5d
consent-loading = Загружаем ваше приглашение…

# source-hash: 39f02c05153b649c
consent-error-invalid = Эта ссылка-приглашение больше недействительна.

# source-hash: 4e0597a2458c5a5c
consent-error-network = Не удалось связаться с сервером. Попробуйте ещё раз.

# source-hash: 71889f6f2055507e
consent-retry = Попробовать ещё раз

# source-hash: 823eddb9b4bf1fca
consent-not-ready-hint = Пригласивший вас человек ещё не завершил настройку. Сохраните ссылку — она заработает, как только он закончит.

# source-hash: 6903bc9c40807a1a
consent-title = Вас пригласили в Sounding

# source-hash: 834ae117289e91f6
consent-join = Присоединиться к этому Sounding

# source-hash: abe94579b8d7b18b
consent-decline = Отклонить

# source-hash: a63ff685373e118d
consent-declining = Отклоняем…


## links

# source-hash: 3d6999260952f510
links-what-we-store = Что мы храним

# source-hash: 339f416749083ac2
links-how-this-works = Как это работает

# source-hash: b3d038420e885639
links-what-is-this = Что это?


## respondentApp

# source-hash: 731f569c9bcc1bf1
respondent-app-incomplete-hint = Попросите пригласившего вас человека отправить ссылку ещё раз.


## codeBox

# source-hash: 093774a907367a25
code-box-heading = Прежде чем начать

# source-hash: b2afb5b5ce84c0fd
code-box-label = Контрольные слова


## confirmStep

# source-hash: 9d58b96661a3cdc8
confirm-step-confirm = Подтвердить


## banner


## lobby

# source-hash: 3ffb2ab9d91d5f79
lobby-expires-in = Этот Sounding истекает через { $remaining }.


## status

# source-hash: bf2fe7242f99383a
status-connecting = Подключаемся к вашему Sounding…

# source-hash: 447054211246f020
status-reconnecting = Соединение прервалось — переподключаемся к вашему Sounding…


## bound

# source-hash: 65f2111378fbcc43
bound-empty = Введите целое число.


## boundEntry

# source-hash: 96dd59d49672f5c4
bound-entry-title = Введите свой { -role-label($role) }

# source-hash: 3df564b0854d6327
bound-entry-label = Ваш { -role-label($role) } ({ -role-hint($role) })


## result


## outcomes

# source-hash: 2bfcb2593d71a011
outcomes-restart = Начать новый Sounding

# source-hash: d2d85c28d5975508
outcomes-mismatch-retry = Попробовать ещё раз


## trace

# source-hash: d6cc4741cae27217
trace-narration-sealed = ключ сеанса вычислен локально — каждый кадр начиная отсюда запечатан

# source-hash: c15459533297589c
trace-phase-handshake = рукопожатие — доказываем, что у нас одни и те же слова

# source-hash: b2845bb9d2d79b08
trace-phase-check = проверка схемы — убеждаемся, что у нас одна и та же схема

# source-hash: 428cd248f47dac8b
trace-phase-input = ввод и вычисление — числа входят

# source-hash: 5bd92689a3a0c989
trace-phase-output = вывод — обе стороны открывают тот самый один бит

# source-hash: 314c19c62b199215
trace-phase-engine = обмен движка

# source-hash: 8e70bd55572ad8a7
trace-dir-send = вы ▶▶ они

# source-hash: f17669eef33b2e3b
trace-dir-recv = вы ◀◀ они

# source-hash: 72311e32f1637b11
trace-dir-both = вы ◀▶ они

# source-hash: 2f757c6ea93bd35d
trace-handshake-frame = кадр рукопожатия

# source-hash: c35c3e65f2a5de13
trace-sealed-frame = запечатанный кадр

# source-hash: 66e63ff8c07f80ac
trace-handshake-detail = seq { $seq } · { $bytes } · только один слой — этот кадр И ЕСТЬ обмен ключами, поэтому ключа, под которым можно было бы запечатывать, ещё нет. Запечатывание начинается с seq { $first_sealed_seq }.

# source-hash: 191500ba8d991da2
trace-layer0-tag = слой 0 · конверт

# source-hash: 423dd53b9b9f4281
trace-layer2-tag = слой 2 · что читает их движок

# source-hash: ae1da2b90437e085
trace-layer2 = { $phase } ({ $plain_bytes } Б, − { $tag_bytes } Б тег)

# source-hash: e28ecb6c608ee0db
trace-burst-row-label = кадры: { $phase }

# source-hash: c782dc594c85a37e
trace-burst-label = кадров: { $count } · { $bytes }

# source-hash: 9bd8a7ea2af1944a
trace-burst-detail = объединено кадров: { $count } · всего { $bytes }

# source-hash: 2332b5d2e3628d71
trace-tally-seen-title = Что видел наш сервер

# source-hash: 573f0f19ec3ebc0b
trace-tally-seen-frames = кадров шифротекста: { $frames }, { $bytes }

# source-hash: 1ef7dc7203713500
trace-tally-never-title = Чего он не может увидеть никогда

# source-hash: 121223d18361f40f
trace-tally-never-code = контрольные слова или ключ, выведенный из них

# source-hash: 0f815a69c030af50
trace-tally-never-result = ответ — вычисляется внутри каждого браузера


## privacy

# source-hash: 3f77256d34ae4afa
privacy-title = Что мы храним

# source-hash: 961176d81cdcf7bc
privacy-never-title = Чего у нас никогда нет

# source-hash: cf028bae9c03f4cd
privacy-never-bound = Ваше число. Оно покидает ваше устройство только внутри зашифрованного вычисления — никогда в виде, который мы могли бы прочитать.

# source-hash: 7138777736a43ef9
privacy-never-code = Контрольные слова. Они никогда не попадают к нам ни в каком виде — даже в виде хеша.

# source-hash: f253bfce4aff986b
privacy-never-result = Ответ. Вычисляется внутри каждого браузера, нам никогда не отправляется. В наших записях сказано, что Sounding завершился, — и никогда, каким был ответ.

# source-hash: 6010700c0ec978d4
privacy-passing-title = Пока Sounding выполняется

# source-hash: 700a3ccb4695e236
privacy-passing-no-analytics = Страницы сеанса не содержат ни сторонней аналитики, ни сторонних систем отчётов об ошибках.

# source-hash: 8c739b96b4bd2cd1
privacy-store-title = Что мы всё-таки храним и как долго

# source-hash: 3eb6de328b1cd0f3
privacy-sign-in-title = Если вы входите в аккаунт

# source-hash: bb66b7335e556ae4
privacy-deletion-title = Как работает удаление



## security

# source-hash: 37db194c2dff5450
security-title = Модель безопасности

# source-hash: 66b7df41f146e76c
security-threat-title = Кто что мог бы увидеть


## format

# source-hash: 0c1851cf0b803f27
format-countdown-days = { $days } дн. { $hours } ч

# source-hash: 10b87dab79bb85fe
format-countdown-hours = { $hours } ч { $minutes } мин

# source-hash: 206719d3a06a8ff2
format-countdown-minutes = { $minutes } мин

# source-hash: 2bd1e95ad347b689
format-countdown-seconds = { $seconds } сек

# source-hash: b205660cd902cf52
format-bytes = { $bytes } Б

# source-hash: 8c0f0f8df8cd4b66
format-kilobytes = { $bytes } КБ

# source-hash: e44051e921e72cab
format-megabytes = { $bytes } МБ

# source-hash: 264c6e1e93324dff
format-list-separator = {" · "}


## shell

# source-hash: e75e13e5e35a3ed2
shell-join-title = Присоединиться к Sounding

# source-hash: 089888d542c1e28b
shell-privacy-title = Что мы храним

# source-hash: a890fd5b3e49f8c5
shell-security-title = Модель безопасности


## locale

# source-hash: d3d641bd2c5ac58a
locale-switch-label = Язык

# source-hash: 3806c3dec896c9f9
locale-unreviewed-mark = не проверено

# source-hash: 95f98cb8e61920c6
locale-unreviewed-notice = Этот перевод выполнен автоматически и ещё не проверен человеком, читающим по-русски. Там, где он расходится с английским текстом, мы имеем в виду английский.


## theme

# source-hash: fc7c8d4db751fb56
theme-label = Оформление

# source-hash: 8c0f696513021422
theme-auto = Системная

# source-hash: 23427bb933f75602
theme-light = Светлая

# source-hash: 34abd699f38d31d4
theme-dark = Тёмная
