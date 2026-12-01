### Spanish, drafted by the agent, UNREVIEWED: carried, compiled, tested,
### and OFFERED marked unreviewed until a reviewer who reads Spanish has
### signed off (the `reviewed` row in src/lib.rs).
### Every message carries `# source-hash:` — the English message it was
### translated from — and tests/translations.rs fails the moment English
### moves under it.
###
### Drafting decisions, for the reviewer:
### "Sounding" is the product's name and stays untranslated (masculine:
### "un Sounding"); the voice is "tú", as the English is informal; the two
### roles are "Techo" and "Piso" (precio techo / precio piso); "check
### words" is "palabras de verificación"; "Bound" is "límite"; "deal" is
### "trato"; the relay is "nuestro servidor" in prose and "relay" in the
### trace's direction labels; "garbled circuits" is "circuitos confusos".
### Quotation marks are « »; the stub price is left as written (currency
### formatting is out of scope).
###
### The appearance control: "Apariencia" with "Automático",
### "Claro" and "Oscuro" — the three sit side by side in one group, so a
### reviewer should check they read as a set and not as three sentences.
###
### Signup code: the code that admits a person
### and carries credits is "código de registro" — kept apart from this catalog's word
### for the Respondent's invite link, which is a different thing.

# Display names for the two Bound roles (docs/product.md §2.1/§2.8).
-role-label = { $role ->
        [ceiling] Techo
       *[floor] Piso
    }

-role-hint = { $role ->
        [ceiling] lo máximo que pagarías
       *[floor] lo mínimo que aceptarías
    }

# The stub checkout's displayed price — display copy only.
-stub-price = $19

## createForm

# source-hash: 238e65191316c1ff
create-form-title = Sounding

# source-hash: 70f3b0c64efa4150
create-form-tagline = Descubre si un trato es posible sin que ninguna de las partes revele su cifra.

# source-hash: 30de5a1fd119509b
create-form-heading = Configura tu Sounding

# source-hash: 8e8091fca4932b99
create-form-suggest-words = Sugerir palabras

# source-hash: a109314e9a7c1950
create-form-submit = Crear un Sounding

# source-hash: 7680152a3e87486b
create-form-submitting = Creando…

# source-hash: 49905c7500e2d3de
create-form-error-create = No se pudo crear el Sounding. Inténtalo de nuevo.

# source-hash: 697f473fa02c4eff
create-form-error-network = No se pudo conectar con el servidor. Revisa tu conexión e inténtalo de nuevo.


## landing

# source-hash: 3807ca3e82c74d42
landing-how-it-works-heading = Cómo funciona un Sounding

# source-hash: 5041a851a8e0bbb9
landing-how-it-works-lede = Estás negociando un precio: un sueldo, una tarifa por día, un coche usado. Tienes un límite que no quieres decir primero. La otra parte también.

# source-hash: 1b169bc4017b6b07
landing-step1-lead = Crea un Sounding y envía el enlace de invitación.

# source-hash: 593facc20e6a6553
landing-step2-lead = Confirmad juntos las palabras de verificación.

# source-hash: f0ca5126c4d76540
landing-step3-lead = Cada uno introduce su cifra, en privado.

# source-hash: 43219f9c5eb2e525
landing-step4-lead = Ambos recibís la misma y única respuesta: ¿es posible un trato?

# source-hash: b54c17f217fa7626
landing-how-it-works-footer = Cómo funciona por dentro, y qué guardamos:

# source-hash: a1c2666e79340577
landing-resume-banner-line = Tienes un Sounding que no has terminado de configurar.

# source-hash: 39afb882d6816898
landing-resume-banner-finish = Terminar de configurar

# source-hash: 3093d931cb918bcb
landing-resume-banner-discard = Descartar

# source-hash: 5ff30f4d97bc01ec
landing-back = Volver


## checkout

# source-hash: 7b4899764ee8b854
checkout-title = Completar el pago

# source-hash: ec4bbf545167f151
checkout-price = { -stub-price } por Sounding

# source-hash: 7a9cd5e5c8c5f820
checkout-stub-notice = No se realizará ningún pago real. Este es un pago de prueba para probar el flujo: elige el resultado que quieres simular.

# source-hash: 34f98db448394976
checkout-succeed = Pago realizado

# source-hash: eb9a61cb4240334c
checkout-fail = Pago fallido

# source-hash: c46583d2c2f27baf
checkout-submitting = Enviando…

# source-hash: d5b4b302c5ac917e
checkout-error-settle = No se pudo registrar el resultado del pago. Inténtalo de nuevo.


## paymentFailed

# source-hash: d0c015b2a1c84672
payment-failed-title = Pago fallido


## accounting

# source-hash: 2034d2efc4d2c4c1
accounting-email-label = Correo electrónico

# source-hash: f03278cb11c4a8bd
accounting-email-submit = Enviar enlace

# source-hash: b341e372075df727
accounting-email-submitting = Enviando…

# source-hash: 0764c1e3b72e767f
accounting-error-email = No se pudo enviar un enlace a esa dirección. Revísala e inténtalo de nuevo.

# source-hash: 1c8ebe77391881ad
accounting-error-network = No se pudo conectar con el servidor. Revisa tu conexión e inténtalo de nuevo.

# source-hash: 5914739d6525adc3
accounting-check-email-title = Revisa tu correo

# source-hash: c8cc640cb1dd68be
accounting-check-email-hint = Enviamos un enlace a esa dirección. Ábrelo en este navegador para continuar.

# source-hash: 1dc211352fbb2c3c
accounting-verifying = Confirmando tu correo…

# source-hash: ab839f0d69fa799f
accounting-request-new-link = Pedir un enlace nuevo

# source-hash: 93ba388b4dcd7d61
accounting-authorizing = Preparando tu Sounding…

# source-hash: 40724288871827ba
accounting-loading-account = Comprobando tu cuenta…

# source-hash: ec6717ed94ee23d5
accounting-retry = Intentar de nuevo

# source-hash: fee7b03e7e91dd26
accounting-error-authorize = No se pudo conectar con el servidor para terminar de preparar tu Sounding. Recarga esta página para intentarlo de nuevo.

# source-hash: 0e7c4703c02e9d88
accounting-redeem-heading = ¿Tienes un código de registro?

# source-hash: fa8827bdfb6e6cfc
accounting-redeem-label = Código de registro

# source-hash: 0d54d5cd2f54c343
accounting-redeem-button = Canjear

# source-hash: be740fa67cd62cf7
accounting-redeem-submitting = Canjeando…

# source-hash: 4da813e27ce754d4
accounting-feedback-submit = Enviar

# source-hash: f93eb1d8a3a5db00
accounting-feedback-submitting = Enviando…

# source-hash: 76f1f9e8469d3d10
accounting-error-feedback = No se pudo enviar. Inténtalo de nuevo.

# source-hash: fddc63bc8f784d1b
accounting-error-feedback-throttled = No se envió: tu mensaje anterior sigue en la cola.

# source-hash: c5a4c8f69118ea26
accounting-signed-in-as = Sesión iniciada como { $email }

# source-hash: 31228ad081ff04f1
accounting-sign-out = Cerrar sesión

# source-hash: a5fbc0edebeff3e9
accounting-signing-out = Cerrando sesión…


## linkPage

# source-hash: 76ad27e59ebfbda8
link-page-title = Envía este enlace de invitación

# source-hash: 257d654257078a71
link-page-copy-button = Copiar enlace de invitación

# source-hash: a80d82b6d7e8f20d
link-page-copied = Enlace copiado

# source-hash: 9f9210b57e1f9407
link-page-copy-failed = No se pudo copiar el enlace: selecciónalo y cópialo tú mismo.

# source-hash: 327ba3b53fc38dcb
link-page-share-button = Compartir enlace de invitación


## consent

# source-hash: 32ce02654b907e5d
consent-loading = Cargando tu invitación…

# source-hash: 39f02c05153b649c
consent-error-invalid = Este enlace de invitación ya no es válido.

# source-hash: 4e0597a2458c5a5c
consent-error-network = No se pudo conectar con el servidor. Inténtalo de nuevo.

# source-hash: 71889f6f2055507e
consent-retry = Intentar de nuevo

# source-hash: 823eddb9b4bf1fca
consent-not-ready-hint = La persona que te invitó no ha terminado de configurarlo. Guarda el enlace: funcionará cuando lo haya hecho.

# source-hash: 6903bc9c40807a1a
consent-title = Te han invitado a un Sounding

# source-hash: 834ae117289e91f6
consent-join = Unirme a este Sounding

# source-hash: abe94579b8d7b18b
consent-decline = Rechazar

# source-hash: a63ff685373e118d
consent-declining = Rechazando…


## links

# source-hash: 3d6999260952f510
links-what-we-store = Qué guardamos

# source-hash: 339f416749083ac2
links-how-this-works = Cómo funciona

# source-hash: b3d038420e885639
links-what-is-this = ¿Qué es esto?


## respondentApp

# source-hash: 731f569c9bcc1bf1
respondent-app-incomplete-hint = Pide a la persona que te invitó que vuelva a enviarte el enlace.


## codeBox

# source-hash: 093774a907367a25
code-box-heading = Antes de empezar

# source-hash: b2afb5b5ce84c0fd
code-box-label = Palabras de verificación


## confirmStep

# source-hash: 9d58b96661a3cdc8
confirm-step-confirm = Confirmar


## banner


## lobby

# source-hash: 3ffb2ab9d91d5f79
lobby-expires-in = Este Sounding caduca en { $remaining }.


## status

# source-hash: bf2fe7242f99383a
status-connecting = Conectando con tu Sounding…

# source-hash: 447054211246f020
status-reconnecting = Se perdió la conexión: reconectando con tu Sounding…


## bound

# source-hash: 65f2111378fbcc43
bound-empty = Introduce un número entero.


## boundEntry

# source-hash: 96dd59d49672f5c4
bound-entry-title = Introduce tu { -role-label($role) }

# source-hash: 3df564b0854d6327
bound-entry-label = Tu { -role-label($role) } ({ -role-hint($role) })


## result


## outcomes

# source-hash: 2bfcb2593d71a011
outcomes-restart = Empezar un Sounding nuevo

# source-hash: d2d85c28d5975508
outcomes-mismatch-retry = Intentar de nuevo


## trace

# source-hash: d6cc4741cae27217
trace-narration-sealed = clave de sesión derivada localmente: cada trama a partir de aquí va sellada

# source-hash: c15459533297589c
trace-phase-handshake = saludo inicial: demostrando que tenemos las mismas palabras

# source-hash: b2845bb9d2d79b08
trace-phase-check = comprobación del circuito: asegurándonos de que usamos el mismo circuito

# source-hash: 428cd248f47dac8b
trace-phase-input = entrada y evaluación: entran las cifras

# source-hash: 5bd92689a3a0c989
trace-phase-output = salida: ambas partes abren el único bit

# source-hash: 314c19c62b199215
trace-phase-engine = intercambio del motor

# source-hash: 8e70bd55572ad8a7
trace-dir-send = tú ▶▶ ellos

# source-hash: f17669eef33b2e3b
trace-dir-recv = tú ◀◀ ellos

# source-hash: 72311e32f1637b11
trace-dir-both = tú ◀▶ ellos

# source-hash: 2f757c6ea93bd35d
trace-handshake-frame = trama del saludo inicial

# source-hash: c35c3e65f2a5de13
trace-sealed-frame = trama sellada

# source-hash: 66e63ff8c07f80ac
trace-handshake-detail = seq { $seq } · { $bytes } · una sola capa: esta trama ES el intercambio de claves, así que aún no hay clave bajo la que sellar. El sellado empieza en seq { $first_sealed_seq }.

# source-hash: 191500ba8d991da2
trace-layer0-tag = capa 0 · sobre

# source-hash: 423dd53b9b9f4281
trace-layer2-tag = capa 2 · lo que lee el motor de la otra parte

# source-hash: ae1da2b90437e085
trace-layer2 = { $phase } ({ $plain_bytes } B, − { $tag_bytes } B de etiqueta)

# source-hash: e28ecb6c608ee0db
trace-burst-row-label = tramas de { $phase }

# source-hash: c782dc594c85a37e
trace-burst-label = { $count } tramas · { $bytes }

# source-hash: 9bd8a7ea2af1944a
trace-burst-detail = { $count } tramas agrupadas · { $bytes } en total

# source-hash: 2332b5d2e3628d71
trace-tally-seen-title = Qué vio nuestro servidor

# source-hash: 573f0f19ec3ebc0b
trace-tally-seen-frames = { $frames } tramas de texto cifrado, { $bytes }

# source-hash: 1ef7dc7203713500
trace-tally-never-title = Qué no puede ver nunca

# source-hash: 121223d18361f40f
trace-tally-never-code = las palabras de verificación, o la clave que produjeron

# source-hash: 0f815a69c030af50
trace-tally-never-result = la respuesta: calculada dentro de cada navegador


## privacy

# source-hash: 3f77256d34ae4afa
privacy-title = Qué guardamos

# source-hash: 961176d81cdcf7bc
privacy-never-title = Qué no tenemos nunca

# source-hash: cf028bae9c03f4cd
privacy-never-bound = Tu cifra. Sale de tu dispositivo solo dentro del cálculo cifrado, nunca en una forma que podamos leer.

# source-hash: 7138777736a43ef9
privacy-never-code = Las palabras de verificación. Nunca nos llegan en ninguna forma, ni siquiera como hash.

# source-hash: f253bfce4aff986b
privacy-never-result = La respuesta. Se calcula dentro de cada navegador y nunca se nos envía. Nuestros registros dicen que un Sounding se completó, nunca lo que dijo.

# source-hash: 6010700c0ec978d4
privacy-passing-title = Mientras un Sounding se ejecuta

# source-hash: 700a3ccb4695e236
privacy-passing-no-analytics = Las páginas de sesión no llevan analítica de terceros ni informes de errores.

# source-hash: 8c739b96b4bd2cd1
privacy-store-title = Qué guardamos sí, y durante cuánto tiempo

# source-hash: 3eb6de328b1cd0f3
privacy-sign-in-title = Si inicias sesión

# source-hash: bb66b7335e556ae4
privacy-deletion-title = Cómo funciona la eliminación



## security

# source-hash: 37db194c2dff5450
security-title = Modelo de seguridad

# source-hash: 66b7df41f146e76c
security-threat-title = Quién podría ver qué


## format

# source-hash: 0c1851cf0b803f27
format-countdown-days = { $days }d { $hours }h

# source-hash: 10b87dab79bb85fe
format-countdown-hours = { $hours }h { $minutes }m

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
shell-join-title = Unirse a un Sounding

# source-hash: 089888d542c1e28b
shell-privacy-title = Qué guardamos

# source-hash: a890fd5b3e49f8c5
shell-security-title = Modelo de seguridad


## locale

# source-hash: d3d641bd2c5ac58a
locale-switch-label = Idioma

# source-hash: 3806c3dec896c9f9
locale-unreviewed-mark = sin revisar

# source-hash: 95f98cb8e61920c6
locale-unreviewed-notice = Esta traducción es automática y todavía no la ha revisado nadie que lea español. Donde difiera del inglés, lo que vale es el inglés.


## theme

# source-hash: fc7c8d4db751fb56
theme-label = Apariencia

# source-hash: 8c0f696513021422
theme-auto = Automático

# source-hash: 23427bb933f75602
theme-light = Claro

# source-hash: 34abd699f38d31d4
theme-dark = Oscuro
