---
type: BigQuery Table
title: Blocks Table
description: All blocks from the ledger, including block headers, transaction
  counts, sizes, and timestamps.
status: stable
sources:
- resource: https://example.com/ledger-etl
  title: Ledger ETL Export Tool
  id: ledger-etl
- id: bip-141
  resource: https://example.com/bips/bip-0141
  title: BIP-141 Segregated Witness (Consensus layer)
---

The `blocks` table contains structured records for every block in the ledger [^ledger-etl]. Each row represents one block, captured with detailed header attributes such as hash, size, transaction count, and the Merkle root.

The weight column is three times the base size plus the total size, as defined in BIP-141 [^bip-141].

[^ledger-etl]: https://example.com/ledger-etl
[^bip-141]: https://example.com/bips/bip-0141
