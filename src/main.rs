//! `loop-reconcile` — CLI entry point for `loop-drift-reconciler`.
//!
//! Reads leaf-signal JSON from files (or via subprocess, in a future iteration)
//! and the manifest, fuses them, emits a drift report, and writes
//! `manifest.corrected.json`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::process;

use clap::Parser;
use serde_json::Value;

use loop_drift_reconciler::{
    apply_patch, reconcile, ManifestEntry, ManifestTruthStatus, PublishVerdict, ReceiptVerdict,
    SlugSignals,
};

/// Fuse loop-truthing leaf signals into a drift report + manifest patch.
#[derive(Parser, Debug)]
#[command(name = "loop-reconcile", version, about)]
struct Args {
    /// Path to manifest.json (the live build manifest).
    #[arg(long, default_value = "manifest.json")]
    manifest: PathBuf,

    /// Path to loop-manifest-truth JSON output.
    #[arg(long)]
    truth: Option<PathBuf>,

    /// Path to loop-crate-receipt-verifier JSON output.
    #[arg(long)]
    receipts: Option<PathBuf>,

    /// Path to loop-repo-publish-prober JSON output.
    #[arg(long)]
    publish: Option<PathBuf>,

    /// Write corrected manifest in-place (creates .bak first).  Default:
    /// write manifest.corrected.json only.
    #[arg(long)]
    write: bool,

    /// Exit 1 if any drift found, 0 otherwise.  Writes nothing.
    #[arg(long)]
    check: bool,

    /// Output corrected manifest JSON path (default: manifest.corrected.json).
    #[arg(long, default_value = "manifest.corrected.json")]
    output: PathBuf,
}

fn main() {
    let args = Args::parse();

    // ── Load manifest ──────────────────────────────────────────────────────
    let manifest_bytes = match std::fs::read(&args.manifest) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("error: cannot read manifest {:?}: {e}", args.manifest);
            process::exit(2);
        }
    };
    let manifest: HashMap<String, ManifestEntry> = match serde_json::from_slice(&manifest_bytes) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("error: manifest JSON parse failed: {e}");
            process::exit(2);
        }
    };

    // ── Build signals map from leaf JSON files ─────────────────────────────
    let mut signals_map: HashMap<String, SlugSignals> = HashMap::new();

    if let Some(truth_path) = &args.truth {
        let raw = load_json_file(truth_path);
        if let Value::Object(map) = raw {
            for (slug, val) in map {
                let mt = parse_manifest_truth(&val);
                let entry = signals_map
                    .entry(slug.clone())
                    .or_insert_with(|| default_signals(&slug, &manifest));
                entry.manifest_truth = mt;
            }
        }
    }

    if let Some(receipts_path) = &args.receipts {
        let raw = load_json_file(receipts_path);
        if let Value::Object(map) = raw {
            for (slug, val) in map {
                let rv = parse_receipt_verdict(&val);
                let entry = signals_map
                    .entry(slug.clone())
                    .or_insert_with(|| default_signals(&slug, &manifest));
                entry.receipt = rv;
            }
        }
    }

    if let Some(publish_path) = &args.publish {
        let raw = load_json_file(publish_path);
        if let Value::Object(map) = raw {
            for (slug, val) in map {
                let pv = parse_publish_verdict(&val);
                let entry = signals_map
                    .entry(slug.clone())
                    .or_insert_with(|| default_signals(&slug, &manifest));
                entry.publish = pv;
            }
        }
    }

    // ── Reconcile ──────────────────────────────────────────────────────────
    let report = reconcile(&signals_map, &manifest);
    let rendered = report.render();
    print!("{rendered}");

    if args.check {
        process::exit(if report.drifted_count > 0 { 1 } else { 0 });
    }

    // ── Apply patch ────────────────────────────────────────────────────────
    let corrected = match apply_patch(&manifest, &report) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: patch failed: {e}");
            process::exit(2);
        }
    };

    let corrected_json = match serde_json::to_string_pretty(&corrected) {
        Ok(j) => j,
        Err(e) => {
            eprintln!("error: serialise failed: {e}");
            process::exit(2);
        }
    };

    if args.write {
        // Backup original then overwrite.
        let bak = args.manifest.with_extension("json.bak");
        if let Err(e) = std::fs::copy(&args.manifest, &bak) {
            eprintln!("error: backup failed: {e}");
            process::exit(2);
        }
        if let Err(e) = std::fs::write(&args.manifest, corrected_json.as_bytes()) {
            eprintln!("error: write failed: {e}");
            process::exit(2);
        }
        println!("wrote corrected manifest to {:?} (backup: {:?})", args.manifest, bak);
    } else {
        if let Err(e) = std::fs::write(&args.output, corrected_json.as_bytes()) {
            eprintln!("error: write {:?} failed: {e}", args.output);
            process::exit(2);
        }
        println!("wrote {:?}", args.output);
    }

    process::exit(if report.drifted_count > 0 { 1 } else { 0 });
}

// ── Helpers ──────────────────────────────────────────────────────────────────

fn load_json_file(path: &std::path::Path) -> Value {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("warning: cannot read {:?}: {e} — treating as empty", path);
            return Value::Object(serde_json::Map::new());
        }
    };
    serde_json::from_slice(&bytes).unwrap_or_else(|e| {
        eprintln!("warning: JSON parse {:?}: {e} — treating as empty", path);
        Value::Object(serde_json::Map::new())
    })
}

fn default_signals(slug: &str, manifest: &HashMap<String, ManifestEntry>) -> SlugSignals {
    let manifest_status = manifest
        .get(slug)
        .map(|e| e.status.clone())
        .unwrap_or_default();
    SlugSignals {
        manifest_truth: ManifestTruthStatus::Clean,
        receipt: ReceiptVerdict::Unverifiable,
        publish: PublishVerdict::Unknown,
        manifest_status,
    }
}

fn parse_manifest_truth(val: &Value) -> ManifestTruthStatus {
    match val.get("status").and_then(Value::as_str) {
        Some("drifted_stale_inprogress") | Some("DriftedStaleInprogress") => {
            ManifestTruthStatus::DriftedStaleInprogress
        }
        Some("classified_shipped") | Some("ClassifiedShipped") => {
            ManifestTruthStatus::ClassifiedShipped
        }
        Some("drifted_missing_output") | Some("DriftedMissingOutput") => {
            ManifestTruthStatus::DriftedMissingOutput
        }
        _ => ManifestTruthStatus::Clean,
    }
}

fn parse_receipt_verdict(val: &Value) -> ReceiptVerdict {
    match val.get("verdict").and_then(|v| v.get("kind")).and_then(Value::as_str) {
        Some("Verifiable") => ReceiptVerdict::Verifiable,
        _ => ReceiptVerdict::Unverifiable,
    }
}

fn parse_publish_verdict(val: &Value) -> PublishVerdict {
    match val.get("verdict").and_then(Value::as_str) {
        Some("Published") => PublishVerdict::Published,
        Some("BuiltUnpublished") => PublishVerdict::BuiltUnpublished,
        Some("RepoMissing") => PublishVerdict::RepoMissing,
        _ => PublishVerdict::Unknown,
    }
}
