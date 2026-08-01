//! QA-1202: a subset of scenarios must exercise the CLI-1101 `decode` /
//! `patch --intent` public surfaces (not only the in-process decoder API).

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::tempdir;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn symbotree_bin(root: &Path) -> PathBuf {
    let release = root.join("target/release/symbotree");
    if release.is_file() {
        return release;
    }
    let debug = root.join("target/debug/symbotree");
    if debug.is_file() {
        return debug;
    }
    // Ensure the CLI is built when running this package in isolation.
    let status = Command::new("cargo")
        .args([
            "build",
            "-p",
            "symbotree-cli",
            "--bin",
            "symbotree",
            "--quiet",
        ])
        .current_dir(root)
        .status()
        .expect("spawn cargo build for symbotree");
    assert!(status.success(), "failed to build symbotree CLI");
    let debug = root.join("target/debug/symbotree");
    assert!(debug.is_file(), "symbotree binary missing after build");
    debug
}

#[test]
fn cli_decode_and_patch_python_sql_scenario() {
    let root = workspace_root();
    let bin = symbotree_bin(&root);
    let cache = tempdir().unwrap();
    let db = cache.path().join("qa1202.db");
    let file = root.join("tests/benchmarks/scenarios/vulnerability/py_sql_01.py");

    let decode = Command::new(&bin)
        .args([
            "--cache",
            db.to_str().unwrap(),
            "--format",
            "json",
            "--no-vault",
            "decode",
            "--target-name",
            "RawSQLExecution_01",
            "--replacement-kind",
            "parameterized_query",
            file.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        decode.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&decode.stderr)
    );
    let report: Value = serde_json::from_slice(&decode.stdout).unwrap();
    assert_eq!(report["surgery_failed"], Value::from(0));
    assert!(report["results"][0]["reparsed_ok"].as_bool().unwrap());
    let modified = report["results"][0]["modified_source"].as_str().unwrap();
    assert!(modified.contains("id=?"));

    let target_hash = report["results"][0]["edits"][0]["target_hash"]
        .as_str()
        .expect("target_hash")
        .to_string();
    let intent_path = cache.path().join("intent.json");
    let intent = serde_json::json!([{
        "target_hash": target_hash,
        "operation": {"replace": {"replacement_kind": "parameterized_query"}},
        "rationale": "QA-1202 CLI patch surface"
    }]);
    std::fs::write(&intent_path, serde_json::to_string_pretty(&intent).unwrap()).unwrap();

    let db2 = cache.path().join("qa1202-patch.db");
    let patch = Command::new(&bin)
        .args([
            "--cache",
            db2.to_str().unwrap(),
            "--format",
            "json",
            "--no-vault",
            "patch",
            "--intent",
            intent_path.to_str().unwrap(),
            file.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        patch.status.success(),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&patch.stdout),
        String::from_utf8_lossy(&patch.stderr)
    );
    let patch_report: Value = serde_json::from_slice(&patch.stdout).unwrap();
    assert_eq!(patch_report["surgery_failed"], Value::from(0));
    assert!(patch_report["results"][0]["replaced"].as_u64().unwrap_or(0) >= 1);
}
