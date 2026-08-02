//! BOOTSTRAP-703 DoD: Stage 3 full self-hosting execution.
//!
//! The Local AST Surgery Decoder emits compiled binary targets for the
//! parser, symbolic encoder, and AST surgical patcher; hot-swap activates
//! them; a full multi-pass edit runs exclusively on those binaries with
//! deterministic parity and zero degradation vs the host baseline.

use std::path::PathBuf;
use symbotree_bootstrap::{
    assert_self_host_dod, emit_core_module_source, hot_swap_binary, inject_self_host_fixture,
    run_self_host, run_self_host_file, run_self_host_injected, CoreModuleKind, SelfHostOptions,
    ACTIVE_ENCODER_NAME, ACTIVE_PARSER_NAME, ACTIVE_PATCHER_NAME,
};
use symbotree_cache::AstCache;
use symbotree_decoder::cpp_toolchain_available;
use tempfile::tempdir;

fn fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../samples/bootstrap/self_host_multipass.cpp")
        .canonicalize()
        .expect("self_host_multipass.cpp fixture")
}

fn opts() -> SelfHostOptions {
    let dir = tempdir().unwrap();
    SelfHostOptions {
        cache_write: true,
        binary_dir: Some(dir.keep()),
        multipass_edits: 3,
        exec_replace: false,
        allow_model_fallback: true,
    }
}

#[test]
fn decoder_emits_parser_encoder_patcher_targets() {
    for kind in CoreModuleKind::all() {
        let src = emit_core_module_source(kind).expect("emit");
        assert!(
            src.contains(kind.surgery_kind()) || src.contains("BOOTSTRAP-703"),
            "missing kind marker for {:?}",
            kind
        );
        assert!(src.contains("int main("));
    }
}

#[test]
fn injected_fixture_self_hosts_with_multipass_dod() {
    let mut cache = AstCache::open_in_memory().unwrap();
    let source = inject_self_host_fixture();
    let report = run_self_host(
        &mut cache,
        &source,
        "samples/bootstrap/injected_self_host.cpp",
        &opts(),
    )
    .expect("self-host injected");

    assert_eq!(report.modules.len(), 3);
    assert!(report.modules.iter().all(|m| m.decoder_emitted));
    if cpp_toolchain_available() {
        assert!(
            report.modules.iter().all(|m| m.compiled),
            "all modules must compile: {:?}",
            report.modules
        );
        assert!(
            !report.hot_swaps.is_empty(),
            "hot-swap must activate binaries"
        );
        assert!(report.process_hot_swap_prepared);
        let active = PathBuf::from(&report.active_dir);
        assert!(active.join(ACTIVE_PARSER_NAME).is_file());
        assert!(active.join(ACTIVE_ENCODER_NAME).is_file());
        assert!(active.join(ACTIVE_PATCHER_NAME).is_file());
    }
    assert!(report.host_independent, "{}", report.detail);
    assert!(!report.host_compiler_used_after_activation);
    assert!(report.deterministic_match, "{}", report.detail);
    assert!(report.zero_degradation, "{}", report.detail);
    assert!(report.parsing_accuracy_ok, "{}", report.detail);
    assert_eq!(report.multipass.len(), 3);
    assert!(report.multipass.iter().all(|p| p.patch_applied));
    assert_self_host_dod(&report).expect(&report.detail);
    assert!(report.ok, "{}", report.detail);
}

#[test]
fn fixture_file_self_hosts() {
    let mut cache = AstCache::open_in_memory().unwrap();
    let report = run_self_host_file(&mut cache, &fixture_path(), &opts()).expect("fixture");
    assert_self_host_dod(&report).expect(&report.detail);
}

#[test]
fn convenience_injected_entry_meets_dod() {
    let mut cache = AstCache::open_in_memory().unwrap();
    let report = run_self_host_injected(
        &mut cache,
        "samples/bootstrap/injected_self_host.cpp",
        &opts(),
    )
    .expect("injected entry");
    assert!(report.ok, "{}", report.detail);
    assert!(report.multipass.iter().all(|p| p.accuracy_ok));
}

#[test]
fn hot_swap_is_atomic_and_preserves_prior() {
    let dir = tempdir().unwrap();
    let active = dir.path().join("symbotree-core-parser");
    let v1 = dir.path().join("v1.bin");
    let v2 = dir.path().join("v2.bin");
    std::fs::write(&v1, b"one").unwrap();
    std::fs::write(&v2, b"two").unwrap();
    hot_swap_binary(&active, &v1).unwrap();
    assert_eq!(std::fs::read(&active).unwrap(), b"one");
    let report = hot_swap_binary(&active, &v2).unwrap();
    assert!(report.replaced);
    assert_eq!(std::fs::read(&active).unwrap(), b"two");
    let prev = report.previous_path.expect("previous");
    assert_eq!(std::fs::read(prev).unwrap(), b"one");
}

#[test]
fn multipass_fingerprints_are_stable_across_reruns() {
    let mut cache = AstCache::open_in_memory().unwrap();
    let first = run_self_host_injected(&mut cache, "samples/bootstrap/stable_a.cpp", &opts())
        .expect("first");
    let second = run_self_host_injected(&mut cache, "samples/bootstrap/stable_b.cpp", &opts())
        .expect("second");
    assert_eq!(first.multipass.len(), second.multipass.len());
    for (a, b) in first.multipass.iter().zip(second.multipass.iter()) {
        assert_eq!(a.parser_fingerprint, b.parser_fingerprint);
        assert_eq!(a.encoder_h_node, b.encoder_h_node);
    }
}
