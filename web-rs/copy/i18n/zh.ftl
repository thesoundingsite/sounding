### Simplified Chinese, drafted by the agent, UNREVIEWED: carried,
### compiled, tested, and OFFERED marked unreviewed until a reviewer who reads Chinese
### has signed off (the `reviewed` row in src/lib.rs). Every message carries
### `# source-hash:` — the English message it was translated from — and
### tests/translations.rs fails the moment English moves under it.
###
### Drafting decisions, for the reviewer: Simplified Chinese (简体), mainland
### conventions. The reader is addressed as "你", not "您": the English voice
### is plain and peer-to-peer ("we", "you", "tell us"), and "你" is the
### mainland consumer-app default, while "您" reads as customer-service
### register — a reviewer may prefer "您" for a product about salaries and
### prices, and the swap is mechanical. "Sounding" is the product's name and
### stays in Latin letters (Chinese has no grammatical gender): counted with
### "个" as a thing ("一个 Sounding") and with "次" as a run where credits
### are counted ("还剩 3 次 Sounding"); a space separates Latin letters and
### digits from Chinese characters. The two roles are "上限" and "下限"
### (你最多愿意付的价 / 你最少能接受的价); "check words" is "校验词";
### "Bound" — the number itself, ceiling or floor — is "限价" (a reviewer
### may prefer "界限"); "deal" is "成交"; "credit" is "额度"; the relay is
### "我们的服务器" in prose, "中继服务器" where the English says "our relay",
### and "中继" in the trace's direction labels and technical lines; "garbled
### circuits" is "混淆电路"; Initiator / Respondent are "发起方" / "应答方";
### "the other party" is "对方". Prose uses full-width punctuation
### (，。：？！（）) and “ ” for quotation marks (GB/T 15834, horizontal
### text; 「 」 is the Taiwan / Hong Kong and vertical-text convention); the
### English em dash is the Chinese 破折号 "——"; the trace drawer's " · "
### separators stay. Digit grouping is "," as the spec row says, which is
### also the mainland convention for Arabic numerals (no reviewer question
### there). The stub price is left as written (currency formatting is out of
### scope). CLDR zh has no plural category but `other`, and Chinese does
### not inflect for number: the two count selects keep the exact [1] arm
### only for the sentence shape ("就会用掉它" vs "会用掉 1 次") and *[other]
### reads the same at 0, 2, 5, and 21 ("还剩 0 次 Sounding"). Known gap,
### not fixed here: this catalog sits under
### the primary subtag `zh`, so negotiation from navigator.languages sends
### zh-TW / zh-Hant visitors to Simplified as well.
###
### The appearance control: "外观" with "自动", "浅色"
### and "深色" — the pair 浅色/深色 rather than 亮色/暗色, the wording the
### major Simplified UIs use; a reviewer should confirm that preference.
###
### Signup code: the code that admits a person
### and carries credits is "注册码" — kept apart from this catalog's word
### for the Respondent's invite link, which is a different thing.

# Display names for the two Bound roles (docs/product.md §2.1/§2.8).
-role-label = { $role ->
        [ceiling] 上限
       *[floor] 下限
    }

-role-hint = { $role ->
        [ceiling] 你最多愿意付的价
       *[floor] 你最少能接受的价
    }

# The stub checkout's displayed price — display copy only.
-stub-price = $19

## createForm

# source-hash: 238e65191316c1ff
create-form-title = Sounding

# source-hash: 70f3b0c64efa4150
create-form-tagline = 不用双方透露各自的数字，就能知道是否有可能成交。

# source-hash: 30de5a1fd119509b
create-form-heading = 设置你的 Sounding

# source-hash: 8e8091fca4932b99
create-form-suggest-words = 推荐几个词

# source-hash: a109314e9a7c1950
create-form-submit = 创建一个 Sounding

# source-hash: 7680152a3e87486b
create-form-submitting = 正在创建……

# source-hash: 49905c7500e2d3de
create-form-error-create = 无法创建 Sounding。请重试。

# source-hash: 697f473fa02c4eff
create-form-error-network = 无法连接服务器。请检查网络后重试。


## landing

# source-hash: 3807ca3e82c74d42
landing-how-it-works-heading = Sounding 是怎么运作的

# source-hash: 5041a851a8e0bbb9
landing-how-it-works-lede = 你正在谈一个价格——薪资、日薪、一辆二手车。你心里有个限度，不想先说出口。对方也一样。

# source-hash: 1b169bc4017b6b07
landing-step1-lead = 创建一个 Sounding，把邀请链接发过去。

# source-hash: 593facc20e6a6553
landing-step2-lead = 一起确认校验词。

# source-hash: f0ca5126c4d76540
landing-step3-lead = 你们各自私下输入自己的数字。

# source-hash: 43219f9c5eb2e525
landing-step4-lead = 你们两人得到同一个答案：有没有可能成交？

# source-hash: b54c17f217fa7626
landing-how-it-works-footer = 底层是怎么运作的，以及我们保留什么：

# source-hash: a1c2666e79340577
landing-resume-banner-line = 你有一个尚未设置完成的 Sounding。

# source-hash: 39afb882d6816898
landing-resume-banner-finish = 完成设置

# source-hash: 3093d931cb918bcb
landing-resume-banner-discard = 放弃

# source-hash: 5ff30f4d97bc01ec
landing-back = 返回


## checkout

# source-hash: 7b4899764ee8b854
checkout-title = 完成付款

# source-hash: ec4bbf545167f151
checkout-price = 每个 Sounding { -stub-price }

# source-hash: 7a9cd5e5c8c5f820
checkout-stub-notice = 不会真的收取任何款项。这是用来测试流程的模拟结账页——请选择你想模拟的结果。

# source-hash: 34f98db448394976
checkout-succeed = 付款成功

# source-hash: eb9a61cb4240334c
checkout-fail = 付款失败

# source-hash: c46583d2c2f27baf
checkout-submitting = 正在发送……

# source-hash: d5b4b302c5ac917e
checkout-error-settle = 无法记录付款结果。请重试。


## paymentFailed

# source-hash: d0c015b2a1c84672
payment-failed-title = 付款失败


## accounting

# source-hash: 2034d2efc4d2c4c1
accounting-email-label = 邮箱地址

# source-hash: f03278cb11c4a8bd
accounting-email-submit = 发送链接

# source-hash: b341e372075df727
accounting-email-submitting = 正在发送……

# source-hash: 0764c1e3b72e767f
accounting-error-email = 无法向该地址发送链接。请检查后重试。

# source-hash: 1c8ebe77391881ad
accounting-error-network = 无法连接服务器。请检查网络后重试。

# source-hash: 5914739d6525adc3
accounting-check-email-title = 查收邮件

# source-hash: c8cc640cb1dd68be
accounting-check-email-hint = 我们已向该地址发送了一个链接。请在这个浏览器里打开它以继续。

# source-hash: 1dc211352fbb2c3c
accounting-verifying = 正在确认你的邮箱……

# source-hash: ab839f0d69fa799f
accounting-request-new-link = 申请新链接

# source-hash: 93ba388b4dcd7d61
accounting-authorizing = 正在设置你的 Sounding……

# source-hash: 40724288871827ba
accounting-loading-account = 正在查看你的账户……

# source-hash: ec6717ed94ee23d5
accounting-retry = 重试

# source-hash: fee7b03e7e91dd26
accounting-error-authorize = 无法连接服务器来完成你的 Sounding 的设置。请刷新本页重试。

# source-hash: 0e7c4703c02e9d88
accounting-redeem-heading = 你有注册码吗？

# source-hash: fa8827bdfb6e6cfc
accounting-redeem-label = 注册码

# source-hash: 0d54d5cd2f54c343
accounting-redeem-button = 兑换

# source-hash: be740fa67cd62cf7
accounting-redeem-submitting = 正在兑换……

# source-hash: 4da813e27ce754d4
accounting-feedback-submit = 发送

# source-hash: f93eb1d8a3a5db00
accounting-feedback-submitting = 正在发送……

# source-hash: 76f1f9e8469d3d10
accounting-error-feedback = 无法发送。请重试。

# source-hash: fddc63bc8f784d1b
accounting-error-feedback-throttled = 未发送——你之前的消息还在队列里。

# source-hash: c5a4c8f69118ea26
accounting-signed-in-as = 已登录为 { $email }

# source-hash: 31228ad081ff04f1
accounting-sign-out = 退出登录

# source-hash: a5fbc0edebeff3e9
accounting-signing-out = 正在退出……


## linkPage

# source-hash: 76ad27e59ebfbda8
link-page-title = 发送这条邀请链接

# source-hash: 257d654257078a71
link-page-copy-button = 复制邀请链接

# source-hash: a80d82b6d7e8f20d
link-page-copied = 链接已复制

# source-hash: 9f9210b57e1f9407
link-page-copy-failed = 无法复制链接——请选中它，自己复制。

# source-hash: 327ba3b53fc38dcb
link-page-share-button = 分享邀请链接


## consent

# source-hash: 32ce02654b907e5d
consent-loading = 正在加载你的邀请……

# source-hash: 39f02c05153b649c
consent-error-invalid = 这条邀请链接已失效。

# source-hash: 4e0597a2458c5a5c
consent-error-network = 无法连接服务器。请重试。

# source-hash: 71889f6f2055507e
consent-retry = 重试

# source-hash: 823eddb9b4bf1fca
consent-not-ready-hint = 邀请你的人还没有完成设置。请保留这条链接——等对方设置完成后它就能用了。

# source-hash: 6903bc9c40807a1a
consent-title = 你被邀请参加一个 Sounding

# source-hash: 834ae117289e91f6
consent-join = 加入这个 Sounding

# source-hash: abe94579b8d7b18b
consent-decline = 拒绝

# source-hash: a63ff685373e118d
consent-declining = 正在拒绝……


## links

# source-hash: 3d6999260952f510
links-what-we-store = 我们存储什么

# source-hash: 339f416749083ac2
links-how-this-works = 运作原理

# source-hash: b3d038420e885639
links-what-is-this = 这是什么？


## respondentApp

# source-hash: 731f569c9bcc1bf1
respondent-app-incomplete-hint = 请让邀请你的人重新发送链接。


## codeBox

# source-hash: 093774a907367a25
code-box-heading = 开始之前

# source-hash: b2afb5b5ce84c0fd
code-box-label = 校验词


## confirmStep

# source-hash: 9d58b96661a3cdc8
confirm-step-confirm = 确认


## banner


## lobby

# source-hash: 3ffb2ab9d91d5f79
lobby-expires-in = 这个 Sounding 将在 { $remaining } 后过期。


## status

# source-hash: bf2fe7242f99383a
status-connecting = 正在连接到你的 Sounding……

# source-hash: 447054211246f020
status-reconnecting = 连接已断开——正在重新连接到你的 Sounding……


## bound

# source-hash: 65f2111378fbcc43
bound-empty = 请输入一个整数。


## boundEntry

# source-hash: 96dd59d49672f5c4
bound-entry-title = 输入你的{ -role-label($role) }

# source-hash: 3df564b0854d6327
bound-entry-label = 你的{ -role-label($role) }（{ -role-hint($role) }）


## result


## outcomes

# source-hash: 2bfcb2593d71a011
outcomes-restart = 开始一个新的 Sounding

# source-hash: d2d85c28d5975508
outcomes-mismatch-retry = 重试


## trace

# source-hash: d6cc4741cae27217
trace-narration-sealed = 会话密钥已在本地派生——从此之后的每一帧都已密封

# source-hash: c15459533297589c
trace-phase-handshake = 握手——证明我们持有相同的词

# source-hash: b2845bb9d2d79b08
trace-phase-check = 电路校验——确认我们运行的是同一个电路

# source-hash: 428cd248f47dac8b
trace-phase-input = 输入与求值——数字进入

# source-hash: 5bd92689a3a0c989
trace-phase-output = 输出——双方打开那一个比特

# source-hash: 314c19c62b199215
trace-phase-engine = 引擎交换

# source-hash: 8e70bd55572ad8a7
trace-dir-send = 你 ▶▶ 对方

# source-hash: f17669eef33b2e3b
trace-dir-recv = 你 ◀◀ 对方

# source-hash: 72311e32f1637b11
trace-dir-both = 你 ◀▶ 对方

# source-hash: 2f757c6ea93bd35d
trace-handshake-frame = 握手帧

# source-hash: c35c3e65f2a5de13
trace-sealed-frame = 密封帧

# source-hash: 66e63ff8c07f80ac
trace-handshake-detail = seq { $seq } · { $bytes } · 只有一层——这一帧本身就是密钥交换，所以还没有可用来密封的密钥。密封从 seq { $first_sealed_seq } 开始。

# source-hash: 191500ba8d991da2
trace-layer0-tag = 第 0 层 · 信封

# source-hash: 423dd53b9b9f4281
trace-layer2-tag = 第 2 层 · 对方引擎读取的内容

# source-hash: ae1da2b90437e085
trace-layer2 = { $phase }（{ $plain_bytes } B，− { $tag_bytes } B 标签）

# source-hash: e28ecb6c608ee0db
trace-burst-row-label = { $phase } 帧

# source-hash: c782dc594c85a37e
trace-burst-label = { $count } 帧 · { $bytes }

# source-hash: 9bd8a7ea2af1944a
trace-burst-detail = { $count } 帧已合并 · 共 { $bytes }

# source-hash: 2332b5d2e3628d71
trace-tally-seen-title = 我们的服务器看到了什么

# source-hash: 573f0f19ec3ebc0b
trace-tally-seen-frames = { $frames } 帧密文，{ $bytes }

# source-hash: 1ef7dc7203713500
trace-tally-never-title = 它永远无法看到的内容

# source-hash: 121223d18361f40f
trace-tally-never-code = 校验词，或由它们生成的密钥

# source-hash: 0f815a69c030af50
trace-tally-never-result = 答案——在各自的浏览器内部计算


## privacy

# source-hash: 3f77256d34ae4afa
privacy-title = 我们存储什么

# source-hash: 961176d81cdcf7bc
privacy-never-title = 我们从未拥有的东西

# source-hash: cf028bae9c03f4cd
privacy-never-bound = 你的数字。它只会在加密计算的内部离开你的设备——从不以任何我们能读取的形式。

# source-hash: 7138777736a43ef9
privacy-never-code = 校验词。它们从不以任何形式到达我们这里——连哈希都没有。

# source-hash: f253bfce4aff986b
privacy-never-result = 答案。在各自的浏览器内部计算，从不发送给我们。我们的记录只说一个 Sounding 已完成——从不记录它的结果是什么。

# source-hash: 6010700c0ec978d4
privacy-passing-title = Sounding 运行期间

# source-hash: 700a3ccb4695e236
privacy-passing-no-analytics = 会话页面不含任何第三方分析或错误上报。

# source-hash: 8c739b96b4bd2cd1
privacy-store-title = 我们确实存储的东西，以及存多久

# source-hash: 3eb6de328b1cd0f3
privacy-sign-in-title = 如果你登录

# source-hash: bb66b7335e556ae4
privacy-deletion-title = 删除是如何执行的



## security

# source-hash: 37db194c2dff5450
security-title = 安全模型

# source-hash: 66b7df41f146e76c
security-threat-title = 谁能看到什么


## format

# source-hash: 0c1851cf0b803f27
format-countdown-days = { $days } 天 { $hours } 小时

# source-hash: 10b87dab79bb85fe
format-countdown-hours = { $hours } 小时 { $minutes } 分

# source-hash: 206719d3a06a8ff2
format-countdown-minutes = { $minutes } 分钟

# source-hash: 2bd1e95ad347b689
format-countdown-seconds = { $seconds } 秒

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
shell-join-title = 加入一个 Sounding

# source-hash: 089888d542c1e28b
shell-privacy-title = 我们存储什么

# source-hash: a890fd5b3e49f8c5
shell-security-title = 安全模型


## locale

# source-hash: d3d641bd2c5ac58a
locale-switch-label = 语言

# source-hash: 3806c3dec896c9f9
locale-unreviewed-mark = 未经审校

# source-hash: 95f98cb8e61920c6
locale-unreviewed-notice = 本翻译为自动翻译，尚未经过读中文的人核对。凡与英文有出入之处，以英文为准。


## theme

# source-hash: fc7c8d4db751fb56
theme-label = 外观

# source-hash: 8c0f696513021422
theme-auto = 自动

# source-hash: 23427bb933f75602
theme-light = 浅色

# source-hash: 34abd699f38d31d4
theme-dark = 深色
