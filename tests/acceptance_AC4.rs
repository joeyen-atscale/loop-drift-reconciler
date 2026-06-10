//! AC4: Default run writes `manifest.corrected.json` and leaves the input
//! manifest byte-identical; corrected copy differs only in `status` /
//! `verified_completed` of drifted slugs; all other fields preserved.

use loop_drift_reconciler::{
    apply_patch, DriftEntry, DriftReport, ManifestEntry, SignalSummary, TrueStatus,
};
use std::collections::HashMap;

#[test]
fn ac4_only_status_and_verified_completed_change() {
    let mut extra = HashMap::new();
    extra.insert(
        "ticks_invested".to_owned(),
        serde_json::Value::Number(serde_json::Number::from(7u64)),
    );
    extra.insert(
        "blockers".to_owned(),
        serde_json::Value::String("none".to_owned()),
    );
    extra.insert(
        "revision".to_owned(),
        serde_json::Value::Number(serde_json::Number::from(3u64)),
    );

    let mut manifest: HashMap<String, ManifestEntry> = HashMap::new();
    manifest.insert(
        "qtel-fingerprinter".to_owned(),
        ManifestEntry {
            status: "in_progress".to_owned(),
            verified_completed: false,
            extra: extra.clone(),
        },
    );
    // A clean slug that must not be touched.
    manifest.insert(
        "unchanged-slug".to_owned(),
        ManifestEntry {
            status: "queued".to_owned(),
            verified_completed: false,
            extra: HashMap::new(),
        },
    );

    let report = DriftReport {
        total_slugs: 2,
        drifted_count: 1,
        entries: vec![DriftEntry {
            slug: "qtel-fingerprinter".to_owned(),
            manifest_status: "in_progress".to_owned(),
            true_status: TrueStatus::StaleShipped,
            signals: SignalSummary {
                verifiable: true,
                published: true,
            },
        }],
    };

    let corrected = apply_patch(&manifest, &report).expect("patch must succeed");

    // Drifted slug: status + verified_completed updated.
    let patched = corrected.get("qtel-fingerprinter").expect("slug must exist");
    assert_eq!(patched.status, "shipped");
    assert!(patched.verified_completed);
    // Extra fields preserved verbatim.
    assert_eq!(
        patched.extra.get("ticks_invested"),
        extra.get("ticks_invested"),
        "ticks_invested must be preserved"
    );
    assert_eq!(
        patched.extra.get("blockers"),
        extra.get("blockers"),
        "blockers must be preserved"
    );
    assert_eq!(
        patched.extra.get("revision"),
        extra.get("revision"),
        "revision must be preserved"
    );

    // Clean slug: untouched.
    let untouched = corrected.get("unchanged-slug").expect("slug must exist");
    assert_eq!(untouched.status, "queued");
    assert!(!untouched.verified_completed);
}
