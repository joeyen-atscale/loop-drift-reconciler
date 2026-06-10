//! `loop-drift-reconciler` — fuses the three loop-truthing leaf signals
//! (manifest-truth, crate-receipt-verifier, repo-publish-prober) into a
//! per-slug `TrueStatus`, emits a human-readable drift report, and writes a
//! `manifest.corrected.json` patch that touches only the `status` and
//! `verified_completed` fields of drifted entries.
//!
//! # Design rationale
//!
//! The reconciliation this crate performs was previously done by hand on every
//! `/build` pass (four consecutive `/dream` gossip entries, 06:57Z–10:30Z on
//! 2026-05-31). This crate is that hand-reconciliation written once.
//!
//! `TrueStatus` is defensible only as a conjunction of all three signals:
//! `shipped` ⇔ classified-shipped ∧ Verifiable ∧ Published.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

// ────────────────────────────────────────────────────────────────────────────
// Leaf-signal types (what each sibling CLI emits as JSON)
// ────────────────────────────────────────────────────────────────────────────

/// Manifest-truth classification for a single slug.
/// Mirrors the status strings emitted by `loop-manifest-truth --format json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ManifestTruthStatus {
    /// Manifest says `in_progress` / `queued` but output dir exists → stale.
    DriftedStaleInprogress,
    /// Manifest says `shipped` and output dir present.
    ClassifiedShipped,
    /// Manifest says `shipped` but no output dir found.
    DriftedMissingOutput,
    /// Manifest status as-is (no drift detected by manifest-truth leaf).
    Clean,
    /// Any other raw string the leaf may emit.
    #[serde(other)]
    Other,
}

/// Structural verdict from `loop-crate-receipt-verifier`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum ReceiptVerdict {
    /// Crate is structurally sound.
    Verifiable,
    /// Crate failed ≥1 structural check.
    Unverifiable,
}

/// Publication verdict from `loop-repo-publish-prober`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum PublishVerdict {
    /// Repo exists on GitHub and local HEAD has been pushed.
    Published,
    /// Crate builds cleanly but has not been pushed to GitHub.
    BuiltUnpublished,
    /// GitHub repo does not exist at all.
    RepoMissing,
    /// Status could not be determined (network issue, missing binary, etc.).
    Unknown,
}

// ────────────────────────────────────────────────────────────────────────────
// Fused TrueStatus
// ────────────────────────────────────────────────────────────────────────────

/// The authoritative per-slug status produced by fusing all three leaf signals.
///
/// Precedence (highest to lowest):
/// 1. `shipped`          ⇔ classified-shipped ∧ Verifiable ∧ Published
/// 2. `built-unpublished`⇔ Verifiable ∧ BuiltUnpublished
/// 3. `stale-shipped`    ⇔ manifest=in_progress/queued but truth=shipped
/// 4. `regressed`        ⇔ manifest says shipped but Unverifiable/output missing
/// 5. carry the manifest status unchanged
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TrueStatus {
    /// All three signals agree: this slug is fully shipped and verifiable.
    Shipped,
    /// Crate is verifiable but not yet published to GitHub.
    BuiltUnpublished,
    /// Manifest under-reports; truth signals show it is fully shipped.
    StaleShipped,
    /// Manifest claims shipped but verifier or prober disagrees.
    Regressed,
    /// No drift; carry the manifest's recorded status.
    Clean,
}

impl std::fmt::Display for TrueStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Shipped => write!(f, "shipped"),
            Self::BuiltUnpublished => write!(f, "built-unpublished"),
            Self::StaleShipped => write!(f, "stale-shipped"),
            Self::Regressed => write!(f, "regressed"),
            Self::Clean => write!(f, "clean"),
        }
    }
}

// ────────────────────────────────────────────────────────────────────────────
// Manifest entry (only the fields the reconciler reads and may patch)
// ────────────────────────────────────────────────────────────────────────────

/// A single entry from `manifest.json`.
///
/// Unknown fields are preserved verbatim via `flatten` so that
/// `ticks_invested`, `blockers`, `revision`, and hand-written notes are never
/// lost when the reconciler emits `manifest.corrected.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestEntry {
    /// Current recorded status (may differ from truth).
    pub status: String,
    /// Whether a human or previous tool marked this as verified-complete.
    #[serde(default)]
    pub verified_completed: bool,
    /// All other fields are passed through untouched.
    #[serde(flatten)]
    pub extra: HashMap<String, serde_json::Value>,
}

// ────────────────────────────────────────────────────────────────────────────
// Leaf-signal bundle per slug
// ────────────────────────────────────────────────────────────────────────────

/// The three leaf signals for a single slug, ready for fusion.
#[derive(Debug, Clone)]
pub struct SlugSignals {
    /// Classification from `loop-manifest-truth`.
    pub manifest_truth: ManifestTruthStatus,
    /// Structural verdict from `loop-crate-receipt-verifier`.
    pub receipt: ReceiptVerdict,
    /// Publication verdict from `loop-repo-publish-prober`.
    pub publish: PublishVerdict,
    /// The slug's current `status` string from the manifest.
    pub manifest_status: String,
}

// ────────────────────────────────────────────────────────────────────────────
// Fusion logic
// ────────────────────────────────────────────────────────────────────────────

/// Fuse three leaf signals into a single `TrueStatus`.
///
/// # Rules (evaluated top-to-bottom; first match wins)
///
/// | manifest_truth | receipt | publish | → TrueStatus |
/// |---|---|---|---|
/// | ClassifiedShipped | Verifiable | Published | `shipped` |
/// | DriftedStaleInprogress | Verifiable | Published | `stale-shipped` |
/// | * | Verifiable | BuiltUnpublished | `built-unpublished` |
/// | ClassifiedShipped | Unverifiable | * | `regressed` |
/// | DriftedMissingOutput | * | * | `regressed` |
/// | * | * | * | `clean` |
#[must_use]
pub fn fuse(signals: &SlugSignals) -> TrueStatus {
    use ManifestTruthStatus as MT;
    use PublishVerdict as PV;
    use ReceiptVerdict as RV;

    match (
        &signals.manifest_truth,
        &signals.receipt,
        &signals.publish,
    ) {
        // Fully shipped: all three agree.
        (MT::ClassifiedShipped, RV::Verifiable, PV::Published) => TrueStatus::Shipped,

        // Manifest under-reports — stale in_progress/queued but actually done.
        (MT::DriftedStaleInprogress, RV::Verifiable, PV::Published) => TrueStatus::StaleShipped,

        // Verifiable but not yet pushed.
        (_, RV::Verifiable, PV::BuiltUnpublished) => TrueStatus::BuiltUnpublished,

        // Manifest says shipped but verifier disagrees.
        (MT::ClassifiedShipped, RV::Unverifiable, _) => TrueStatus::Regressed,

        // Manifest says shipped but output dir is missing.
        (MT::DriftedMissingOutput, _, _) => TrueStatus::Regressed,

        // No actionable drift.
        _ => TrueStatus::Clean,
    }
}

// ────────────────────────────────────────────────────────────────────────────
// Drift report
// ────────────────────────────────────────────────────────────────────────────

/// A single drifted slug: what the manifest recorded vs. what truth says.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriftEntry {
    /// The PRD/build slug.
    pub slug: String,
    /// What the manifest currently records.
    pub manifest_status: String,
    /// What the fused truth signals determine.
    pub true_status: TrueStatus,
    /// Signal summary for the report line.
    pub signals: SignalSummary,
}

/// Compact per-slug signal summary included in the drift report.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignalSummary {
    /// Whether the receipt verifier found the crate verifiable.
    pub verifiable: bool,
    /// Whether the prober found the repo published.
    pub published: bool,
}

/// Full drift report produced by the reconciler.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriftReport {
    /// Total slugs evaluated.
    pub total_slugs: usize,
    /// Slugs where manifest status differs from TrueStatus.
    pub drifted_count: usize,
    /// Per-slug drift entries (only drifted slugs).
    pub entries: Vec<DriftEntry>,
}

impl DriftReport {
    /// Render a human-readable one-line-per-slug drift summary.
    #[must_use]
    pub fn render(&self) -> String {
        let mut out = format!(
            "drift report: {}/{} slugs drifted\n",
            self.drifted_count, self.total_slugs
        );
        for e in &self.entries {
            let sig = format!(
                "[{}, {}]",
                if e.signals.verifiable {
                    "verifiable"
                } else {
                    "unverifiable"
                },
                if e.signals.published {
                    "published"
                } else {
                    "unpublished"
                },
            );
            out.push_str(&format!(
                "  {}: manifest={} → truth={} {}\n",
                e.slug, e.manifest_status, e.true_status, sig,
            ));
        }
        out
    }
}

// ────────────────────────────────────────────────────────────────────────────
// Manifest patching
// ────────────────────────────────────────────────────────────────────────────

/// Patch fields that the reconciler is allowed to correct.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestPatch {
    /// Corrected `status` value.
    pub status: String,
    /// Corrected `verified_completed` value.
    pub verified_completed: bool,
}

/// Apply drift corrections to a manifest map, returning the corrected copy.
///
/// Only `status` and `verified_completed` are touched; all other fields
/// (`ticks_invested`, `blockers`, `revision`, notes) are preserved verbatim.
///
/// # Errors
///
/// Returns an error string if a drift entry references a slug absent from the
/// manifest (should not happen in normal use, but guarded defensively).
pub fn apply_patch(
    manifest: &HashMap<String, ManifestEntry>,
    drift: &DriftReport,
) -> Result<HashMap<String, ManifestEntry>, String> {
    let mut corrected = manifest.clone();
    for entry in &drift.entries {
        let rec = corrected
            .get_mut(&entry.slug)
            .ok_or_else(|| format!("slug '{}' not found in manifest", entry.slug))?;
        let patch = patch_for_true_status(&entry.true_status);
        rec.status = patch.status;
        rec.verified_completed = patch.verified_completed;
    }
    Ok(corrected)
}

/// Determine the corrected field values for a given `TrueStatus`.
fn patch_for_true_status(ts: &TrueStatus) -> ManifestPatch {
    match ts {
        TrueStatus::Shipped | TrueStatus::StaleShipped => ManifestPatch {
            status: "shipped".to_owned(),
            verified_completed: true,
        },
        TrueStatus::BuiltUnpublished => ManifestPatch {
            status: "built_unpublished".to_owned(),
            verified_completed: false,
        },
        TrueStatus::Regressed => ManifestPatch {
            status: "regressed".to_owned(),
            verified_completed: false,
        },
        TrueStatus::Clean => ManifestPatch {
            status: "clean".to_owned(),
            verified_completed: false,
        },
    }
}

// ────────────────────────────────────────────────────────────────────────────
// High-level reconcile entry point
// ────────────────────────────────────────────────────────────────────────────

/// Reconcile a set of slug signals against the manifest, returning a
/// `DriftReport` that lists every slug whose `TrueStatus` differs from its
/// recorded manifest status.
#[must_use]
pub fn reconcile(
    signals_map: &HashMap<String, SlugSignals>,
    manifest: &HashMap<String, ManifestEntry>,
) -> DriftReport {
    let mut entries = Vec::new();
    let total_slugs = manifest.len();

    for (slug, entry) in manifest {
        let signals = match signals_map.get(slug) {
            Some(s) => s,
            // No leaf data for this slug → treat as clean (no signal = no claim).
            None => continue,
        };

        let true_status = fuse(signals);
        // Compare against the canonical patched status string (e.g. StaleShipped
        // patches to "shipped"), not the TrueStatus display string, so that a
        // manifest already patched to the correct value is not re-flagged as
        // drifted on a second pass (idempotency, AC5).
        let canonical_status = patch_for_true_status(&true_status).status;
        let is_drifted = entry.status != canonical_status;

        if is_drifted {
            entries.push(DriftEntry {
                slug: slug.clone(),
                manifest_status: entry.status.clone(),
                true_status,
                signals: SignalSummary {
                    verifiable: signals.receipt == ReceiptVerdict::Verifiable,
                    published: signals.publish == PublishVerdict::Published,
                },
            });
        }
    }

    // Stable output order.
    entries.sort_by(|a, b| a.slug.cmp(&b.slug));

    let drifted_count = entries.len();
    DriftReport {
        total_slugs,
        drifted_count,
        entries,
    }
}

// ────────────────────────────────────────────────────────────────────────────
// Unit tests
// ────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn make_signals(
        mt: ManifestTruthStatus,
        rv: ReceiptVerdict,
        pv: PublishVerdict,
    ) -> SlugSignals {
        SlugSignals {
            manifest_truth: mt,
            receipt: rv,
            publish: pv,
            manifest_status: "in_progress".to_owned(),
        }
    }

    #[test]
    fn fuse_all_green_is_shipped() {
        let s = make_signals(
            ManifestTruthStatus::ClassifiedShipped,
            ReceiptVerdict::Verifiable,
            PublishVerdict::Published,
        );
        assert_eq!(fuse(&s), TrueStatus::Shipped);
    }

    #[test]
    fn fuse_verifiable_but_unpublished_is_built_unpublished() {
        let s = make_signals(
            ManifestTruthStatus::ClassifiedShipped,
            ReceiptVerdict::Verifiable,
            PublishVerdict::BuiltUnpublished,
        );
        assert_eq!(fuse(&s), TrueStatus::BuiltUnpublished);
    }

    #[test]
    fn fuse_shipped_manifest_unverifiable_is_regressed() {
        let s = make_signals(
            ManifestTruthStatus::ClassifiedShipped,
            ReceiptVerdict::Unverifiable,
            PublishVerdict::Published,
        );
        assert_eq!(fuse(&s), TrueStatus::Regressed);
    }

    #[test]
    fn fuse_stale_inprogress_verifiable_published_is_stale_shipped() {
        let s = make_signals(
            ManifestTruthStatus::DriftedStaleInprogress,
            ReceiptVerdict::Verifiable,
            PublishVerdict::Published,
        );
        assert_eq!(fuse(&s), TrueStatus::StaleShipped);
    }

    #[test]
    fn fuse_missing_output_is_regressed() {
        let s = make_signals(
            ManifestTruthStatus::DriftedMissingOutput,
            ReceiptVerdict::Verifiable,
            PublishVerdict::Published,
        );
        assert_eq!(fuse(&s), TrueStatus::Regressed);
    }

    #[test]
    fn drift_report_render_contains_slug() {
        let report = DriftReport {
            total_slugs: 3,
            drifted_count: 1,
            entries: vec![DriftEntry {
                slug: "r-rule-lint".to_owned(),
                manifest_status: "in_progress".to_owned(),
                true_status: TrueStatus::StaleShipped,
                signals: SignalSummary {
                    verifiable: true,
                    published: true,
                },
            }],
        };
        let rendered = report.render();
        assert!(rendered.contains("r-rule-lint"));
        assert!(rendered.contains("in_progress"));
        assert!(rendered.contains("stale-shipped"));
    }

    #[test]
    fn apply_patch_preserves_extra_fields() {
        let mut extra = HashMap::new();
        extra.insert(
            "ticks_invested".to_owned(),
            serde_json::Value::Number(serde_json::Number::from(5u64)),
        );
        let mut manifest = HashMap::new();
        manifest.insert(
            "r-rule-lint".to_owned(),
            ManifestEntry {
                status: "in_progress".to_owned(),
                verified_completed: false,
                extra: extra.clone(),
            },
        );

        let report = DriftReport {
            total_slugs: 1,
            drifted_count: 1,
            entries: vec![DriftEntry {
                slug: "r-rule-lint".to_owned(),
                manifest_status: "in_progress".to_owned(),
                true_status: TrueStatus::StaleShipped,
                signals: SignalSummary {
                    verifiable: true,
                    published: true,
                },
            }],
        };

        let corrected = apply_patch(&manifest, &report).expect("patch failed");
        let entry = corrected.get("r-rule-lint").expect("slug missing");
        assert_eq!(entry.status, "shipped");
        assert!(entry.verified_completed);
        // Extra fields preserved.
        assert_eq!(
            entry.extra.get("ticks_invested"),
            extra.get("ticks_invested")
        );
    }
}
