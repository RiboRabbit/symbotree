//! INSTRUMENT-603: USDT marker attach stays linked across simulated GC moves
//! (no physical JIT addresses). Full decoder injection e2e lives in
//! `symbotree-decoder` / `symbotree-daemon` to avoid a crate dependency cycle.

use symbotree_core::NodeHash;
use symbotree_instrument::{
    attach_usdt_markers, simulate_gc_stability, stable_marker_id, AttachMode, BpftimeEngine,
    ProbeManager, UsdtAttachTarget, UserspaceBpftimeEngine,
};

fn sample_markers() -> Vec<UsdtAttachTarget> {
    vec![
        UsdtAttachTarget::from_parts(
            "symbotree",
            "memory_allocation_aaaaaaaaaaaa",
            NodeHash::from_bytes(b"alloc-site"),
            "samples/instrument/GcHeavyApp.java",
            10,
            "memory_allocation",
        ),
        UsdtAttachTarget::from_parts(
            "symbotree",
            "database_query_bbbbbbbbbbbb",
            NodeHash::from_bytes(b"sql-site"),
            "samples/instrument/GcHeavyApp.java",
            20,
            "database_query",
        ),
        UsdtAttachTarget::from_parts(
            "symbotree",
            "crypto_operation_cccccccccccc",
            NodeHash::from_bytes(b"crypto-site"),
            "samples/instrument/GcHeavyApp.java",
            30,
            "crypto_operation",
        ),
    ]
}

#[test]
fn usdt_attach_ignores_shifting_physical_addresses() {
    let engine = UserspaceBpftimeEngine::new().with_forced_userspace();
    let mut markers = sample_markers();
    // Pretend the JIT initially mapped code at these VAs.
    for (i, m) in markers.iter_mut().enumerate() {
        m.volatile_runtime_address = Some(0x7000_0000 + (i as u64) * 0x1000);
    }

    let attach = attach_usdt_markers(&engine, &markers, None, None).expect("attach");
    assert!(attach.ok);
    assert_eq!(attach.attach_mode, AttachMode::UsdtMarker);
    assert!(attach.rootless);

    for att in &attach.attachments {
        assert_eq!(att.attach_mode, AttachMode::UsdtMarker);
        let key = att.usdt_key.as_deref().expect("usdt key");
        assert_eq!(att.ip, stable_marker_id(key));
        // Must not equal the volatile JIT address.
        assert!(markers
            .iter()
            .all(|m| m.volatile_runtime_address != Some(att.ip)));
        assert!(engine
            .ip_map()
            .links(att.ip, &NodeHash(att.node_hash.clone())));
    }

    let report = simulate_gc_stability(&engine, &mut markers, 128).expect("gc");
    assert!(report.ok, "{}", report.message);
    assert!(report.attachments_continuous);
    assert!(report.volatile_addresses_shifted);
    assert_eq!(report.gc_cycles, 128);
}

#[test]
fn probe_manager_usdt_snapshot_counts_markers() {
    let mgr = ProbeManager::new();
    let markers = sample_markers();
    mgr.attach_usdt(&markers, None, None).expect("attach");
    let snap = mgr.snapshot();
    assert_eq!(snap.usdt_attachment_count, markers.len());
    assert_eq!(snap.attachment_count, markers.len());
}
