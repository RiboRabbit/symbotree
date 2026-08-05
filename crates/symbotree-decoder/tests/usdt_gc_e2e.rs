//! INSTRUMENT-603 e2e: decoder USDT inject → bpftime USDT attach → Java GC lifecycle.

use std::process::Command;
use symbotree_cache::AstCache;
use symbotree_core::{Language, NodeHash};
use symbotree_decoder::{inject_usdt_nops_for_jit_source, UsdtMarker};
use symbotree_instrument::{
    attach_usdt_markers, simulate_gc_stability, AttachMode, BpftimeEngine, UsdtAttachTarget,
    UserspaceBpftimeEngine,
};
use tempfile::TempDir;

fn workspace_sample(name: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../samples/instrument")
        .join(name)
}

fn markers_to_attach(markers: &[UsdtMarker]) -> Vec<UsdtAttachTarget> {
    markers
        .iter()
        .map(|m| UsdtAttachTarget {
            provider: m.provider.clone(),
            name: m.name.clone(),
            attach_key: m.attach_key.clone(),
            node_hash: m.node_hash.clone(),
            path: m.path.clone(),
            node_id: m.node_id,
            risk_kind: m.risk_kind.clone(),
            volatile_runtime_address: Some(0x1000),
        })
        .collect()
}

#[test]
fn java_gc_lifecycle_keeps_usdt_attachments_continuous() {
    // cimg/rust (and some minimal hosts) omit a JDK; skip rather than panic.
    if Command::new("javac").arg("-version").output().is_err()
        || Command::new("java").arg("-version").output().is_err()
    {
        eprintln!("skipping usdt_gc_e2e: javac/java not on PATH");
        return;
    }

    let path = workspace_sample("GcHeavyApp.java");
    let source = std::fs::read_to_string(&path).unwrap();
    let mut cache = AstCache::open_in_memory().unwrap();
    let inject = inject_usdt_nops_for_jit_source(
        &mut cache,
        path.to_str().unwrap(),
        &source,
        Language::Java,
    )
    .expect("USDT inject");
    assert!(inject.zero_logic_change);
    assert!(!inject.markers.is_empty());

    let dir = TempDir::new().unwrap();
    let src = dir.path().join("GcHeavyApp.java");
    std::fs::write(&src, &inject.modified_source).unwrap();
    let javac = Command::new("javac")
        .arg(src.to_str().unwrap())
        .status()
        .expect("javac");
    assert!(javac.success(), "javac after USDT inject");

    let run = Command::new("java")
        .current_dir(dir.path())
        .args(["-Xmx64m", "GcHeavyApp", "48"])
        .output()
        .expect("java");
    assert!(
        run.status.success(),
        "java GC-heavy run failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );

    let engine = UserspaceBpftimeEngine::new().with_forced_userspace();
    let mut markers = markers_to_attach(&inject.markers);
    let attach = attach_usdt_markers(&engine, &markers, Some(src.as_path()), None).expect("attach");
    assert!(attach.ok);
    assert_eq!(attach.attach_mode, AttachMode::UsdtMarker);
    for att in &attach.attachments {
        assert_eq!(att.attach_mode, AttachMode::UsdtMarker);
        let hash = NodeHash(att.node_hash.clone());
        assert!(engine.ip_map().links(att.ip, &hash));
        assert_ne!(att.ip, 0x1000, "must not attach to volatile GC address");
    }

    let report = simulate_gc_stability(&engine, &mut markers, 64).expect("gc sim");
    assert!(report.ok, "{}", report.message);
    assert!(report.attachments_continuous);
    assert!(report.volatile_addresses_shifted);

    for m in &inject.markers {
        let row = cache
            .node_by_hash(&m.path, &m.node_hash)
            .unwrap()
            .expect("H_node preserved");
        assert_eq!(row.hash, m.node_hash);
    }
}
