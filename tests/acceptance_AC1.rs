//! AC1: classified `drifted-stale-inprogress` + Verifiable + Published
//! → TrueStatus: `stale-shipped` (reported as drift: manifest=in_progress → truth=stale-shipped).

use loop_drift_reconciler::{
    fuse, ManifestTruthStatus, PublishVerdict, ReceiptVerdict, SlugSignals, TrueStatus,
};

#[test]
fn ac1_stale_inprogress_verifiable_published_is_stale_shipped() {
    let signals = SlugSignals {
        manifest_truth: ManifestTruthStatus::DriftedStaleInprogress,
        receipt: ReceiptVerdict::Verifiable,
        publish: PublishVerdict::Published,
        manifest_status: "in_progress".to_owned(),
    };
    let result = fuse(&signals);
    assert_eq!(
        result,
        TrueStatus::StaleShipped,
        "A slug that is drifted-stale-inprogress, Verifiable, and Published must resolve to stale-shipped"
    );
}

#[test]
fn ac1_drift_report_shows_manifest_to_truth_transition() {
    use std::collections::HashMap;
    use loop_drift_reconciler::{reconcile, ManifestEntry};

    let mut manifest: HashMap<String, ManifestEntry> = HashMap::new();
    manifest.insert(
        "r-rule-lint".to_owned(),
        ManifestEntry {
            status: "in_progress".to_owned(),
            verified_completed: false,
            extra: HashMap::new(),
        },
    );

    let mut signals_map = HashMap::new();
    signals_map.insert(
        "r-rule-lint".to_owned(),
        SlugSignals {
            manifest_truth: ManifestTruthStatus::DriftedStaleInprogress,
            receipt: ReceiptVerdict::Verifiable,
            publish: PublishVerdict::Published,
            manifest_status: "in_progress".to_owned(),
        },
    );

    let report = reconcile(&signals_map, &manifest);
    assert_eq!(report.drifted_count, 1, "one drifted slug expected");
    let entry = &report.entries[0];
    assert_eq!(entry.slug, "r-rule-lint");
    assert_eq!(entry.manifest_status, "in_progress");
    assert_eq!(entry.true_status, TrueStatus::StaleShipped);

    let rendered = report.render();
    assert!(rendered.contains("r-rule-lint"), "slug must appear in report");
    assert!(rendered.contains("in_progress"), "manifest status must appear");
    assert!(rendered.contains("stale-shipped"), "true status must appear");
}
