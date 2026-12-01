# Reporting a security problem

Write to **security@thesounding.site**. Please do not open a public issue
or pull request for a vulnerability; that would disclose it before anyone
can fix it.

What is in scope:

- Everything in this repository: the browser code (`web-rs/`, `web/`), the
  engine and the channel around it (`crates/`, `circuits/`), the
  two-party-computation engine as this tree builds it (polytune, at the
  upstream commit `crates/core/Cargo.toml` pins), the published contract
  (`contract/`) and the generated clients (`clients/`).
- The hosted service at thesounding.site and the free page, as far as you
  can observe them from outside. Their servers are not in this repository.

Most useful in a report: what an attacker can do and in which role (the
other party, the relay, someone holding the link, someone on the
network), the steps or the code path, and the commit you read. If it is a
claim on a page or in `docs/` that the code does not keep, quoting the
claim helps.

What the product claims, and what it rests on, is in `docs/`: start with
`docs/protocol.md` (the threat model, §3) and `docs/privacy.md`.
