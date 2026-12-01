# API keys: a credential for a program

An API key lets a program act as your account. It is accepted everywhere a
signed-in session is except deleting the account, which needs a session: it
can start Soundings and pay for them with your credits, read your balance,
and make or revoke keys. Treat it like a
password.

The accounting API is described in full by
[`contract/accounting-openapi.json`](../contract/accounting-openapi.json),
and its error codes by
[`contract/accounting-error-codes.json`](../contract/accounting-error-codes.json).
This page is the short version.

## What a key is

- A secret that starts with `sndk_`, followed by 32 random bytes. We keep
  only a hash of it: the secret is shown once, when the key is made, and
  nothing can show it again. A lost key is revoked and replaced.
- A public id, `key_…`, which names the key in lists and in your ledger.
  The id is not derived from the secret.
- A name you give it, so you can tell your keys apart.

A key does not expire. It stops working when it is revoked.

## Making one

On the site: sign in, press **Account** in the line under the heading, and
make a key in the API keys section. The secret is shown once on that screen.

Over the API, with a session or another key as the bearer:

```http
POST /account/api-keys
Authorization: Bearer <session token or key>
Content-Type: application/json

{"label": "my script"}
```

The `201` answer carries `key` (its id, name, and dates) and `secret`. It is
the only answer that ever carries a secret. Making a key is not idempotent:
a retried request makes a second key, which you will see in the list.

An account holds at most ten live keys it made itself. The eleventh is
refused with `too_many_keys` until one is revoked.

## Using one

Send it as a bearer token, exactly as the web app sends its session:

```http
Authorization: Bearer sndk_…
```

To run a Sounding as a program, create it on the relay
(`POST /api/soundings`, which answers `DRAFT` while payments are on), then
pay for it with the key:

```http
POST /account/soundings/{sounding_id}/authorize
Authorization: Bearer sndk_…
```

That spends one credit and makes the Sounding `READY`. If the answer is
`settle_unavailable`, retry the same call: a retry finds its own payment
and never charges twice. `insufficient_credits` means the account is empty.

The `house-demo` binary in this repository does exactly this with
`--account-key` (or `HOUSE_ACCOUNT_KEY`); see
[architecture.md](architecture.md).

## Listing and revoking

```http
GET /account/api-keys
DELETE /account/api-keys/{key_id}
```

The list shows every key the account has, revoked ones included, newest
first: its name, when it was made, the last day it was used, and when it
was revoked. It never shows a secret. Who made or revoked a key is shown as
`session`, `key` (with that key's id) or `operator`.

Revoking is immediate and idempotent: revoking a revoked key changes
nothing. Signing out with a key (`POST /account/logout`) revokes that key.
A key id that is not one of yours answers `no_such_key`, whether it exists
or not.

## The risk to know about

A key can make keys. If a key leaks, whoever holds it can make a new one
before you notice, so revoking only the leaked key may not end the leak.
If you suspect a leak, revoke every key on the account. The list shows
which keys were made by a key, and by which one.

What is kept about keys, and for how long, is in [privacy.md](privacy.md).
