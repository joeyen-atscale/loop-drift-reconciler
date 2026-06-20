# loop-drift-reconciler

Fuses the three `loop-truthing` leaf signals into one honest per-slug status, reports where the build manifest has drifted from reality, and writes a corrected manifest that touches only the fields it is allowed to correct.

## Why it exists

A crate's recorded status and its real status drift apart. The manifest can say `in_progress` for something that shipped weeks ago; it can say `shipped` for something whose output directory is gone or whose repo was never pushed. No single check catches all of these — classification, structural verification, and publication are three different questions — so the only defensible status is the conjunction of all three:

> `shipped` ⇔ classified-shipped ∧ Verifiable ∧ Published

That reconciliation used to be done by hand on every `/build` pass. This is that hand-reconciliation written once, so it runs the same way every time instead of being re-derived from memory.

## Install

```sh
cargo install --path .
```

Installs the `loop-reconcile` binary. The crate also exposes a library (`loop_drift_reconciler`) if you want the fusion logic without the CLI.

## Quickstart

`loop-reconcile` reads the build manifest plus the JSON each leaf tool emits, prints a drift report to stdout, and writes the corrected manifest. The input manifest is never modified unless you ask for `--write`.

```sh
loop-reconcile \
  --manifest manifest.json \
  --truth    truth.json    \
  --receipts receipts.json \
  --publish  publish.json
```

```
drift report: 3/15 slugs drifted
  mcppoc-prefer-existing-calc-detector: manifest=in_progress → truth=stale-shipped [verifiable, published]
  qtel-fingerprinter: manifest=in_progress → truth=stale-shipped [verifiable, published]
  r-rule-lint: manifest=in_progress → truth=stale-shipped [verifiable, published]
wrote "manifest.corrected.json"
```

The exit code is `1` whenever any slug drifted and `0` when the manifest is already true — in every mode, so it works directly as a CI gate. A slug with no leaf data is left alone: no signal means no claim.

### Modes

```sh
# Default: write manifest.corrected.json, leave the input untouched.
loop-reconcile --manifest manifest.json --truth … --receipts … --publish …

# Check only: exit 1 if anything drifted, write nothing, touch no disk.
loop-reconcile --manifest manifest.json --truth … --receipts … --publish … --check

# Write in place: back up to manifest.json.bak first, then overwrite.
loop-reconcile --manifest manifest.json --truth … --receipts … --publish … --write

# Custom output path instead of manifest.corrected.json.
loop-reconcile --manifest manifest.json --truth … --output corrected.json
```

Each leaf flag is optional. A missing or unparseable file is treated as empty rather than fatal — the slug simply carries fewer signals.

## TrueStatus: how the signals fuse

The rules are evaluated top to bottom; the first match wins.

| manifest-truth           | receipt        | publish            | TrueStatus          |
|--------------------------|----------------|--------------------|---------------------|
| `ClassifiedShipped`      | `Verifiable`   | `Published`        | `shipped`           |
| `DriftedStaleInprogress` | `Verifiable`   | `Published`        | `stale-shipped`     |
| any                      | `Verifiable`   | `BuiltUnpublished` | `built-unpublished` |
| `ClassifiedShipped`      | `Unverifiable` | any                | `regressed`         |
| `DriftedMissingOutput`   | any            | any                | `regressed`         |
| any                      | any            | any                | `clean`             |

`stale-shipped` is the manifest under-reporting: the work is done and verified, but the recorded status never caught up. `built-unpublished` is the inverse half-truth: the crate verifies but was never pushed. `regressed` is the manifest claiming more than the signals support.

## What gets patched

The corrected manifest is a copy of the original with `status` and `verified_completed` rewritten for each drifted slug. Every other field — `ticks_invested`, `blockers`, `revision`, hand-written notes — passes through verbatim. `shipped` and `stale-shipped` both resolve to `status: "shipped"` with `verified_completed: true`; `built-unpublished`, `regressed`, and `clean` set their own status with `verified_completed: false`.

Reconciliation is idempotent. Drift is judged against the status the patch *would* write, so a manifest already corrected on a previous pass is not re-flagged.

## Leaf-signal JSON formats

Each leaf file is a JSON object keyed by slug.

```jsonc
// --truth   (loop-manifest-truth)
{ "r-rule-lint": { "status": "DriftedStaleInprogress" } }

// --receipts (loop-crate-receipt-verifier)
{ "r-rule-lint": { "verdict": { "kind": "Verifiable" } } }

// --publish  (loop-repo-publish-prober)
{ "r-rule-lint": { "verdict": "Published" } }
```

`status` accepts both snake_case and PascalCase. The publish verdict also recognizes `RepoMissing` and `Unknown`; either resolves to `clean` unless another signal forces a stronger status.

## Where it fits

This is the head of the `loop-truthing` chain. The three leaves answer one question each — `loop-manifest-truth` classifies the recorded status against the output directory, `loop-crate-receipt-verifier` checks structural soundness, `loop-repo-publish-prober` checks GitHub publication — and `loop-drift-reconciler` fuses their JSON into the single status the manifest should actually hold.

## Non-goals

- Does not edit or archive PRD `.md` files.
- Does not push unpublished crates. It flags `built-unpublished`; `/build` does the push.
- Does not reconcile the dream manifest — only the build manifest. (Deferred.)

## Safety

- `publish = false` in `Cargo.toml`: never reaches crates.io by accident.
- `unsafe_code = "deny"`: no unsafe blocks.
- `--write` copies to `manifest.json.bak` before overwriting.
- `--check` is read-only: it returns an exit code and writes nothing.

## License

MIT OR Apache-2.0
