### Portuguese (Brazil), drafted by the agent, UNREVIEWED: carried,
### compiled, tested, and OFFERED marked unreviewed until a reviewer who reads
### Portuguese has signed off (the `reviewed` row in src/lib.rs). Every
### message carries `# source-hash:` — the English message it was
### translated from — and tests/translations.rs fails the moment English
### moves under it.
###
### Drafting decisions, for the reviewer: Brazilian conventions ("você",
### "gerenciar"-style vocabulary, "." for digit grouping); "Sounding" is the
### product's name and stays untranslated (masculine: "um Sounding"); the two
### roles are "Teto" and "Piso" (preço-teto / preço-piso); "check words" is
### "palavras de verificação"; "Bound" is "limite"; "deal" is "acordo"; the
### relay is "nosso servidor" in prose and "relay" in the trace's direction
### labels; "garbled circuits" is "circuitos embaralhados". Quotation marks
### are “ ”; the stub price is left as written (currency formatting is out of
### scope). CLDR pt treats 0 and 1 as `one` — the two count selects use
### a [one] arm with the number spelled out, so "0 Sounding restante" reads
### as CLDR says it should.
###
### The appearance control: "Aparência" with "Automático",
### "Claro" and "Escuro" — the three sit side by side in one group, so a
### reviewer should check they read as a set.
###
### Signup code: the code that admits a person
### and carries credits is "código de cadastro" — kept apart from this catalog's word
### for the Respondent's invite link, which is a different thing.

# Display names for the two Bound roles (docs/product.md §2.1/§2.8).
-role-label = { $role ->
        [ceiling] Teto
       *[floor] Piso
    }

-role-hint = { $role ->
        [ceiling] o máximo que você pagaria
       *[floor] o mínimo que você aceitaria
    }

# The stub checkout's displayed price — display copy only.
-stub-price = $19

## createForm

# source-hash: 238e65191316c1ff
create-form-title = Sounding

# source-hash: 70f3b0c64efa4150
create-form-tagline = Descubra se um acordo é possível sem que nenhum dos lados revele seu número.

# source-hash: 30de5a1fd119509b
create-form-heading = Configure seu Sounding

# source-hash: 8e8091fca4932b99
create-form-suggest-words = Sugerir palavras

# source-hash: a109314e9a7c1950
create-form-submit = Criar um Sounding

# source-hash: 7680152a3e87486b
create-form-submitting = Criando…

# source-hash: 49905c7500e2d3de
create-form-error-create = Não foi possível criar um Sounding. Tente de novo.

# source-hash: 697f473fa02c4eff
create-form-error-network = Não foi possível alcançar o servidor. Verifique sua conexão e tente de novo.


## landing

# source-hash: 3807ca3e82c74d42
landing-how-it-works-heading = Como funciona um Sounding

# source-hash: 5041a851a8e0bbb9
landing-how-it-works-lede = Você está negociando um preço — um salário, uma diária, um carro usado. Você tem um limite que não quer dizer primeiro. A outra pessoa também.

# source-hash: 1b169bc4017b6b07
landing-step1-lead = Crie um Sounding e envie o link de convite.

# source-hash: 593facc20e6a6553
landing-step2-lead = Confirmem juntos as palavras de verificação.

# source-hash: f0ca5126c4d76540
landing-step3-lead = Cada um digita seu número, em particular.

# source-hash: 43219f9c5eb2e525
landing-step4-lead = Os dois recebem a mesma e única resposta: um acordo é possível?

# source-hash: b54c17f217fa7626
landing-how-it-works-footer = Como isso funciona por dentro, e o que guardamos:

# source-hash: a1c2666e79340577
landing-resume-banner-line = Você tem um Sounding cuja configuração não terminou.

# source-hash: 39afb882d6816898
landing-resume-banner-finish = Concluir configuração

# source-hash: 3093d931cb918bcb
landing-resume-banner-discard = Descartar

# source-hash: 5ff30f4d97bc01ec
landing-back = Voltar


## checkout

# source-hash: 7b4899764ee8b854
checkout-title = Concluir pagamento

# source-hash: ec4bbf545167f151
checkout-price = { -stub-price } por Sounding

# source-hash: 7a9cd5e5c8c5f820
checkout-stub-notice = Nenhum pagamento real será cobrado. Este é um checkout simulado para testar o fluxo — escolha o resultado que quer simular.

# source-hash: 34f98db448394976
checkout-succeed = Pagamento aprovado

# source-hash: eb9a61cb4240334c
checkout-fail = Pagamento recusado

# source-hash: c46583d2c2f27baf
checkout-submitting = Enviando…

# source-hash: d5b4b302c5ac917e
checkout-error-settle = Não foi possível registrar o resultado do pagamento. Tente de novo.


## paymentFailed

# source-hash: d0c015b2a1c84672
payment-failed-title = Pagamento recusado


## accounting

# source-hash: 2034d2efc4d2c4c1
accounting-email-label = Endereço de e-mail

# source-hash: f03278cb11c4a8bd
accounting-email-submit = Enviar link

# source-hash: b341e372075df727
accounting-email-submitting = Enviando…

# source-hash: 0764c1e3b72e767f
accounting-error-email = Não foi possível enviar um link para esse endereço. Confira e tente de novo.

# source-hash: 1c8ebe77391881ad
accounting-error-network = Não foi possível alcançar o servidor. Verifique sua conexão e tente de novo.

# source-hash: 5914739d6525adc3
accounting-check-email-title = Confira seu e-mail

# source-hash: c8cc640cb1dd68be
accounting-check-email-hint = Enviamos um link para esse endereço. Abra-o neste navegador para continuar.

# source-hash: 1dc211352fbb2c3c
accounting-verifying = Confirmando seu e-mail…

# source-hash: ab839f0d69fa799f
accounting-request-new-link = Pedir um novo link

# source-hash: 93ba388b4dcd7d61
accounting-authorizing = Preparando seu Sounding…

# source-hash: 40724288871827ba
accounting-loading-account = Verificando sua conta…

# source-hash: ec6717ed94ee23d5
accounting-retry = Tentar de novo

# source-hash: fee7b03e7e91dd26
accounting-error-authorize = Não foi possível alcançar o servidor para terminar de preparar seu Sounding. Recarregue esta página para tentar de novo.

# source-hash: 0e7c4703c02e9d88
accounting-redeem-heading = Tem um código de cadastro?

# source-hash: fa8827bdfb6e6cfc
accounting-redeem-label = Código de cadastro

# source-hash: 0d54d5cd2f54c343
accounting-redeem-button = Resgatar

# source-hash: be740fa67cd62cf7
accounting-redeem-submitting = Resgatando…

# source-hash: 4da813e27ce754d4
accounting-feedback-submit = Enviar

# source-hash: f93eb1d8a3a5db00
accounting-feedback-submitting = Enviando…

# source-hash: 76f1f9e8469d3d10
accounting-error-feedback = Não foi possível enviar. Tente de novo.

# source-hash: fddc63bc8f784d1b
accounting-error-feedback-throttled = Não enviado — sua mensagem anterior ainda está na fila.

# source-hash: c5a4c8f69118ea26
accounting-signed-in-as = Conectado como { $email }

# source-hash: 31228ad081ff04f1
accounting-sign-out = Sair

# source-hash: a5fbc0edebeff3e9
accounting-signing-out = Saindo…


## linkPage

# source-hash: 76ad27e59ebfbda8
link-page-title = Envie este link de convite

# source-hash: 257d654257078a71
link-page-copy-button = Copiar link de convite

# source-hash: a80d82b6d7e8f20d
link-page-copied = Link copiado

# source-hash: 9f9210b57e1f9407
link-page-copy-failed = Não foi possível copiar o link — selecione-o e copie você mesmo.

# source-hash: 327ba3b53fc38dcb
link-page-share-button = Compartilhar link de convite


## consent

# source-hash: 32ce02654b907e5d
consent-loading = Carregando seu convite…

# source-hash: 39f02c05153b649c
consent-error-invalid = Este link de convite já não é válido.

# source-hash: 4e0597a2458c5a5c
consent-error-network = Não foi possível alcançar o servidor. Tente de novo.

# source-hash: 71889f6f2055507e
consent-retry = Tentar de novo

# source-hash: 823eddb9b4bf1fca
consent-not-ready-hint = A pessoa que convidou você ainda não terminou de configurá-lo. Guarde o link — ele funcionará assim que ela terminar.

# source-hash: 6903bc9c40807a1a
consent-title = Você foi convidado para um Sounding

# source-hash: 834ae117289e91f6
consent-join = Entrar neste Sounding

# source-hash: abe94579b8d7b18b
consent-decline = Recusar

# source-hash: a63ff685373e118d
consent-declining = Recusando…


## links

# source-hash: 3d6999260952f510
links-what-we-store = O que guardamos

# source-hash: 339f416749083ac2
links-how-this-works = Como isso funciona

# source-hash: b3d038420e885639
links-what-is-this = O que é isto?


## respondentApp

# source-hash: 731f569c9bcc1bf1
respondent-app-incomplete-hint = Peça à pessoa que convidou você que reenvie o link.


## codeBox

# source-hash: 093774a907367a25
code-box-heading = Antes de começar

# source-hash: b2afb5b5ce84c0fd
code-box-label = Palavras de verificação


## confirmStep

# source-hash: 9d58b96661a3cdc8
confirm-step-confirm = Confirmar


## banner


## lobby

# source-hash: 3ffb2ab9d91d5f79
lobby-expires-in = Este Sounding expira em { $remaining }.


## status

# source-hash: bf2fe7242f99383a
status-connecting = Conectando ao seu Sounding…

# source-hash: 447054211246f020
status-reconnecting = A conexão caiu — reconectando ao seu Sounding…


## bound

# source-hash: 65f2111378fbcc43
bound-empty = Digite um número inteiro.


## boundEntry

# source-hash: 96dd59d49672f5c4
bound-entry-title = Digite seu { -role-label($role) }

# source-hash: 3df564b0854d6327
bound-entry-label = Seu { -role-label($role) } ({ -role-hint($role) })


## result


## outcomes

# source-hash: 2bfcb2593d71a011
outcomes-restart = Começar um novo Sounding

# source-hash: d2d85c28d5975508
outcomes-mismatch-retry = Tentar de novo


## trace

# source-hash: d6cc4741cae27217
trace-narration-sealed = chave de sessão derivada localmente — daqui em diante, todo quadro vai lacrado

# source-hash: c15459533297589c
trace-phase-handshake = handshake — provando que temos as mesmas palavras

# source-hash: b2845bb9d2d79b08
trace-phase-check = verificação do circuito — garantindo que usamos o mesmo circuito

# source-hash: 428cd248f47dac8b
trace-phase-input = entrada e avaliação — os números entram

# source-hash: 5bd92689a3a0c989
trace-phase-output = saída — os dois lados abrem o único bit

# source-hash: 314c19c62b199215
trace-phase-engine = troca do motor

# source-hash: 8e70bd55572ad8a7
trace-dir-send = você ▶▶ eles

# source-hash: f17669eef33b2e3b
trace-dir-recv = você ◀◀ eles

# source-hash: 72311e32f1637b11
trace-dir-both = você ◀▶ eles

# source-hash: 2f757c6ea93bd35d
trace-handshake-frame = quadro de handshake

# source-hash: c35c3e65f2a5de13
trace-sealed-frame = quadro lacrado

# source-hash: 66e63ff8c07f80ac
trace-handshake-detail = seq { $seq } · { $bytes } · uma camada só — este quadro É a troca de chaves, então ainda não há chave para lacrar. O lacre começa na seq { $first_sealed_seq }.

# source-hash: 191500ba8d991da2
trace-layer0-tag = camada 0 · envelope

# source-hash: 423dd53b9b9f4281
trace-layer2-tag = camada 2 · o que o motor deles lê

# source-hash: ae1da2b90437e085
trace-layer2 = { $phase } ({ $plain_bytes } B, − { $tag_bytes } B de tag)

# source-hash: e28ecb6c608ee0db
trace-burst-row-label = quadros de { $phase }

# source-hash: c782dc594c85a37e
trace-burst-label = { $count } quadros · { $bytes }

# source-hash: 9bd8a7ea2af1944a
trace-burst-detail = { $count } quadros agrupados · { $bytes } no total

# source-hash: 2332b5d2e3628d71
trace-tally-seen-title = O que nosso servidor viu

# source-hash: 573f0f19ec3ebc0b
trace-tally-seen-frames = { $frames } quadros de texto cifrado, { $bytes }

# source-hash: 1ef7dc7203713500
trace-tally-never-title = O que ele nunca pode ver

# source-hash: 121223d18361f40f
trace-tally-never-code = as palavras de verificação, ou a chave que elas geraram

# source-hash: 0f815a69c030af50
trace-tally-never-result = a resposta — calculada dentro de cada navegador


## privacy

# source-hash: 3f77256d34ae4afa
privacy-title = O que guardamos

# source-hash: 961176d81cdcf7bc
privacy-never-title = O que nunca temos

# source-hash: cf028bae9c03f4cd
privacy-never-bound = Seu número. Ele sai do seu dispositivo apenas dentro do cálculo criptografado — nunca em uma forma que possamos ler.

# source-hash: 7138777736a43ef9
privacy-never-code = As palavras de verificação. Elas nunca chegam até nós de forma alguma — nem mesmo em hash.

# source-hash: f253bfce4aff986b
privacy-never-result = A resposta. Calculada dentro de cada navegador, nunca enviada a nós. Nossos registros dizem que um Sounding foi concluído — nunca o que ele disse.

# source-hash: 6010700c0ec978d4
privacy-passing-title = Enquanto um Sounding roda

# source-hash: 700a3ccb4695e236
privacy-passing-no-analytics = As páginas de sessão não carregam analytics nem relatório de erros de terceiros.

# source-hash: 8c739b96b4bd2cd1
privacy-store-title = O que guardamos, sim, e por quanto tempo

# source-hash: 3eb6de328b1cd0f3
privacy-sign-in-title = Se você fizer login

# source-hash: bb66b7335e556ae4
privacy-deletion-title = Como funciona a exclusão



## security

# source-hash: 37db194c2dff5450
security-title = Modelo de segurança

# source-hash: 66b7df41f146e76c
security-threat-title = Quem poderia ver o quê


## format

# source-hash: 0c1851cf0b803f27
format-countdown-days = { $days }d { $hours }h

# source-hash: 10b87dab79bb85fe
format-countdown-hours = { $hours }h { $minutes }min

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
shell-join-title = Entrar em um Sounding

# source-hash: 089888d542c1e28b
shell-privacy-title = O que guardamos

# source-hash: a890fd5b3e49f8c5
shell-security-title = Modelo de segurança


## locale

# source-hash: d3d641bd2c5ac58a
locale-switch-label = Idioma

# source-hash: 3806c3dec896c9f9
locale-unreviewed-mark = sem revisão

# source-hash: 95f98cb8e61920c6
locale-unreviewed-notice = Esta tradução é automática e ainda não foi revisada por alguém que leia português. Onde ela diferir do inglês, o inglês é o que vale.


## theme

# source-hash: fc7c8d4db751fb56
theme-label = Aparência

# source-hash: 8c0f696513021422
theme-auto = Automático

# source-hash: 23427bb933f75602
theme-light = Claro

# source-hash: 34abd699f38d31d4
theme-dark = Escuro
