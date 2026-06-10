//! AC3: manifest says `shipped` but crate is `Unverifiable` (or output missing)
//! → TrueStatus: `regressed`, flagged in the drift report.

use loop_drift_reconciler::{
    fuse, reconcile, ManifestEntry, ManifestTruthStatus, PublishVerdict, ReceiptVerdict,
    SlugSignals, TrueStatus,
};
use std::collections::HashMap;

#[test]
fn ac3_shipped_unverifiable_is_regressed() {
    let signals = SlugSignals {
        manifest_truth: ManifestTruthStatus::ClassifiedShipped,
        receipt: ReceiptVerdict::Unverifiable,
        publish: PublishVerdict::Published,
        manifest_status: "shipped".to_owned(),
    };
    assert_eq!(
        fuse(&signals),
        TrueStatus::Regressed,
        "manifest=shipped + Unverifiable must resolve to regressed"
    );
}

#[test]
fn ac3_missing_output_is_regressed() {
    let signals = SlugSignals {
        manifest_truth: ManifestTruthStatus::DriftedMissingOutput,
        receipt: ReceiptVerdict::Verifiable,
        publish: PublishVerdict::Published,
        manifest_status: "shipped".to_owned(),
    };
    assert_eq!(
        fuse(&signals),
        TrueStatus::Regressed,
        "DriftedMissingOutput must resolve to regressed"
    );
}

#[test]
fn ac3_regressed_appears_in_drift_report() {
    let mut manifest: HashMap<String, ManifestEntry> = HashMap::new();
    manifest.insert(
        "broken-crate".to_owned(),
        ManifestEntry {
            status: "shipped".to_owned(),
            verified_completed: true,
            extra: HashMap::new(),
        },
    );

    let mut signals_map = HashMap::new();
    signals_map.insert(
        "broken-crate".to_owned(),
        SlugSignals {
            manifest_truth: ManifestTruthStatus::ClassifiedShipped,
            receipt: ReceiptVerdict::Unverifiable,
            publish: PublishVerdict::Published,
            manifest_status: "shipped".to_owned(),
        },
    );

    let report = reconcile(&signals_map, &manifest);
    assert_eq!(report.drifted_count, 1);
    assert_eq!(report.entries[0].true_status, TrueStatus::Regressed);

    let rendered = report.render();
    assert!(rendered.contains("broken-crate"));
    assert!(rendered.contains("regressed"));
}
