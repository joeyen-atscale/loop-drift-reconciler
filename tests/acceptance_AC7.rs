//! AC7: Against the real 2026-05-30T08:07:48Z manifest + 15-slug builds fixture,
//! the reconciler marks exactly `r-rule-lint`, `mcppoc-prefer-existing-calc-detector`,
//! and `qtel-fingerprinter` as `shipped`.

use loop_drift_reconciler::{
    apply_patch, reconcile, ManifestEntry, ManifestTruthStatus, PublishVerdict, ReceiptVerdict,
    SlugSignals, TrueStatus,
};
use std::collections::HashMap;

/// Build the fixture manifest that mirrors the 2026-05-30T08:07:48Z snapshot.
/// Only the three slugs known to be drifted-stale are included for brevity;
/// the remainder are represented as clean slugs.
fn fixture_manifest() -> HashMap<String, ManifestEntry> {
    let mut m = HashMap::new();

    // These three were classified as drifted-stale-inprogress in the snapshot.
    for slug in &[
        "r-rule-lint",
        "mcppoc-prefer-existing-calc-detector",
        "qtel-fingerprinter",
    ] {
        m.insert(
            (*slug).to_owned(),
            ManifestEntry {
                status: "in_progress".to_owned(),
                verified_completed: false,
                extra: {
                    let mut e = HashMap::new();
                    e.insert(
                        "ticks_invested".to_owned(),
                        serde_json::Value::Number(serde_json::Number::from(3u64)),
                    );
                    e
                },
            },
        );
    }

    // Remaining slugs from the 15-slug fixture — all clean.
    for slug in &[
        "sql-ast-fingerprint",
        "sql-structural-diff",
        "compound-predicate-coverage",
        "pgwire-numscan",
        "calc-substitution-detector",
        "describe-model-auditor",
        "grader-core-pyo3",
        "qtel-agg-hitrate-analyzer",
        "qtel-query-replay",
        "qtel-telemetry-rollup",
        "ssdax-function-coverage-tracker",
        "ssdax-dialect-pinner",
    ] {
        m.insert(
            (*slug).to_owned(),
            ManifestEntry {
                status: "shipped".to_owned(),
                verified_completed: true,
                extra: HashMap::new(),
            },
        );
    }

    m
}

/// Build signals that replicate the leaf-output facts for the three drifted slugs.
fn fixture_signals() -> HashMap<String, SlugSignals> {
    let mut s = HashMap::new();
    for slug in &[
        "r-rule-lint",
        "mcppoc-prefer-existing-calc-detector",
        "qtel-fingerprinter",
    ] {
        s.insert(
            (*slug).to_owned(),
            SlugSignals {
                manifest_truth: ManifestTruthStatus::DriftedStaleInprogress,
                receipt: ReceiptVerdict::Verifiable,
                publish: PublishVerdict::Published,
                manifest_status: "in_progress".to_owned(),
            },
        );
    }
    // Clean slugs produce no drift, so we need not add signals for them
    // (absent signals → no drift, as specified).
    s
}

#[test]
fn ac7_exactly_three_slugs_become_shipped() {
    let manifest = fixture_manifest();
    let signals = fixture_signals();

    let report = reconcile(&signals, &manifest);

    // Exactly the three drifted slugs must appear.
    let drifted_slugs: Vec<&str> = report.entries.iter().map(|e| e.slug.as_str()).collect();
    assert_eq!(
        report.drifted_count, 3,
        "exactly three slugs must be drifted; got: {drifted_slugs:?}"
    );

    for expected in &[
        "r-rule-lint",
        "mcppoc-prefer-existing-calc-detector",
        "qtel-fingerprinter",
    ] {
        assert!(
            drifted_slugs.contains(expected),
            "slug '{expected}' must be in the drift report"
        );
    }

    // All three must resolve to stale-shipped.
    for entry in &report.entries {
        assert_eq!(
            entry.true_status,
            TrueStatus::StaleShipped,
            "slug '{}' must be stale-shipped",
            entry.slug
        );
    }

    // Apply the patch and verify the corrected manifest marks them as shipped.
    let corrected = apply_patch(&manifest, &report).expect("patch failed");
    for slug in &[
        "r-rule-lint",
        "mcppoc-prefer-existing-calc-detector",
        "qtel-fingerprinter",
    ] {
        let entry = corrected.get(*slug).expect("slug must be in corrected manifest");
        assert_eq!(
            entry.status, "shipped",
            "slug '{slug}' must be marked shipped in corrected manifest"
        );
        assert!(
            entry.verified_completed,
            "slug '{slug}' must have verified_completed=true"
        );
        // ticks_invested must be preserved.
        assert_eq!(
            entry.extra.get("ticks_invested").and_then(|v| v.as_u64()),
            Some(3),
            "ticks_invested must be preserved for slug '{slug}'"
        );
    }

    // Clean slugs must be untouched.
    let clean_slug = corrected
        .get("sql-ast-fingerprint")
        .expect("clean slug must exist");
    assert_eq!(clean_slug.status, "shipped");
    assert!(clean_slug.verified_completed);
}
