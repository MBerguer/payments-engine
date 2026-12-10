# Payments Engine

A toy payments engine. It reads a CSV of transactions, updates client
accounts, and writes the resulting account state to stdout.

## Build and run

Requires [Rust](https://rustup.rs) (stable).

```
cargo build --release
cargo run -- transactions.csv > accounts.csv
```

## How it works

The CSV is read one row at a time. The transaction type is parsed
straight into a `TxType` enum by serde, so a row with an unknown type
fails deserialization and is skipped before the engine ever sees it;
the `match` in `Engine::process` is exhaustive with no catch-all arm.
The engine retains one account per client and one record per accepted deposit so later disputes can refer to it, so
memory grows with the number of clients and deposits. Balances use
`rust_decimal` instead of floating point, since binary floats cannot represent
values like `0.1` exactly, and all balance arithmetic uses `checked_add` /
`checked_sub` so a hostile amount can never panic the engine.

The engine processes this CLI input synchronously. A server could handle
streams concurrently, but it would need an explicit rule for ordering
transactions that affect the same client; a mutex alone does not establish
that order.

## Transaction types

- `deposit` credits the account and creates it if it doesn't exist.
- `withdrawal` debits the account if sufficient funds are available.
- `dispute` moves the disputed transaction's amount from available to held.
- `resolve` releases held funds back to available.
- `chargeback` removes held funds and locks the account.

## Assumptions

These are not spelled out by the input format, so they were made the way a
bank would make them:

- Only deposits can be disputed. A dispute reverses money that came in;
  disputing a withdrawal would mean refunding a debit, which is not
  something a dispute system does.
- A locked account ignores all further transactions, including deposits,
  withdrawals, and new disputes.
- A valid deposit or withdrawal for a client with no account creates the
  account. A withdrawal still fails when there are no funds to draw on.
- Disputes, resolves, and chargebacks only affect a recorded deposit owned by
  that client; unknown or mismatched references are ignored.
- A duplicate deposit transaction ID is ignored, in case a partner
  resends a row; duplicate withdrawals cannot be detected without storing
  every transaction, which the spec's uniqueness guarantee makes
  unnecessary.
- Amounts must be positive; a non-positive amount makes the row invalid
  and it is ignored. Balance arithmetic, including `available + held`, is
  checked, so a deposit that would exceed the representable total is ignored.
- Malformed or unparseable rows are skipped rather than aborting the run.
- A `dispute`, `resolve`, or `chargeback` referring to an unknown
  transaction ID, a transaction owned by a different client, or a
  transaction not currently under dispute is ignored.
- A `dispute`, `resolve`, or `chargeback` for a client whose account is
  already locked is ignored.
- A dispute always holds the full amount of the original deposit, even if
  the client has already withdrawn those funds; `available` can therefore
  go negative, reflecting money the client owes back.

## Testing

```
cargo test
```

Unit tests in `src/engine.rs` cover every transaction type and edge case
(insufficient funds, double disputes, chargeback locking, etc.). `main` is
tested via a `run(path, writer)` function with the spec's example, and
`tests/e2e.rs` runs the binary against CSV fixtures in `tests/fixtures/`.

## AI disclosure

This solution was developed with AI assistance. The disclosure and session
summary are in [AI_DISCLOSURE.md](AI_DISCLOSURE.md) and
[sessions_transcript.md](sessions_transcript.md).
