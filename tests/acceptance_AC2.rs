//! AC2: Verifiable but BuiltUnpublished → TrueStatus: `built-unpublished` (not `shipped`).

use loop_drift_reconciler::{
    fuse, ManifestTruthStatus, PublishVerdict, ReceiptVerdict, SlugSignals, TrueStatus,
};

#[test]
fn ac2_verifiable_built_unpublished_is_not_shipped() {
    let signals = SlugSignals {
        manifest_truth: ManifestTruthStatus::ClassifiedShipped,
        receipt: ReceiptVerdict::Verifiable,
        publish: PublishVerdict::BuiltUnpublished,
        manifest_status: "shipped".to_owned(),
    };
    let result = fuse(&signals);
    assert_ne!(
        result,
        TrueStatus::Shipped,
        "BuiltUnpublished must NOT resolve to Shipped"
    );
    assert_eq!(
        result,
        TrueStatus::BuiltUnpublished,
        "Verifiable + BuiltUnpublished must resolve to built-unpublished"
    );
}

#[test]
fn ac2_stale_inprogress_verifiable_built_unpublished() {
    // Even if manifest-truth says stale-in-progress, BuiltUnpublished beats it.
    let signals = SlugSignals {
        manifest_truth: ManifestTruthStatus::DriftedStaleInprogress,
        receipt: ReceiptVerdict::Verifiable,
        publish: PublishVerdict::BuiltUnpublished,
        manifest_status: "in_progress".to_owned(),
    };
    let result = fuse(&signals);
    assert_eq!(result, TrueStatus::BuiltUnpublished);
}
