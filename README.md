# mediation_log

## Project Title
mediation_log

## Project Description
mediation_log is a Soroban smart contract that anchors out-of-court
mediation sessions on the Stellar blockchain. Two parties and a neutral
mediator co-sign a session, anchor a hash of the dispute description
on chain, and progressively append tamper-evident mediator notes. Once
the mediator closes the session, the outcome (agreement reached or
not) is frozen forever — producing a portable, court-recognisable
certificate of mediation that does not depend on any central
registry or paper trail. The contract is intentionally minimal: it
stores only cryptographic hashes and addresses, so the underlying
dispute text and notes can live in any off-chain store (IPFS, S3, a
mediator's own notebook) while the chain provides the integrity
guarantee.

## Project Vision
To become a public-good infrastructure layer for alternative dispute
resolution: any licensed mediator, in-house counsel team, or online
dispute-resolution (ODR) platform should be able to issue a
verification certificate backed by Stellar in seconds, paying only a
fraction of a cent per session. The long-term goal is to bridge
traditional mediation records with on-chain identity and reputation
so that a party's good-faith history of resolving disputes is
portable, privacy-preserving, and machine-checkable across
jurisdictions — from a landlord-tenant disagreement settled by a
neighbourhood mediator, to a cross-border commercial dispute closed
by an international arbitration chamber.

## Key Features
- **Co-signed session opening** — both the initiating party and the
  designated mediator must authorize `open_session`, so a session
  record can only be created by mutual consent.
- **Counterparty onboarding** — the second party must explicitly
  call `join_session` before the session becomes "active" and the
  mediator is allowed to add notes.
- **Append-only mediator notes** — only the assigned mediator can
  call `add_note`; each call increments a `note_count` and stores
  the latest `note_hash` on chain, producing a tamper-evident
  audit trail of all subsequent state.
- **Immutable closure** — once `close_session` runs with a final
  `outcome_hash` and a success flag, the record becomes permanent
  and any further mutation panics.
- **Single-read status verification** — `verify_completion` returns
  a small integer status code (`0`–`4`) so any off-chain dashboard,
  court portal, or insurance-claim system can render a certificate
  of completion with one ledger read.
- **Identity & counter lookups** — `get_mediator` and
  `session_count` make it trivial to attribute closed sessions to a
  specific mediator and to build reputation dashboards.
- **Event emission on every state change** — `session_opened`,
  `session_joined`, `note_added`, and `session_closed` events are
  published for off-chain indexers and UIs to subscribe to.

## Contract

- **Network:** Stellar Testnet (Public)
- **Scope:** legal dApp — see `contracts/mediation_log/src/lib.rs` for the full mediation_log business logic.
- **Functions exposed:** see `Key Features` above and the `pub fn` list in `lib.rs`.
- **Contract ID:** `<CDXAIUD5ST5LAXZ4MR37K4XACXBLTBDEE4GGQPDJMDENOFF4AV6U6LMT>`
- **Explorer template:** `https://stellar.expert/explorer/testnet/tx/d82bed456ffb6916559f4ad2b69cb38e8e6518adc3ab80225fdb559eb68a4855`



## Future Scope
- **Multi-party sessions** — extend the storage record to a `Vec<Address>`
  of parties and add a quorum rule for closure, supporting
  multi-defendant commercial disputes and class-style mediations.
- **On-chain reputation badges** — derive an aggregate
  "agreements-reached / sessions-closed" score per mediator
  directly from the indexed event stream, and let mediators
  publish a signed credential of that score.
- **Mediator-fee escrow** — add an optional native-asset escrow
  that releases the mediator's fee only when the session closes
  with `succeeded = true`, refunding the parties otherwise.
- **Cross-chain anchoring** — periodically publish the latest
  session root hash to a higher-cost chain (e.g. Bitcoin OP_RETURN)
  for the highest level of evidentiary weight in adversarial
  jurisdictions.
- **Browser front-end** — a Freighter-based dApp that lets
  mediators file sessions and parties sign/join without writing
  Rust, plus a public verification page that takes a `session_id`
  and renders the certificate of completion.
- **Privacy-preserving variants** — explore zero-knowledge
  attestations so that a party can prove "I successfully completed
  at least one mediation in jurisdiction X" without revealing the
  counterparty, mediator, or dispute details.

## Profile

- **Name:** <!-- Fill github name -->
- **Project:** `mediation_log` (legal)
- **Built with:** Soroban SDK 25, Rust, Stellar Testnet
