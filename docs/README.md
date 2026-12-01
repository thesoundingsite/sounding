# Documents: a reading order

The Sounding lets two parties learn whether a deal is possible — one bit —
without either revealing their number, and without the service seeing it.
These documents explain what it is, how it works, and what it keeps. Each
stands on its own and uses the terms defined in the overview.

## Start here

- [overview.md](overview.md) — What The Sounding is, the hard constraints
  it is built under, and the glossary. Everyone.
- [product.md](product.md) — Who it is for, the flow from invite to
  result, the Sounding lifecycle and its edge cases. Everyone; especially
  anyone judging whether the product does what the overview promises.

## If you are checking the claim

- [protocol.md](protocol.md) — The cryptography: what we build on and
  why, the threat model, the message flow, the check words and PAKE, and
  the honest limits (§7 on output fairness). The skeptic's core document.
- [privacy.md](privacy.md) — Every class of data, where it may exist and
  how long it lives; the site's `/about/privacy` page is drawn from it. Read it
  to hold us to it.
- [design-decisions.md](design-decisions.md) — The paid server's design
  decisions and their risks, with the mitigations. For a skeptic who wants
  the reasons behind the shape.

## If you are building on the API

- [api-keys.md](api-keys.md) — API keys: making one, using it to pay for a
  Sounding from a program, listing and revoking, and the one risk to know.

## If you are contributing

- [../README.md](../README.md) — How to build and test.
- [../CONTRIBUTING.md](../CONTRIBUTING.md) — How to contribute.
- [architecture.md](architecture.md) — The components, the repository
  layout, and the build. Read before changing code.
- [measurements/and-count.md](measurements/and-count.md) — What the
  comparison circuits cost, measured. For anyone touching a circuit.

## If you are curious about the free tier

- [free-tier.md](free-tier.md) — The free tier as built: a static page on
  which two browsers run a Sounding directly, with signaling over DERP.
- [explored.md](explored.md) — Avenues we tried and dropped, and why.
  Read before proposing one of them again.
- [signaling.md](signaling.md) — The WebRTC signaling contract the paid
  service used before it went relay-only, kept as the record. It is not
  the free tier's signaling; that is in free-tier.md.
