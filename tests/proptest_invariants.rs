//! Property-based invariants for the fuse() function and reconcile() pipeline.

use loop_drift_reconciler::{
    fuse, ManifestTruthStatus, PublishVerdict, ReceiptVerdict, SlugSignals, TrueStatus,
};

// ── Invariant 1: shipped requires all three signals to be positive ───────────

#[test]
fn invariant_shipped_requires_verifiable() {
    let signals = SlugSignals {
        manifest_truth: ManifestTruthStatus::ClassifiedShipped,
        receipt: ReceiptVerdict::Unverifiable,
        publish: PublishVerdict::Published,
        manifest_status: "shipped".to_owned(),
    };
    assert_ne!(
        fuse(&signals),
        TrueStatus::Shipped,
        "Unverifiable crate must never yield Shipped"
    );
}

#[test]
fn invariant_shipped_requires_published() {
    let signals = SlugSignals {
        manifest_truth: ManifestTruthStatus::ClassifiedShipped,
        receipt: ReceiptVerdict::Verifiable,
        publish: PublishVerdict::BuiltUnpublished,
        manifest_status: "shipped".to_owned(),
    };
    assert_ne!(
        fuse(&signals),
        TrueStatus::Shipped,
        "Unpublished crate must never yield Shipped"
    );
}

#[test]
fn invariant_shipped_requires_classified_shipped() {
    let signals = SlugSignals {
        manifest_truth: ManifestTruthStatus::DriftedStaleInprogress,
        receipt: ReceiptVerdict::Verifiable,
        publish: PublishVerdict::Published,
        manifest_status: "in_progress".to_owned(),
    };
    assert_ne!(
        fuse(&signals),
        TrueStatus::Shipped,
        "DriftedStaleInprogress must not yield Shipped (it yields StaleShipped)"
    );
}

// ── Invariant 2: regressed only when receipt=Unverifiable or output missing ──

#[test]
fn invariant_verifiable_published_never_regressed() {
    for mt in [
        ManifestTruthStatus::ClassifiedShipped,
        ManifestTruthStatus::DriftedStaleInprogress,
        ManifestTruthStatus::Clean,
    ] {
        let signals = SlugSignals {
            manifest_truth: mt,
            receipt: ReceiptVerdict::Verifiable,
            publish: PublishVerdict::Published,
            manifest_status: "shipped".to_owned(),
        };
        assert_ne!(
            fuse(&signals),
            TrueStatus::Regressed,
            "Verifiable+Published must never yield Regressed"
        );
    }
}

// ── Invariant 3: built-unpublished requires Verifiable ──────────────────────

#[test]
fn invariant_unverifiable_never_built_unpublished() {
    let signals = SlugSignals {
        manifest_truth: ManifestTruthStatus::ClassifiedShipped,
        receipt: ReceiptVerdict::Unverifiable,
        publish: PublishVerdict::BuiltUnpublished,
        manifest_status: "in_progress".to_owned(),
    };
    assert_ne!(
        fuse(&signals),
        TrueStatus::BuiltUnpublished,
        "Unverifiable crate must never yield BuiltUnpublished"
    );
}
