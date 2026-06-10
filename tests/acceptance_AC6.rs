//! AC6: `--check` exits 1 on drifted manifest, 0 on clean one; writes nothing.
//!
//! Library-level: reconcile() on a drifted manifest returns drifted_count > 0;
//! on a clean manifest returns drifted_count == 0.

use loop_drift_reconciler::{
    reconcile, ManifestEntry, ManifestTruthStatus, PublishVerdict, ReceiptVerdict, SlugSignals,
};
use std::collections::HashMap;

#[test]
fn ac6_drifted_manifest_returns_nonzero_count() {
    let mut manifest = HashMap::new();
    manifest.insert(
        "some-slug".to_owned(),
        ManifestEntry {
            status: "in_progress".to_owned(),
            verified_completed: false,
            extra: HashMap::new(),
        },
    );

    let mut signals_map = HashMap::new();
    signals_map.insert(
        "some-slug".to_owned(),
        SlugSignals {
            manifest_truth: ManifestTruthStatus::DriftedStaleInprogress,
            receipt: ReceiptVerdict::Verifiable,
            publish: PublishVerdict::Published,
            manifest_status: "in_progress".to_owned(),
        },
    );

    let report = reconcile(&signals_map, &manifest);
    assert!(
        report.drifted_count > 0,
        "--check equivalent: drifted manifest must yield drifted_count > 0"
    );
}

#[test]
fn ac6_clean_manifest_returns_zero_count() {
    let mut manifest = HashMap::new();
    manifest.insert(
        "clean-slug".to_owned(),
        ManifestEntry {
            status: "shipped".to_owned(),
            verified_completed: true,
            extra: HashMap::new(),
        },
    );

    let mut signals_map = HashMap::new();
    signals_map.insert(
        "clean-slug".to_owned(),
        SlugSignals {
            manifest_truth: ManifestTruthStatus::ClassifiedShipped,
            receipt: ReceiptVerdict::Verifiable,
            publish: PublishVerdict::Published,
            manifest_status: "shipped".to_owned(),
        },
    );

    let report = reconcile(&signals_map, &manifest);
    // Note: "shipped" manifest status vs TrueStatus::Shipped rendered as "shipped"
    // must match — no drift.
    assert_eq!(
        report.drifted_count, 0,
        "--check equivalent: clean manifest must yield drifted_count == 0"
    );
}

#[test]
fn ac6_empty_signals_produces_no_drift() {
    // If no leaf data is available, no slug is drifted (no claim = no drift).
    let mut manifest = HashMap::new();
    manifest.insert(
        "unknown-slug".to_owned(),
        ManifestEntry {
            status: "queued".to_owned(),
            verified_completed: false,
            extra: HashMap::new(),
        },
    );
    let signals_map: HashMap<String, SlugSignals> = HashMap::new();
    let report = reconcile(&signals_map, &manifest);
    assert_eq!(report.drifted_count, 0);
}
