# loop-drift-reconciler

Fuses the three `loop-truthing` leaf signals — `loop-manifest-truth`,
`loop-crate-receipt-verifier`, and `loop-repo-publish-prober` — into a
per-slug `TrueStatus`, emits a human-readable drift report, and writes a
`manifest.corrected.json` patch that touches **only** the `status` and
`verified_completed` fields of drifted entries.

This is the automation of the hand-reconciliation previously performed on every
`/build` pass (four consecutive `/dream` gossip entries on 2026-05-31 spent
their entire budget re-running this logic by hand). Write it once, run it always.

## Why three signals are required

A crate can be `shipped` by the manifest-truth classifier, `Verifiable` by the
receipt verifier, yet `BuiltUnpublished` by the publish prober — three signals,
one honest status only their fusion produces:

> `shipped` ⇔ classified-shipped ∧ Verifiable ∧ Published

## TrueStatus logic

| manifest-truth          | receipt       | publish          | TrueStatus         |
|-------------------------|---------------|------------------|--------------------|
| `ClassifiedShipped`     | `Verifiable`  | `Published`      | `shipped`          |
| `DriftedStaleInprogress`| `Verifiable`  | `Published`      | `stale-shipped`    |
| any                     | `Verifiable`  | `BuiltUnpublished`| `built-unpublished`|
| `ClassifiedShipped`     | `Unverifiable`| any              | `regressed`        |
| `DriftedMissingOutput`  | any           | any              | `regressed`        |
| any                     | any           | any              | `clean`            |

## Usage

```sh
# Default: write manifest.corrected.json (input manifest untouched)
loop-reconcile \
  --manifest manifest.json \
  --truth    truth.json     \
  --receipts receipts.json  \
  --publish  publish.json

# Check-only mode — exit 1 if any drift found, writes nothing
loop-reconcile --manifest manifest.json --check

# Write corrected manifest in-place (creates manifest.json.bak first)
loop-reconcile --manifest manifest.json --write

# Custom output path
loop-reconcile --manifest manifest.json --output corrected.json
```

## Outputs

**Drift report** (stdout, one line per drifted slug):

```
drift report: 3/15 slugs drifted
  r-rule-lint: manifest=in_progress → truth=stale-shipped [verifiable, published]
  mcppoc-prefer-existing-calc-detector: manifest=in_progress → truth=stale-shipped [verifiable, published]
  qtel-fingerprinter: manifest=in_progress → truth=stale-shipped [verifiable, published]
```

**Manifest patch** (`manifest.corrected.json` by default): a copy of the
original manifest with `status` and `verified_completed` corrected for each
drifted slug — all other fields (`ticks_invested`, `blockers`, `revision`,
hand-written notes) are preserved verbatim.

## Leaf-signal JSON formats

### `--truth` (loop-manifest-truth output)

```json
{
  "r-rule-lint": { "status": "DriftedStaleInprogress" },
  "my-crate":    { "status": "ClassifiedShipped" }
}
```

### `--receipts` (loop-crate-receipt-verifier output)

```json
{
  "r-rule-lint": { "verdict": { "kind": "Verifiable" } },
  "my-crate":    { "verdict": { "kind": "Unverifiable" } }
}
```

### `--publish` (loop-repo-publish-prober output)

```json
{
  "r-rule-lint": { "verdict": "Published" },
  "my-crate":    { "verdict": "BuiltUnpublished" }
}
```

## Non-goals

- Does **not** edit PRD `.md` files or archive them.
- Does **not** push unpublished crates (flags `built-unpublished`; `/build` does the push).
- Does **not** reconcile the dream manifest (deferred).

## Safety guarantees

- `publish = false` in `Cargo.toml` — never accidentally published to crates.io.
- `unsafe_code = "deny"` — zero unsafe blocks.
- Patch writes are atomic: `.bak` is created before any in-place overwrite.
- `--check` is purely read-only: exits with a status code, never touches disk.

## License

MIT OR Apache-2.0
